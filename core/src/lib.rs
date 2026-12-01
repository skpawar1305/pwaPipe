//! pwapipe-core — YouTube extraction core for the pwapipe PWA.
//!
//! The same code runs natively (behind `pwapipe-cli`, for testing against the
//! live site without a browser) and in the browser via `wasm-bindgen`. HTTP is
//! abstracted behind [`net::Transport`]; in the browser every request goes
//! through the local dev proxy, since YouTube sends no CORS headers.

pub mod error;
pub mod model;
pub mod net;
pub mod util;
pub mod yt;

pub use error::{Error, Result};
pub use model::*;

/// Envelope so the TypeScript side never has to distinguish a thrown exception
/// from a normal return: everything is `{ok, data}` or `{ok, error}`.
fn envelope<T: serde::Serialize>(r: Result<T>) -> String {
    match r {
        Ok(v) => serde_json::json!({ "ok": true, "data": v }).to_string(),
        Err(e) => serde_json::json!({ "ok": false, "error": e.to_string() }).to_string(),
    }
}

// ---------------------------------------------------------------------------
// Browser entry points
// ---------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
mod wasm_api {
    use super::*;
    use crate::net::ProxyTransport;
    use wasm_bindgen::prelude::*;

    fn transport(base: &str) -> ProxyTransport {
        ProxyTransport::new(base)
    }

    #[wasm_bindgen]
    pub async fn yt_search(base: String, query: String, next: Option<String>) -> String {
        let t = transport(&base);
        envelope(yt::search(&t, &query, next.as_deref()).await)
    }

    #[wasm_bindgen]
    pub async fn yt_video(base: String, url: String) -> String {
        let t = transport(&base);
        envelope(yt::video_info(&t, &url).await)
    }

    #[wasm_bindgen]
    pub async fn yt_channel(
        base: String,
        url: String,
        tab_params: Option<String>,
        next: Option<String>,
    ) -> String {
        let t = transport(&base);
        envelope(yt::channel(&t, &url, tab_params.as_deref(), next.as_deref()).await)
    }

    #[wasm_bindgen]
    pub async fn yt_playlist(base: String, url: String, next: Option<String>) -> String {
        let t = transport(&base);
        envelope(yt::playlist(&t, &url, next.as_deref()).await)
    }

    #[wasm_bindgen]
    pub fn core_version() -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }
}
