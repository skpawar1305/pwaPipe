//! Transport abstraction.
//!
//! The extraction logic never talks HTTP itself; it hands a *relative* InnerTube
//! path plus the headers describing the client to a `Transport`. That lets the
//! same code run natively (CLI, tests) and in the browser behind the dev proxy.
//!
//! Header note: `User-Agent` is a forbidden header name in `fetch()`, so the
//! browser cannot set it. We therefore always pass the desired UA as
//! `X-PW-UA`, and both transports translate it into a real `User-Agent`.

use crate::error::{Error, Result};

pub const UA_HEADER: &str = "X-PW-UA";

#[async_trait::async_trait(?Send)]
pub trait Transport {
    /// POST JSON to `https://www.youtube.com/{path}`.
    async fn post(&self, path: &str, body: &str, headers: &[(&str, &str)]) -> Result<String>;

    /// GET an absolute YouTube URL (player JS). The browser route proxies it.
    async fn get(&self, url: &str) -> Result<String>;
}

// ---------------------------------------------------------------------------
// Browser transport: everything goes through the local dev proxy.
// ---------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub struct ProxyTransport {
    pub base: String,
}

#[cfg(target_arch = "wasm32")]
impl ProxyTransport {
    pub fn new(base: &str) -> Self {
        ProxyTransport {
            base: base.trim_end_matches('/').to_string(),
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[async_trait::async_trait(?Send)]
impl Transport for ProxyTransport {
    async fn post(&self, path: &str, body: &str, headers: &[(&str, &str)]) -> Result<String> {
        let url = format!("{}/yt/{}", self.base, path);
        fetch_text(&url, Some(body), headers).await
    }

    async fn get(&self, url: &str) -> Result<String> {
        let proxied = format!(
            "{}/js?url={}",
            self.base,
            urlencoding::encode(url).to_string()
        );
        fetch_text(&proxied, None, &[]).await
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_text(
    url: &str,
    body: Option<&str>,
    headers: &[(&str, &str)],
) -> Result<String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    // `window()` is `None` inside a Worker, so reach for the global `fetch`
    // instead — it exists in both a window and a worker scope.
    let global = js_sys::global();
    let fetch = js_sys::Reflect::get(&global, &JsValue::from_str("fetch"))
        .ok()
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
        .ok_or_else(|| Error::Transport("fetch() is unavailable in this context".into()))?;

    let opts = web_sys::RequestInit::new();
    match body {
        Some(b) => {
            opts.set_method("POST");
            opts.set_body(&JsValue::from_str(b));
        }
        None => opts.set_method("GET"),
    }

    let h = web_sys::Headers::new().map_err(|e| Error::Transport(fmt_js(e)))?;
    for (k, v) in headers {
        h.set(k, v).map_err(|e| Error::Transport(fmt_js(e)))?;
    }
    if body.is_some() {
        h.set("Content-Type", "application/json").ok();
    }
    opts.set_headers(&h);

    let req = web_sys::Request::new_with_str_and_init(url, &opts)
        .map_err(|e| Error::Transport(fmt_js(e)))?;
    let promise = fetch
        .call1(&global, &req)
        .map_err(|e| Error::Transport(fmt_js(e)))?;
    let resp_val = JsFuture::from(js_sys::Promise::from(promise))
        .await
        .map_err(|e| Error::Transport(fmt_js(e)))?;
    let resp: web_sys::Response = resp_val
        .dyn_into()
        .map_err(|_| Error::Transport("fetch did not return a Response".into()))?;
    if !resp.ok() {
        return Err(Error::Transport(format!("HTTP {} from {url}", resp.status())));
    }
    let text = JsFuture::from(resp.text().map_err(|e| Error::Transport(fmt_js(e)))?)
        .await
        .map_err(|e| Error::Transport(fmt_js(e)))?;
    text.as_string()
        .ok_or_else(|| Error::Transport("response body was not a string".into()))
}

#[cfg(target_arch = "wasm32")]
fn fmt_js(e: wasm_bindgen::JsValue) -> String {
    use wasm_bindgen::JsCast;
    if let Some(s) = e.dyn_ref::<js_sys::Error>() {
        return s.message().into();
    }
    e.as_string().unwrap_or_else(|| format!("{e:?}"))
}
