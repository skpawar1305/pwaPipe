//! Local development proxy.
//!
//! A browser cannot talk to YouTube: InnerTube sends no CORS headers at all, and
//! `googlevideo.com/videoplayback` sends none either, so `fetch()` is blocked
//! (a plain `<video src>` still works, since media elements are exempt).
//!
//! This is the thinnest possible bridge, dev-only, bound to loopback:
//!
//!   POST /yt/{path}      -> https://www.youtube.com/{path}
//!   GET  /js?url=...     -> the player JS (host allow-listed)
//!   GET  /media?url=...  -> googlevideo passthrough with Range support
//!
//! Three rules keep it from becoming an open relay: it listens on 127.0.0.1
//! only, `/js` and `/media` allow-list their target hosts, and `/yt` prefixes a
//! fixed origin rather than accepting a URL.

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use futures_util::StreamExt;
use std::{collections::HashMap, net::SocketAddr};
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};

const YT_ORIGIN: &str = "https://www.youtube.com";

#[derive(Clone)]
struct App {
    http: reqwest::Client,
}

#[tokio::main]
async fn main() {
    let port: u16 = std::env::var("PWAPIPE_PROXY_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8081);

    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .expect("build http client");

    // The API is mounted twice on purpose: at /api for same-origin deployments
    // (and for Vite's dev proxy, which rewrites /api -> /), and at the root for
    // backwards compatibility with a bare proxy.
    let api = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/yt/*path", post(yt))
        .route("/suggest", get(suggest))
        .route("/js", get(player_js))
        .route("/media", get(media));

    let mut app = Router::new()
        .nest("/api", api.clone())
        .merge(api)
        .layer(CorsLayer::permissive())
        .with_state(App { http });

    // Optional: serve the built SPA from the same origin, which removes the need
    // for CORS and for a separate static host entirely.
    if let Ok(dir) = std::env::var("PWAPIPE_STATIC_DIR") {
        let index = format!("{}/200.html", dir.trim_end_matches('/'));
        if !std::path::Path::new(&index).exists() {
            panic!("PWAPIPE_STATIC_DIR={dir} has no 200.html — run `bun run build` first");
        }
        println!("serving app from {dir}");
        app = app.fallback_service(ServeDir::new(&dir).not_found_service(ServeFile::new(index)));
    }

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .unwrap_or_else(|e| panic!("cannot bind {addr}: {e}"));
    println!("pwaPipe proxy listening on http://{addr}");
    axum::serve(listener, app).await.expect("serve");
}

/// Headers the browser is not allowed to set, reconstructed here so the upstream
/// request looks like a real client.
fn upstream_headers(browser: &HeaderMap) -> reqwest::header::HeaderMap {
    let mut out = reqwest::header::HeaderMap::new();
    const COPY: [&str; 4] = [
        "x-youtube-client-name",
        "x-youtube-client-version",
        "x-goog-api-format-version",
        "content-type",
    ];
    for name in COPY {
        if let Some(v) = browser.get(name) {
            out.insert(
                reqwest::header::HeaderName::from_bytes(name.as_bytes()).unwrap(),
                reqwest::header::HeaderValue::from_bytes(v.as_bytes()).unwrap_or(
                    reqwest::header::HeaderValue::from_static(""),
                ),
            );
        }
    }
    // `X-PW-UA` -> real User-Agent (browsers forbid setting UA directly).
    let ua = browser
        .get("x-pw-ua")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .to_string();
    out.insert(reqwest::header::USER_AGENT, ua.parse().unwrap());
    out.insert(
        reqwest::header::ORIGIN,
        reqwest::header::HeaderValue::from_static("https://www.youtube.com"),
    );
    // Deliberately absent: asking for "gzip" makes YouTube compress the JSON,
    // and we hand the bytes to the browser as text. Identity keeps it readable.
    out.insert(
        reqwest::header::ACCEPT_ENCODING,
        reqwest::header::HeaderValue::from_static("identity"),
    );
    out
}

async fn yt(
    State(app): State<App>,
    Path(path): Path<String>,
    headers: HeaderMap,
    body: String,
) -> Response {
    let url = format!("{YT_ORIGIN}/{path}");
    let req = app
        .http
        .post(&url)
        .headers(upstream_headers(&headers))
        .body(body);

    match req.send().await {
        Ok(resp) => {
            let status = resp.status();
            match resp.text().await {
                Ok(text) => (
                    StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::BAD_GATEWAY),
                    [(axum::http::header::CONTENT_TYPE, "application/json")],
                    text,
                )
                    .into_response(),
                Err(e) => (StatusCode::BAD_GATEWAY, format!("read error: {e}")).into_response(),
            }
        }
        Err(e) => (StatusCode::BAD_GATEWAY, format!("upstream error: {e}")).into_response(),
    }
}

fn host_allowed(url: &str, suffix: &str) -> bool {
    url.starts_with("https://") && url.contains(suffix)
}

async fn player_js(State(app): State<App>, Query(q): Query<HashMap<String, String>>) -> Response {
    let Some(target) = q.get("url") else {
        return (StatusCode::BAD_REQUEST, "missing url").into_response();
    };
    if !host_allowed(target, "youtube.com/s/player/") && !target.starts_with("https://www.youtube.com/") {
        return (StatusCode::FORBIDDEN, "host not allowed").into_response();
    }
    match app
        .http
        .get(target)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .send()
        .await
    {
        Ok(resp) => match resp.text().await {
            Ok(text) => (
                StatusCode::OK,
                [(axum::http::header::CONTENT_TYPE, "application/javascript")],
                text,
            )
                .into_response(),
            Err(e) => (StatusCode::BAD_GATEWAY, format!("read error: {e}")).into_response(),
        },
        Err(e) => (StatusCode::BAD_GATEWAY, format!("upstream error: {e}")).into_response(),
    }
}

async fn media(State(app): State<App>, Query(q): Query<HashMap<String, String>>, headers: HeaderMap) -> Response {
    let Some(target) = q.get("url") else {
        return (StatusCode::BAD_REQUEST, "missing url").into_response();
    };
    if !host_allowed(target, "googlevideo.com") {
        return (StatusCode::FORBIDDEN, "host not allowed").into_response();
    }

    let mut rb = app
        .http
        .get(target)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .header("Origin", "https://www.youtube.com");
    if let Some(range) = headers.get(axum::http::header::RANGE) {
        rb = rb.header("Range", range);
    }

    match rb.send().await {
        Ok(resp) => {
            let upstream_status = resp.status();
            let upstream_headers = resp.headers().clone();
            let stream = resp.bytes_stream();
            let mut out = Response::new(Body::from_stream(stream));
            *out.status_mut() =
                StatusCode::from_u16(upstream_status.as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
            let h = out.headers_mut();
            for name in [
                "content-type",
                "content-length",
                "content-range",
                "accept-ranges",
                "last-modified",
                "etag",
            ] {
                if let Some(v) = upstream_headers.get(name) {
                    if let Ok(name) = HeaderName::from_bytes(name.as_bytes()) {
                        if let Ok(v) = HeaderValue::from_bytes(v.as_bytes()) {
                            h.insert(name, v);
                        }
                    }
                }
            }
            h.insert(
                HeaderName::from_static("access-control-allow-origin"),
                HeaderValue::from_static("*"),
            );
            h.insert(
                HeaderName::from_static("access-control-expose-headers"),
                HeaderValue::from_static("content-length, content-range, accept-ranges"),
            );
            out
        }
        Err(e) => (StatusCode::BAD_GATEWAY, format!("upstream error: {e}")).into_response(),
    }
    .into_response()
}

/// `suggestqueries.google.com/complete/search?client=firefox&q=...`
async fn suggest(State(app): State<App>, Query(q): Query<HashMap<String, String>>) -> Response {
    let query = q.get("q").cloned().unwrap_or_default();
    let url = format!(
        "https://suggestqueries.google.com/complete/search?client=firefox&ds=yt&q={}",
        urlencoding(&query)
    );
    match app.http.get(url).send().await {
        Ok(resp) => match resp.text().await {
            Ok(text) => (
                StatusCode::OK,
                [(axum::http::header::CONTENT_TYPE, "application/json")],
                text,
            )
                .into_response(),
            Err(e) => (StatusCode::BAD_GATEWAY, e.to_string()).into_response(),
        },
        Err(e) => (StatusCode::BAD_GATEWAY, e.to_string()).into_response(),
    }
}

fn urlencoding(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
