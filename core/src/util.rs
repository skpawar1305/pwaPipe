//! Small, dependency-free helpers for digging through InnerTube JSON.
//!
//! YouTube's renderers are wildly inconsistent: the same string can arrive as
//! `simpleText`, `runs[{text}]`, or `content`, and the same thumbnail as
//! `thumbnails[]`, `sources[]`, or nested under some `*ViewModel`. Everything
//! here is deliberately tolerant so a schema rename degrades instead of
//! panicking.

use serde_json::Value;

/// Text of a `{simpleText}` / `{runs:[{text}]}` / `{content}` node.
pub fn text(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        return s.to_string();
    }
    if let Some(s) = v.get("simpleText").and_then(Value::as_str) {
        return s.to_string();
    }
    if let Some(s) = v.get("content").and_then(Value::as_str) {
        return s.to_string();
    }
    if let Some(runs) = v.get("runs").and_then(Value::as_array) {
        return runs
            .iter()
            .map(|r| r.get("text").and_then(Value::as_str).unwrap_or(""))
            .collect();
    }
    String::new()
}

/// `deep_text` where a missing node yields `None` rather than an empty string.
pub fn opt_text(v: Option<&Value>) -> Option<String> {
    let s = v.map(text).unwrap_or_default();
    if s.trim().is_empty() {
        None
    } else {
        Some(s)
    }
}

/// First node anywhere in the tree whose key matches, depth-first.
pub fn deep<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(map) => {
            if let Some(found) = map.get(key) {
                return Some(found);
            }
            for val in map.values() {
                if let Some(found) = deep(val, key) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => items.iter().find_map(|val| deep(val, key)),
        _ => None,
    }
}

pub fn deep_all<'a>(v: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(map) => {
            if let Some(found) = map.get(key) {
                out.push(found);
            }
            for val in map.values() {
                deep_all(val, key, out);
            }
        }
        Value::Array(items) => {
            for val in items {
                deep_all(val, key, out);
            }
        }
        _ => {}
    }
}

/// Largest thumbnail from any of the shapes YouTube uses.
pub fn best_thumbnail(v: &Value) -> String {
    let mut best: Option<(String, i64)> = None;
    let mut stack = vec![v];
    while let Some(node) = stack.pop() {
        match node {
            Value::Object(map) => {
                // A thumbnail candidate: has a url and maybe width/height.
                if let Some(url) = map.get("url").and_then(Value::as_str) {
                    if url.starts_with("http") {
                        let area = map.get("width").and_then(Value::as_i64).unwrap_or(0)
                            * map.get("height").and_then(Value::as_i64).unwrap_or(0);
                        if best.as_ref().map(|(_, a)| area > *a).unwrap_or(true) {
                            best = Some((url.to_string(), area));
                        }
                    }
                }
                for val in map.values() {
                    stack.push(val);
                }
            }
            Value::Array(items) => {
                for val in items {
                    stack.push(val);
                }
            }
            _ => {}
        }
    }
    best.map(|(u, _)| u).unwrap_or_default()
}

/// `1:01:14` / `14:02` / `live` → seconds (0 when unparseable).
pub fn duration_seconds(s: &str) -> i64 {
    let mut total: i64 = 0;
    let mut parts = 0;
    for seg in s.split(':') {
        let seg = seg.trim();
        let Ok(n) = seg.parse::<i64>() else {
            return 0;
        };
        total = total * 60 + n;
        parts += 1;
    }
    if parts == 0 || parts > 3 {
        0
    } else {
        total
    }
}

/// `1,234,567` / `138,693,276 views` / `15.8M` → number.
pub fn loose_number(s: &str) -> Option<u64> {
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    // Suffix multipliers are part of the *text*, not the digits, so look at the
    // raw string for K/M/B after the number.
    let upper = s.to_ascii_uppercase();
    let mult: f64 = if upper.contains('B') {
        1e9
    } else if upper.contains('M') {
        1e6
    } else if upper.contains('K') {
        1e3
    } else {
        1.0
    };
    // `1,234,567` uses commas as thousands separators; `15.8M` uses a dot.
    let normalised = if cleaned.contains(',') && cleaned.contains('.') {
        cleaned.replace(',', "")
    } else if cleaned.contains(',') {
        // Ambiguous: `1,234` (thousands) vs `1,5` (decimal, non-English).
        let parts: Vec<&str> = cleaned.split(',').collect();
        if parts.len() == 2 && parts[1].len() != 3 {
            cleaned.replace(',', ".")
        } else {
            cleaned.replace(',', "").to_string()
        }
    } else {
        cleaned
    };
    let n: f64 = normalised.parse().ok()?;
    let scaled = n * mult;
    if scaled.is_finite() {
        Some(scaled as u64)
    } else {
        None
    }
}

/// `138693276` → `138M`, `15800000` → `15.8M`, `1300` → `1.3K`.
///
/// NewPipe's list rows use YouTube's short form ("1.3M views"), so counts are
/// normalised once here rather than leaking whichever form the API returned.
pub fn short_number(n: u64) -> String {
    let f = n as f64;
    let (value, suffix) = if f >= 1e9 {
        (f / 1e9, "B")
    } else if f >= 1e6 {
        (f / 1e6, "M")
    } else if f >= 1e3 {
        (f / 1e3, "K")
    } else {
        return n.to_string();
    };
    // One decimal place, but drop a trailing ".0" ("15M", not "15.0M").
    let s = format!("{value:.1}");
    let s = s.trim_end_matches(".0");
    format!("{s}{suffix}")
}

/// `Some("6.1B") | Some("6.1B views")` → `"6.1B views"`, keeping the original
/// text when it cannot be parsed.
pub fn views_text(raw: &str) -> String {
    match loose_number(raw) {
        Some(n) if n > 0 => format!("{} views", short_number(n)),
        _ => raw.to_string(),
    }
}

/// Trailing channel/playlist id from a `navigationEndpoint.browseEndpoint`.
pub fn browse_id(nav: &Value) -> Option<String> {
    deep(nav, "browseId")
        .and_then(Value::as_str)
        .map(str::to_string)
}

pub fn canonical_channel_url(browse: &str, fallback_name: &str) -> String {
    if browse.starts_with("UC") {
        format!("https://www.youtube.com/channel/{browse}")
    } else if browse.starts_with('@') {
        format!("https://www.youtube.com/{browse}")
    } else if !browse.is_empty() {
        format!("https://www.youtube.com/channel/{browse}")
    } else {
        format!("https://www.youtube.com/@{fallback_name}")
    }
}

/// First non-empty string under any of `keys`, searched breadth-first-ish.
pub fn first_text(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| opt_text(deep(v, k)))
}
