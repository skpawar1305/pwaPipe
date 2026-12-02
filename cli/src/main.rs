//! Native harness. Its only job is to prove the extraction core works against
//! the live site without any browser, wasm or proxy in the loop.
//!
//!   cargo run -p pwaPipe-cli -- info   dQw4w9WgXcQ
//!   cargo run -p pwaPipe-cli -- search "lofi hip hop"
//!   cargo run -p pwaPipe-cli -- channel @LofiGirl
//!   cargo run -p pwaPipe-cli -- playlist <url-or-id>
//!   cargo run -p pwaPipe-cli -- json info dQw4w9WgXcQ

use pwapipe_core::model::StreamCard;
use pwapipe_core::net::{Transport, UA_HEADER};
use pwapipe_core::{yt, Error, Result};

struct Native;

#[async_trait::async_trait(?Send)]
impl Transport for Native {
    async fn post(&self, path: &str, body: &str, headers: &[(&str, &str)]) -> Result<String> {
        let url = format!("https://www.youtube.com/{path}");
        let mut rb = reqwest::Client::new()
            .post(&url)
            .body(body.to_string())
            .header("Origin", "https://www.youtube.com");
        for (k, v) in headers {
            if *k == UA_HEADER {
                rb = rb.header("User-Agent", *v);
            } else {
                rb = rb.header(*k, *v);
            }
        }
        let resp = rb.send().await.map_err(|e| Error::Transport(e.to_string()))?;
        let status = resp.status();
        let text = resp.text().await.map_err(|e| Error::Transport(e.to_string()))?;
        if !status.is_success() {
            return Err(Error::Transport(format!("HTTP {status}: {}", head(&text))));
        }
        Ok(text)
    }

    async fn get(&self, url: &str) -> Result<String> {
        let resp = reqwest::Client::new()
            .get(url)
            .header("User-Agent", "Mozilla/5.0")
            .send()
            .await
            .map_err(|e| Error::Transport(e.to_string()))?;
        resp.text().await.map_err(|e| Error::Transport(e.to_string()))
    }
}

fn head(s: &str) -> String {
    s.chars().take(160).collect()
}

fn print_card(c: &StreamCard) {
    let dur = if c.duration_text.is_empty() {
        "-".to_string()
    } else {
        c.duration_text.clone()
    };
    println!(
        "  [{kind}] {title}\n        {uploader} | {views} | {age} | {dur} | {id}",
        kind = c.kind,
        title = truncate(&c.title, 70),
        uploader = truncate(&c.uploader, 30),
        views = if c.views_text.is_empty() {
            "-"
        } else {
            &c.views_text
        },
        age = if c.uploaded_text.is_empty() {
            "-"
        } else {
            &c.uploaded_text
        },
        dur = dur,
        id = c.id
    );
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    s.chars().take(n).collect::<String>() + "…"
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: pwaPipe-cli <info|search|channel|playlist|json> <arg> [next-token]");
        std::process::exit(2);
    }
    let t = Native;
    let raw = args[0] == "json";
    let cmd = if raw { args[1].as_str() } else { args[0].as_str() };
    let arg = if raw {
        args.get(2).cloned().unwrap_or_default()
    } else {
        args.get(1).cloned().unwrap_or_default()
    };
    let next = if raw { args.get(3) } else { args.get(2) };

    match cmd {
        "info" => match yt::video_info(&t, &arg).await {
            Ok(info) => {
                if raw {
                    println!("{}", serde_json::to_string_pretty(&info).unwrap());
                    return;
                }
                println!("{}", info.title);
                println!(
                    "  by {} | {} | {} | {} | {} | {}",
                    info.uploader,
                    info.views_text,
                    if info.uploaded_text.is_empty() { "-" } else { &info.uploaded_text },
                    info.subscribers_text,
                    info.likes_text,
                    if info.duration > 0 { format!("{}s", info.duration) } else { "-".into() }
                );
                println!("  progressive: {}", info.formats.len());
                for f in &info.formats {
                    println!(
                        "    itag {} {} {} {}x{} {}kbps{}",
                        f.itag,
                        f.mime,
                        f.quality_label,
                        f.width,
                        f.height,
                        f.bitrate / 1000,
                        if f.needs_decipher { " [NEEDS DECIPHER]" } else { "" }
                    );
                }
                println!("  video-only: {}", info.video_streams.len());
                for f in info.video_streams.iter().take(8) {
                    println!(
                        "    itag {} {} {} {}x{} {}fps {}kbps",
                        f.itag, f.mime, f.quality_label, f.width, f.height, f.fps, f.bitrate / 1000
                    );
                }
                println!("  audio-only: {}", info.audio_streams.len());
                for f in info.audio_streams.iter().take(5) {
                    println!(
                        "    itag {} {} {} {}kbps",
                        f.itag,
                        f.mime,
                        f.codec,
                        f.bitrate / 1000
                    );
                }
                println!("  storyboard: {}", if info.storyboard_url.is_empty() { "no" } else { "yes" });
                println!("  related: {} (next: {})", info.related.len(), info.next_page.is_some());
                for c in info.related.iter().take(5) {
                    print_card(c);
                }
            }
            Err(e) => eprintln!("error: {e}"),
        },
        "search" => match yt::search(&t, &arg, next.map(String::as_str)).await {
            Ok(page) => {
                if raw {
                    println!("{}", serde_json::to_string_pretty(&page).unwrap());
                    return;
                }
                println!("search {:?}: {} items", arg, page.items.len());
                for c in &page.items {
                    print_card(c);
                }
                println!("next_page: {:?}", page.next_page);
            }
            Err(e) => eprintln!("error: {e}"),
        },
        "channel" => match yt::channel(&t, &arg, None, None).await {
            Ok(info) => {
                if raw {
                    println!("{}", serde_json::to_string_pretty(&info).unwrap());
                    return;
                }
                println!("{} ({})", info.name, info.id);
                println!("  {} | {}", info.subscribers_text, info.description.chars().take(80).collect::<String>());
                println!("  avatar: {}", if info.avatar.is_some() { "yes" } else { "no" });
                println!("  tabs: {:?}", info.tabs.iter().map(|t| &t.title).collect::<Vec<_>>());
                println!("  items: {} (next: {})", info.items.len(), info.next_page.is_some());
                for c in info.items.iter().take(5) {
                    print_card(c);
                }
            }
            Err(e) => eprintln!("error: {e}"),
        },
        "playlist" => match yt::playlist(&t, &arg, None).await {
            Ok(info) => {
                if raw {
                    println!("{}", serde_json::to_string_pretty(&info).unwrap());
                    return;
                }
                println!("{} ({})", info.name, info.id);
                println!("  by {} | {} items | next: {}", info.uploader, info.stream_count, info.next_page.is_some());
                for c in info.items.iter().take(5) {
                    print_card(c);
                }
            }
            Err(e) => eprintln!("error: {e}"),
        },
        other => eprintln!("unknown command: {other}"),
    }
}
