//! YouTube (InnerTube) extraction.
//!
//! Two clients are used, and which one matters:
//!
//! * `ANDROID_VR` for `player`. The `WEB` client is PO-token gated in 2026
//!   ("The page needs to be reloaded"), while VR still returns ungated
//!   `googlevideo` URLs without an `n` throttling parameter or a signature
//!   cipher.
//! * `WEB` for `search` / `browse` / `next`. VR's `browse` returns empty tab
//!   bodies, whereas WEB returns the legacy `videoRenderer` for search results
//!   and `lockupViewModel` for grids.

use serde_json::{json, Value};

use crate::error::{Error, Result};
use crate::model::{ChannelInfo, Page, PlaylistInfo, StreamCard, StreamInfo, Tab, VideoFormat};
use crate::net::{Transport, UA_HEADER};
use crate::util::{
    best_thumbnail, browse_id, deep, deep_all, duration_seconds, loose_number, opt_text, text,
    views_text,
};

// ---------------------------------------------------------------------------
// Clients
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Client {
    Web,
    AndroidVr,
    Android,
    Ios,
    Tv,
    WebEmbedded,
}

impl Client {
    pub fn name(self) -> &'static str {
        match self {
            Client::Web => "WEB",
            Client::AndroidVr => "ANDROID_VR",
            Client::Android => "ANDROID",
            Client::Ios => "IOS",
            Client::Tv => "TVHTML5",
            Client::WebEmbedded => "WEB_EMBEDDED_PLAYER",
        }
    }

    fn version(self) -> &'static str {
        match self {
            Client::Web => "2.20241126.01.00",
            Client::AndroidVr => "1.60.19",
            Client::Android => "19.09.37",
            Client::Ios => "19.09.3",
            Client::Tv => "7.20241126.10.00",
            Client::WebEmbedded => "1.20241126.01.00",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Client::Web => "1",
            Client::AndroidVr => "28",
            Client::Android => "3",
            Client::Ios => "5",
            Client::Tv => "7",
            Client::WebEmbedded => "56",
        }
    }

    fn user_agent(self) -> &'static str {
        match self {
            Client::Web => {
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
            }
            Client::AndroidVr => {
                "com.google.android.apps.youtube.vr.oculus/1.60.19 (Linux; U; Android 12; GB) gzip"
            }
            Client::Android => "com.google.android.youtube/19.09.37 (Linux; U; Android 11) gzip",
            Client::Ios => "com.google.ios.youtube/19.09.3 (iPhone16,2; U; CPU iOS 17_5_1 like Mac OS X)",
            Client::Tv => {
                "Mozilla/5.0 (ChromiumStylePlatform) Cobalt/25.lts.30.0-qa (unlike Gecko) \
                 v8/8.8.278.8-jit gles Starboard/17, v8/8.8.278.8-jit gles Starboard/17"
            }
            Client::WebEmbedded => "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
        }
    }

    fn context_body(self) -> Value {
        let mut client = json!({
            "clientName": self.name(),
            "clientVersion": self.version(),
            "hl": "en",
            "gl": "US",
        });
        if matches!(self, Client::Android | Client::Ios | Client::AndroidVr) {
            client["androidSdkVersion"] = json!(30);
            client["osName"] = json!("Android");
            client["osVersion"] = json!("11");
        }
        if self == Client::AndroidVr {
            client["deviceMake"] = json!("Oculus");
            client["deviceModel"] = json!("Quest 3");
        }
        json!({ "client": client })
    }

    pub fn headers(self) -> Vec<(&'static str, &'static str)> {
        vec![
            ("Content-Type", "application/json"),
            ("X-YouTube-Client-Name", self.id()),
            ("X-YouTube-Client-Version", self.version()),
            ("X-Goog-Api-Format-Version", "2"),
            (UA_HEADER, self.user_agent()),
        ]
    }
}

// ---------------------------------------------------------------------------
// Plumbing
// ---------------------------------------------------------------------------

/// `responseContext.visitorData`, cached for the session and replayed on every
/// request. Clients that never send it look much more like a bot to YouTube.
fn visitor_slot() -> &'static std::sync::Mutex<Option<String>> {
    static VISITOR: std::sync::OnceLock<std::sync::Mutex<Option<String>>> =
        std::sync::OnceLock::new();
    VISITOR.get_or_init(|| std::sync::Mutex::new(None))
}

fn visitor_get() -> Option<String> {
    visitor_slot().lock().ok().and_then(|g| g.clone())
}

fn visitor_set(v: &str) {
    if v.is_empty() {
        return;
    }
    if let Ok(mut g) = visitor_slot().lock() {
        if g.is_none() {
            *g = Some(v.to_string());
        }
    }
}

fn now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::now()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as f64)
            .unwrap_or(0.0)
    }
}

/// Player responses are valid for hours, and every extra request raises the
/// chance of tripping YouTube's bot check, so keep them for a few minutes.
struct CachedPlayer {
    at: f64,
    body: String,
}

fn player_cache() -> &'static std::sync::Mutex<std::collections::HashMap<String, CachedPlayer>> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, CachedPlayer>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

const PLAYER_TTL_MS: f64 = 10.0 * 60.0 * 1000.0;

fn cache_get(key: &str) -> Option<String> {
    let map = player_cache().lock().ok()?;
    let hit = map.get(key)?;
    if now_ms() - hit.at < PLAYER_TTL_MS {
        Some(hit.body.clone())
    } else {
        None
    }
}

fn cache_put(key: &str, body: &str) {
    if let Ok(mut map) = player_cache().lock() {
        map.insert(
            key.to_string(),
            CachedPlayer {
                at: now_ms(),
                body: body.to_string(),
            },
        );
        // Keep the map from growing without bound in a long session.
        if map.len() > 32 {
            let oldest = map
                .iter()
                .min_by(|a, b| a.1.at.partial_cmp(&b.1.at).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(k, _)| k.clone());
            if let Some(k) = oldest {
                map.remove(&k);
            }
        }
    }
}

async fn post(
    t: &dyn Transport,
    client: Client,
    endpoint: &str,
    mut body: Value,
) -> Result<Value> {
    let cache_key = if endpoint == "player" {
        body.get("videoId")
            .and_then(Value::as_str)
            .map(|id| format!("{}:{}", client.name(), id))
    } else {
        None
    };
    if let Some(key) = &cache_key {
        if let Some(hit) = cache_get(key) {
            if let Ok(v) = serde_json::from_str::<Value>(&hit) {
                return Ok(v);
            }
        }
    }

    body["context"] = client.context_body();
    if let Some(visitor) = visitor_get() {
        body["context"]["client"]["visitorData"] = Value::String(visitor);
    }

    let mut headers = client.headers();
    let visitor = visitor_get();
    if let Some(v) = &visitor {
        headers.push(("X-Goog-Visitor-Id", v.as_str()));
    }

    let path = format!("youtubei/v1/{endpoint}?prettyPrint=false");
    let raw = t.post(&path, &body.to_string(), &headers).await?;
    let v: Value = serde_json::from_str(&raw)
        .map_err(|e| Error::Parse(format!("{endpoint}: {e}; body starts: {}", head(&raw))))?;

    if let Some(visitor) = v
        .get("responseContext")
        .and_then(|r| r.get("visitorData"))
        .and_then(Value::as_str)
    {
        visitor_set(visitor);
    }
    if let Some(key) = cache_key {
        cache_put(&key, &raw);
    }
    Ok(v)
}

fn head(s: &str) -> String {
    s.chars().take(180).collect()
}

fn playability_error(v: &Value) -> Option<String> {
    let status = deep(v, "playabilityStatus")?;
    let code = status.get("status").and_then(Value::as_str).unwrap_or("");
    if code == "OK" {
        return None;
    }
    let reason = status
        .get("reason")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    Some(format!("{code}: {reason}"))
}

/// Everything that looks like a list item, in document order.
fn collect_items(v: &Value) -> Vec<StreamCard> {
    let mut out = Vec::new();
    walk(v, &mut out);
    out
}

fn walk(v: &Value, out: &mut Vec<StreamCard>) {
    match v {
        Value::Object(map) => {
            // A node that *is* an item: parse and stop descending, so nested
            // thumbnails/overlays can't produce duplicates.
            for (key, parser) in [
                ("videoRenderer", parse_video_renderer as fn(&Value) -> Option<StreamCard>),
                ("compactVideoRenderer", parse_video_renderer),
                ("gridVideoRenderer", parse_video_renderer),
                ("playlistVideoRenderer", parse_playlist_video),
                ("lockupViewModel", parse_lockup),
                ("channelRenderer", parse_channel_renderer),
                ("compactChannelRenderer", parse_channel_renderer),
                ("gridChannelRenderer", parse_channel_renderer),
                ("playlistRenderer", parse_playlist_renderer),
                ("gridPlaylistRenderer", parse_playlist_renderer),
            ] {
                if let Some(node) = map.get(key) {
                    if let Some(card) = parser(node) {
                        out.push(card);
                    }
                    return;
                }
            }
            for val in map.values() {
                walk(val, out);
            }
        }
        Value::Array(items) => {
            for val in items {
                walk(val, out);
            }
        }
        _ => {}
    }
}

fn continuation_of(v: &Value) -> Option<String> {
    for key in [
        "nextContinuationData",
        "continuationCommand",
        "reloadContinuationData",
    ] {
        if let Some(node) = deep(v, key) {
            if let Some(token) = node.get("continuation").and_then(Value::as_str) {
                return Some(token.to_string());
            }
            if let Some(token) = node.get("token").and_then(Value::as_str) {
                return Some(token.to_string());
            }
        }
    }
    None
}

fn uploader_of(v: &Value) -> (String, Option<String>, Option<String>) {
    // NewPipe shows the channel name under every row, so this must be robust.
    let byline = deep(v, "longBylineText")
        .or_else(|| deep(v, "shortBylineText"))
        .or_else(|| deep(v, "ownerText"));
    let name = byline.map(text).unwrap_or_default();
    let nav = byline
        .and_then(|b| deep(b, "navigationEndpoint"))
        .cloned()
        .unwrap_or(Value::Null);
    let browse = browse_id(&nav).unwrap_or_default();
    let url = if browse.is_empty() {
        None
    } else {
        Some(crate::util::canonical_channel_url(&browse, ""))
    };
    let avatar = deep(v, "channelThumbnail")
        .map(best_thumbnail)
        .filter(|s| !s.is_empty());
    (name, url, avatar)
}

fn is_live(v: &Value) -> bool {
    let mut found = Vec::new();
    deep_all(v, "badges", &mut found);
    let hay = found
        .iter()
        .map(|b| b.to_string())
        .collect::<Vec<_>>()
        .join(" ");
    hay.contains("LIVE") || hay.contains("\"live\"") || hay.contains("Live now")
}

fn parse_video_renderer(v: &Value) -> Option<StreamCard> {
    let id = v.get("videoId").and_then(Value::as_str)?.to_string();
    let mut card = StreamCard::new("stream");
    card.id = id.clone();
    card.url = format!("https://www.youtube.com/watch?v={id}");
    card.title = opt_text(v.get("title")).unwrap_or_else(|| "Untitled".into());
    let (uploader, uploader_url, avatar) = uploader_of(v);
    card.uploader = uploader;
    card.uploader_url = uploader_url;
    card.uploader_avatar = avatar;
    card.thumbnail = deep(v, "thumbnail").map(best_thumbnail).unwrap_or_default();
    card.duration_text = opt_text(v.get("lengthText")).unwrap_or_default();
    card.duration = duration_seconds(&card.duration_text);
    let raw_views = opt_text(v.get("viewCountText"))
        .or_else(|| opt_text(v.get("shortViewCountText")))
        .unwrap_or_default();
    card.views_text = views_text(&raw_views);
    card.views = loose_number(&raw_views);
    card.uploaded_text = opt_text(v.get("publishedTimeText"))
        .or_else(|| opt_text(v.get("videoInfo")))
        .unwrap_or_default();
    card.is_live = is_live(v) || card.uploaded_text.to_lowercase().contains("live");
    Some(card)
}

fn parse_playlist_video(v: &Value) -> Option<StreamCard> {
    let id = v.get("videoId").and_then(Value::as_str)?.to_string();
    let mut card = StreamCard::new("stream");
    card.id = id.clone();
    card.url = format!("https://www.youtube.com/watch?v={id}");
    card.title = opt_text(v.get("title")).unwrap_or_else(|| "Untitled".into());
    let (uploader, uploader_url, avatar) = uploader_of(v);
    card.uploader = uploader;
    card.uploader_url = uploader_url;
    card.uploader_avatar = avatar;
    card.thumbnail = deep(v, "thumbnail").map(best_thumbnail).unwrap_or_default();
    card.duration_text = opt_text(v.get("lengthText")).unwrap_or_default();
    card.duration = duration_seconds(&card.duration_text);
    if let Some(index) = v.get("index").and_then(deep_index) {
        card.item_count = index;
    }
    Some(card)
}

fn deep_index(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

/// `lockupViewModel` — the renderer YouTube uses for grids (channel videos,
/// related, home shelves) in 2025/2026.
fn parse_lockup(v: &Value) -> Option<StreamCard> {
    let id = v.get("contentId").and_then(Value::as_str)?.to_string();
    let ctype = v
        .get("contentType")
        .and_then(Value::as_str)
        .unwrap_or("LOCKUP_CONTENT_TYPE_VIDEO");
    let kind = match ctype {
        "LOCKUP_CONTENT_TYPE_PLAYLIST" | "LOCKUP_CONTENT_TYPE_PODCAST" => "playlist",
        "LOCKUP_CONTENT_TYPE_CHANNEL" => "channel",
        _ => "stream",
    };
    let mut card = StreamCard::new(kind);
    card.id = id.clone();
    card.url = match kind {
        "playlist" => format!("https://www.youtube.com/playlist?list={id}"),
        "channel" => format!("https://www.youtube.com/channel/{id}"),
        _ => format!("https://www.youtube.com/watch?v={id}"),
    };

    let meta = deep(v, "lockupMetadataViewModel");
    card.title = meta
        .and_then(|m| m.get("title"))
        .map(text)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Untitled".into());

    // Row 0 is normally the channel, row 1 is "views • age" — and YouTube
    // sometimes sends a bare count ("6.1B") with no "views" word, so classify by
    // shape rather than by position.
    let mut parts: Vec<String> = Vec::new();
    let mut rows = Vec::new();
    deep_all(v, "metadataParts", &mut rows);
    for row in rows {
        if let Some(arr) = row.as_array() {
            for part in arr {
                if let Some(t) = part.get("text").map(text) {
                    if !t.trim().is_empty() {
                        parts.push(t);
                    }
                }
            }
        }
    }
    for p in &parts {
        let low = p.to_lowercase();
        let num = loose_number(p);
        let is_age = low.contains("ago")
            || low.starts_with("streamed")
            || low.contains("premiere")
            || low.contains("scheduled");
        if is_age && card.uploaded_text.is_empty() {
            card.uploaded_text = p.clone();
        } else if low.contains("subscriber") && card.subscribers_text.is_empty() {
            card.subscribers_text = p.clone();
        } else if (low.contains("video") || low.contains("episode") || low.contains("track"))
            && card.item_count < 0
        {
            card.item_count = num.unwrap_or(0) as i64;
        } else if card.uploader.is_empty() && num.is_none() {
            card.uploader = p.clone();
        } else if card.views_text.is_empty() && num.is_some() {
            card.views = num;
            card.views_text = views_text(p);
        }
    }
    if card.views_text.is_empty() && card.views.is_some() {
        card.views_text = views_text(&card.views.unwrap_or(0).to_string());
    }

    let chan = deep(v, "metadataParts")
        .or_else(|| deep(meta.unwrap_or(&Value::Null), "image"))
        .map(best_thumbnail)
        .unwrap_or_default();
    card.uploader_avatar = Some(chan).filter(|s| !s.is_empty());

    card.thumbnail = deep(v, "thumbnailViewModel")
        .map(best_thumbnail)
        .or_else(|| deep(v, "contentImage").map(best_thumbnail))
        .unwrap_or_default();

    // Duration badge, e.g. "4:13" or "LIVE".
    if let Some(badges) = deep(v, "thumbnailBottomOverlayViewModel") {
        let s = badges.to_string();
        let mut cands = Vec::new();
        deep_all(badges, "text", &mut cands);
        for c in cands {
            let t = text(c);
            let look_live = t.to_lowercase().contains("live");
            if look_live {
                card.is_live = true;
                card.duration_text = "LIVE".into();
                break;
            }
            if duration_seconds(&t) > 0 {
                card.duration_text = t.clone();
                card.duration = duration_seconds(&t);
                break;
            }
        }
        let _ = s;
    }
    if card.uploaded_text.to_lowercase().contains("live") {
        card.is_live = true;
    }
    Some(card)
}

fn parse_channel_renderer(v: &Value) -> Option<StreamCard> {
    let id = v
        .get("channelId")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| deep(v, "browseId").and_then(Value::as_str).map(str::to_string))?;
    let mut card = StreamCard::new("channel");
    card.id = id.clone();
    card.url = crate::util::canonical_channel_url(&id, "");
    card.title = opt_text(v.get("title")).unwrap_or_else(|| "Channel".into());
    card.uploader = card.title.clone();
    card.thumbnail = deep(v, "thumbnail").map(best_thumbnail).unwrap_or_default();
    card.uploader_avatar = Some(card.thumbnail.clone());
    card.subscribers_text = opt_text(v.get("subscriberCountText"))
        .or_else(|| opt_text(v.get("videoCountText")))
        .unwrap_or_default();
    card.views_text = opt_text(v.get("videoCountText")).unwrap_or_default();
    card.item_count = loose_number(&card.views_text).unwrap_or(0) as i64;
    Some(card)
}

fn parse_playlist_renderer(v: &Value) -> Option<StreamCard> {
    let id = v
        .get("playlistId")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| {
            deep(v, "navigationEndpoint")
                .and_then(|n| deep(n, "playlistId"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })?;
    let mut card = StreamCard::new("playlist");
    card.id = id.clone();
    card.url = format!("https://www.youtube.com/playlist?list={id}");
    card.title = opt_text(v.get("title")).unwrap_or_else(|| "Playlist".into());
    let (uploader, uploader_url, _) = uploader_of(v);
    card.uploader = uploader;
    card.uploader_url = uploader_url;
    card.thumbnail = deep(v, "thumbnail").map(best_thumbnail).unwrap_or_default();
    let count = opt_text(v.get("videoCountText"))
        .or_else(|| opt_text(v.get("videoCountShortText")))
        .unwrap_or_default();
    card.views_text = count.clone();
    card.item_count = loose_number(&count).unwrap_or(0) as i64;
    let mut thumbs = Vec::new();
    deep_all(v, "thumbnails", &mut thumbs);
    Some(card)
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

pub fn video_id(input: &str) -> Result<String> {
    let input = input.trim();
    if input.len() == 11
        && input
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Ok(input.to_string());
    }
    for marker in ["v=", "/shorts/", "/live/", "/embed/", "youtu.be/", "/v/"] {
        if let Some(pos) = input.find(marker) {
            let rest = &input[pos + marker.len()..];
            let id: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if id.len() == 11 {
                return Ok(id);
            }
        }
    }
    if input.starts_with("http") {
        return Err(Error::Unsupported(format!("no video id in {input}")));
    }
    if !input.is_empty() && input.len() <= 20 {
        return Ok(input.to_string());
    }
    Err(Error::Unsupported(format!("cannot parse video url: {input}")))
}

pub fn playlist_id(input: &str) -> Result<String> {
    let input = input.trim();
    if let Some(pos) = input.find("list=") {
        let rest = &input[pos + 5..];
        let id: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if !id.is_empty() {
            return Ok(id);
        }
    }
    if input.len() >= 13 && !input.contains('/') {
        return Ok(input.to_string());
    }
    Err(Error::Unsupported(format!("cannot parse playlist url: {input}")))
}

pub async fn search(
    t: &dyn Transport,
    query: &str,
    next: Option<&str>,
) -> Result<Page> {
    let body = match next {
        Some(token) => json!({ "continuation": token }),
        None => json!({
            "query": query,
            // Filter: videos only by default; the UI can request others later.
            "params": "EgIQAQ%3D%3D",
        }),
    };
    let v = post(t, Client::Web, "search", body).await?;
    let items = collect_items(&v);
    Ok(Page {
        items,
        next_page: continuation_of(&v),
        suggestion: None,
    })
}

pub async fn video_info(t: &dyn Transport, input: &str) -> Result<StreamInfo> {
    let id = video_id(input)?;

    // 1. Player response, with client fallback.
    let mut last_err = String::new();
    let mut player = Value::Null;
    for client in [
        Client::AndroidVr,
        Client::Android,
        Client::Ios,
        Client::WebEmbedded,
    ] {
        match post(
            t,
            client,
            "player",
            json!({
                "videoId": id,
                "contentCheckOk": true,
                "racyCheckOk": true,
            }),
        )
        .await
        {
            Ok(v) => {
                if let Some(err) = playability_error(&v) {
                    last_err = format!("{} ({} client)", err, client.name());
                    continue;
                }
                player = v;
                break;
            }
            Err(e) => last_err = e.to_string(),
        }
    }
    if player.is_null() {
        // Distinguish "this specific video is restricted" from "YouTube wants a
        // bot check", because only the second one is actionable by the user.
        let msg = if last_err.contains("not a bot") || last_err.contains("LOGIN_REQUIRED") {
            "YouTube asked for a bot check on this video (\"Sign in to confirm you're not a bot\"). \
             That is YouTube throttling this IP address, not a pwaPipe fault. Wait a few minutes, \
             try another network, or play a video that already resolved."
                .to_string()
        } else if last_err.is_empty() {
            "all player clients failed".to_string()
        } else {
            last_err
        };
        return Err(Error::Player(msg));
    }

    let details = deep(&player, "videoDetails").cloned().unwrap_or(Value::Null);
    let mut info = StreamInfo {
        id: id.clone(),
        url: format!("https://www.youtube.com/watch?v={id}"),
        title: details
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("Untitled")
            .to_string(),
        uploader: details
            .get("author")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        description: details
            .get("shortDescription")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        duration: details
            .get("lengthSeconds")
            .and_then(Value::as_str)
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0),
        thumbnail: deep(&player, "thumbnail")
            .map(best_thumbnail)
            .unwrap_or_default(),
        is_live: details
            .get("isLiveContent")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        player_js_url: None,
        ..Default::default()
    };
    if let Some(views) = details.get("viewCount").and_then(Value::as_str) {
        info.views = views.parse::<u64>().ok();
        info.views_text = format!("{} views", thousands(info.views.unwrap_or(0)));
    }
    if let Some(channel_id) = details.get("channelId").and_then(Value::as_str) {
        info.uploader_url = Some(format!("https://www.youtube.com/channel/{channel_id}"));
    }

    // 2. Formats.
    if let Some(sd) = deep(&player, "streamingData") {
        if let Some(formats) = sd.get("formats").and_then(Value::as_array) {
            info.formats = formats.iter().filter_map(parse_format).collect();
        }
        if let Some(adaptive) = sd.get("adaptiveFormats").and_then(Value::as_array) {
            for f in adaptive.iter().filter_map(parse_format) {
                if f.mime.starts_with("audio") {
                    info.audio_streams.push(f);
                } else {
                    info.video_streams.push(f);
                }
            }
        }
    }

    // 3. Storyboard spec (raw; the UI parses the level table).
    if let Some(sb) = deep(&player, "playerStoryboardSpecRenderer") {
        if let Some(spec) = sb.get("spec").and_then(Value::as_str) {
            info.storyboard_url = spec.to_string();
        }
    }

    // 4. Watch-page metadata + related items (needs the WEB client, because
    //    VR's `next` omits the primary/secondary info renderers entirely).
    if let Ok(next) = post(t, Client::Web, "next", json!({ "videoId": id })).await {
        enrich_from_next(&next, &mut info);
    }

    // Playable-URL sanity: sort best-first so the UI can just take [0].
    info.video_streams.sort_by(|a, b| b.bitrate.cmp(&a.bitrate));
    info.audio_streams.sort_by(|a, b| b.bitrate.cmp(&a.bitrate));
    Ok(info)
}

fn parse_format(v: &Value) -> Option<VideoFormat> {
    let itag = v.get("itag").and_then(Value::as_i64)?;
    let mime = v
        .get("mimeType")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let codec = mime
        .split("codecs=\"")
        .nth(1)
        .map(|s| s.trim_end_matches('"').to_string())
        .unwrap_or_default();
    let mut url = v.get("url").and_then(Value::as_str).unwrap_or("").to_string();
    let mut needs_decipher = false;
    if url.is_empty() {
        // `signatureCipher: "s=...&sp=sig&url=..."` — needs the player JS.
        if let Some(cipher) = v
            .get("signatureCipher")
            .or_else(|| v.get("cipher"))
            .and_then(Value::as_str)
        {
            needs_decipher = true;
            if let Some(inner) = cipher.split("url=").nth(1) {
                url = urlencoding::decode(inner).map(|c| c.into_owned()).unwrap_or_default();
            }
        }
    }
    if url.contains("&n=") || url.contains("?n=") {
        needs_decipher = true;
    }
    Some(VideoFormat {
        itag,
        url,
        mime,
        codec,
        quality_label: v
            .get("qualityLabel")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        width: v.get("width").and_then(Value::as_i64).unwrap_or(0),
        height: v.get("height").and_then(Value::as_i64).unwrap_or(0),
        fps: v.get("fps").and_then(Value::as_i64).unwrap_or(0),
        bitrate: v
            .get("bitrate")
            .and_then(Value::as_i64)
            .or_else(|| v.get("averageBitrate").and_then(Value::as_i64))
            .unwrap_or(0),
        content_length: v
            .get("contentLength")
            .and_then(|c| c.as_i64().or_else(|| c.as_str().and_then(|s| s.parse().ok())))
            .unwrap_or(0),
        needs_decipher,
        audio_track_name: None,
    })
}

fn enrich_from_next(next: &Value, info: &mut StreamInfo) {
    let primary = deep(next, "videoPrimaryInfoRenderer");
    if let Some(p) = primary {
        if let Some(t) = opt_text(p.get("title")) {
            info.title = t;
        }
        if let Some(vc) = deep(p, "videoViewCountRenderer") {
            let t = opt_text(vc.get("viewCount")).unwrap_or_default();
            if !t.is_empty() {
                info.views_text = t.clone();
                info.views = loose_number(&t).or(info.views);
            }
        }
        if let Some(d) = opt_text(p.get("dateText")) {
            info.upload_date = d;
        }
        if let Some(d) = opt_text(p.get("relativeDateText")) {
            info.uploaded_text = d;
        }
    }

    // Likes live outside the primary renderer (engagement panel / button
    // view-model), so search the whole response for the LIKE button title.
    if let Some(lb) = deep(next, "likeButtonViewModel") {
        let mut texts = Vec::new();
        deep_all(lb, "title", &mut texts);
        for t in texts {
            let s = text(t);
            if loose_number(&s).is_some() && !s.contains(':') && s.len() <= 12 {
                info.likes = loose_number(&s);
                info.likes_text = s;
                break;
            }
        }
    }

    if let Some(s) = deep(next, "videoSecondaryInfoRenderer") {
        if let Some(owner) = deep(s, "videoOwnerRenderer") {
            if let Some(t) = opt_text(owner.get("title")) {
                info.uploader = t;
            }
            info.uploader_avatar = deep(owner, "thumbnail")
                .map(best_thumbnail)
                .filter(|x| !x.is_empty());
            if let Some(subs) = opt_text(owner.get("subscriberCountText")) {
                info.subscribers_text = subs;
            }
            if let Some(browse) = deep(owner, "browseId").and_then(Value::as_str) {
                info.uploader_url = Some(format!("https://www.youtube.com/channel/{browse}"));
            }
        }
        if let Some(desc) = deep(s, "attributedDescription").and_then(|d| d.get("content")) {
            let t = text(desc);
            if !t.is_empty() {
                info.description = t;
            }
        }
    }

    // Related videos: both classic and lockup renderers are handled by the walker.
    info.related = collect_items(next);
    info.next_page = continuation_of(next);
}

fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub async fn channel(
    t: &dyn Transport,
    input: &str,
    tab_params: Option<&str>,
    next: Option<&str>,
) -> Result<ChannelInfo> {
    let browse = resolve_channel(t, input).await?;
    let mut info = ChannelInfo {
        url: crate::util::canonical_channel_url(&browse, ""),
        id: browse.clone(),
        ..Default::default()
    };

    let body = match (next, tab_params) {
        (Some(token), _) => json!({ "continuation": token }),
        (None, Some(p)) => json!({ "browseId": browse, "params": p }),
        (None, None) => json!({ "browseId": browse }),
    };

    let v = post(t, Client::Web, "browse", body).await?;

    if let Some(meta) = deep(&v, "channelMetadataRenderer") {
        info.name = meta
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        info.description = meta
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        info.avatar = deep(meta, "avatar").map(best_thumbnail).filter(|s| !s.is_empty());
        if let Some(external) = meta.get("externalId").and_then(Value::as_str) {
            info.id = external.to_string();
        }
    }
    if let Some(header) = deep(&v, "pageHeaderViewModel") {
        info.banner = deep(header, "banner")
            .or_else(|| deep(header, "image"))
            .map(best_thumbnail)
            .filter(|s| !s.is_empty());
    }
    if info.name.is_empty() {
        info.name = deep(&v, "pageTitle")
            .map(text)
            .filter(|s| !s.is_empty())
            .unwrap_or_default();
    }

    // Tabs, with the params needed to fetch each one.
    let mut tabs = Vec::new();
    let mut raw_tabs = Vec::new();
    deep_all(&v, "tabRenderer", &mut raw_tabs);
    for tab in raw_tabs {
        let title = opt_text(tab.get("title")).unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let params = deep(tab, "browseEndpoint")
            .and_then(|b| b.get("params"))
            .and_then(Value::as_str)
            .map(str::to_string);
        tabs.push(Tab { title, params });
    }
    if !tabs.is_empty() {
        info.tabs = tabs;
    }

    info.items = collect_items(&v);
    info.next_page = continuation_of(&v);
    info.tab_params = tab_params.map(str::to_string);
    info.subscribers_text = subscribers_from(&v.to_string());
    Ok(info)
}

/// YouTube puts "15.8M subscribers" inside a text run with bidi marks around it,
/// so scrape it rather than guess at a renderer path.
fn subscribers_from(raw: &str) -> String {
    let needle = " subscribers";
    let mut best = String::new();
    let mut from = 0;
    while let Some(rel) = raw[from..].find(needle) {
        let pos = from + rel;
        let start = raw[..pos]
            .rfind(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',' || c == 'K' || c == 'M' || c == 'B'))
            .map(|i| {
                i + raw[i..].chars().next().map(char::len_utf8).unwrap_or(1)
            })
            .unwrap_or(0);
        let candidate = raw[start..pos].trim().to_string();
        if !candidate.is_empty() && candidate.chars().any(|c| c.is_ascii_digit()) {
            best = format!("{candidate} subscribers");
            break;
        }
        from = pos + needle.len();
    }
    best
}

/// Handles (`@name`), `/c/`, `/user/` and raw `UC…` ids all land here.
///
/// Only `UC…` ids can be passed to `browse` directly — Google answers a handle
/// with `400 INVALID_ARGUMENT` — so everything else goes through InnerTube's
/// `navigation/resolve_url`, which maps a URL to its `browseEndpoint.browseId`.
async fn resolve_channel(t: &dyn Transport, input: &str) -> Result<String> {
    let trimmed = input.trim();
    if trimmed.starts_with("UC") && trimmed.len() > 20 && !trimmed.contains('/') {
        return Ok(trimmed.to_string());
    }
    let url = if trimmed.starts_with("http") {
        trimmed.to_string()
    } else if trimmed.starts_with('@') {
        format!("https://www.youtube.com/{trimmed}")
    } else if trimmed.starts_with('/') {
        format!("https://www.youtube.com{trimmed}")
    } else {
        format!("https://www.youtube.com/@{trimmed}")
    };
    if let Some(pos) = url.find("/channel/") {
        let rest = &url[pos + 9..];
        let id: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if id.starts_with("UC") {
            return Ok(id);
        }
    }
    let v = post(
        t,
        Client::Web,
        "navigation/resolve_url",
        json!({ "url": url }),
    )
    .await?;
    if let Some(id) = deep(&v, "browseId").and_then(Value::as_str) {
        if !id.is_empty() {
            return Ok(id.to_string());
        }
    }
    Err(Error::Unsupported(format!("cannot resolve channel: {input}")))
}

pub async fn playlist(
    t: &dyn Transport,
    input: &str,
    next: Option<&str>,
) -> Result<PlaylistInfo> {
    let raw_id = playlist_id(input)?;
    let browse = if raw_id.starts_with("VL") {
        raw_id.clone()
    } else {
        format!("VL{raw_id}")
    };
    let body = match next {
        Some(token) => json!({ "continuation": token }),
        None => json!({ "browseId": browse }),
    };
    let v = post(t, Client::Web, "browse", body).await?;

    let mut info = PlaylistInfo {
        url: format!("https://www.youtube.com/playlist?list={raw_id}"),
        id: raw_id,
        ..Default::default()
    };

    if let Some(h) = deep(&v, "playlistHeaderRenderer") {
        info.name = opt_text(h.get("title")).unwrap_or_default();
        info.uploader = opt_text(h.get("ownerText")).unwrap_or_default();
        info.description = opt_text(h.get("descriptionText")).unwrap_or_default();
        info.thumbnail = deep(h, "playlistHeaderBanner")
            .map(best_thumbnail)
            .unwrap_or_default();
        let count = opt_text(h.get("numVideosText")).unwrap_or_default();
        info.stream_count = loose_number(&count).unwrap_or(0) as i64;
    }
    if info.name.is_empty() {
        info.name = deep(&v, "pageTitle")
            .map(text)
            .filter(|s| !s.is_empty())
            .unwrap_or_default();
    }
    if let Some(desc) = deep(&v, "descriptionText") {
        if info.description.is_empty() {
            info.description = text(desc);
        }
    }
    if info.uploader.is_empty() {
        let (up, up_url, _) = uploader_of(&v);
        info.uploader = up;
        info.uploader_url = up_url;
    }
    if info.thumbnail.is_empty() {
        info.thumbnail = deep(&v, "thumbnail").map(best_thumbnail).unwrap_or_default();
    }

    info.items = collect_items(&v);
    if info.stream_count == 0 {
        info.stream_count = info.items.len() as i64;
    }
    info.next_page = continuation_of(&v);
    Ok(info)
}
