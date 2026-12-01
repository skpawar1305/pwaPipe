//! Wire models. These are serialised straight to the TypeScript UI, so the
//! field names are the contract with `web/src/lib/types.ts`.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StreamCard {
    pub url: String,
    pub id: String,
    pub title: String,
    pub uploader: String,
    pub uploader_url: Option<String>,
    pub uploader_avatar: Option<String>,
    pub thumbnail: String,
    /// Seconds. 0 means unknown / live / not applicable.
    pub duration: i64,
    pub duration_text: String,
    pub views: Option<u64>,
    pub views_text: String,
    pub uploaded_text: String,
    /// `stream` | `channel` | `playlist`
    pub kind: String,
    pub is_live: bool,
    pub subscribers_text: String,
    pub video_count: Option<u64>,
    pub item_count: i64,
}

impl StreamCard {
    pub fn new(kind: &str) -> Self {
        StreamCard {
            kind: kind.to_string(),
            item_count: -1,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub items: Vec<StreamCard>,
    pub next_page: Option<String>,
    /// Search suggestion echoed back by YouTube (unused for now).
    pub suggestion: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VideoFormat {
    pub itag: i64,
    pub url: String,
    pub mime: String,
    pub codec: String,
    pub quality_label: String,
    pub width: i64,
    pub height: i64,
    pub fps: i64,
    pub bitrate: i64,
    pub content_length: i64,
    /// True when the URL needs a signature/n-sig transform before it will play.
    pub needs_decipher: bool,
    pub audio_track_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StreamInfo {
    pub id: String,
    pub url: String,
    pub title: String,
    pub uploader: String,
    pub uploader_url: Option<String>,
    pub uploader_avatar: Option<String>,
    pub subscribers_text: String,
    pub views: Option<u64>,
    pub views_text: String,
    pub likes: Option<u64>,
    pub likes_text: String,
    pub dislikes_text: String,
    pub upload_date: String,
    pub uploaded_text: String,
    pub description: String,
    pub thumbnail: String,
    pub duration: i64,
    pub is_live: bool,
    /// Progressive (muxed) formats — playable directly in a `<video>`.
    pub formats: Vec<VideoFormat>,
    /// Video-only adaptive formats — need MSE.
    pub video_streams: Vec<VideoFormat>,
    /// Audio-only adaptive formats.
    pub audio_streams: Vec<VideoFormat>,
    pub storyboard_url: String,
    pub related: Vec<StreamCard>,
    pub next_page: Option<String>,
    /// Player JS URL, used by the browser-side cipher solver when a URL needs it.
    pub player_js_url: Option<String>,
    pub related_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ChannelInfo {
    pub url: String,
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
    pub banner: Option<String>,
    pub description: String,
    pub subscribers_text: String,
    pub tabs: Vec<Tab>,
    pub items: Vec<StreamCard>,
    pub next_page: Option<String>,
    /// Params of the tab that was loaded, so the UI can request another one.
    pub tab_params: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Tab {
    pub title: String,
    pub params: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistInfo {
    pub url: String,
    pub id: String,
    pub name: String,
    pub uploader: String,
    pub uploader_url: Option<String>,
    pub thumbnail: String,
    pub description: String,
    pub stream_count: i64,
    pub items: Vec<StreamCard>,
    pub next_page: Option<String>,
}
