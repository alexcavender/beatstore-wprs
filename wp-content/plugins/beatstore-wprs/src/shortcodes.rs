//! `[beatstore_catalog]` shortcode for embedding playable beats in any post or page.

use crate::BeatStoreContext;
use crate::model::{load_settings, read_beat_meta, safe_attr, safe_html, safe_url};
use std::sync::Arc;
use wprs_php::{Key, PhpArray, Value as PhpValue};
use wprs_sdk::register_shortcode;

pub fn register_shortcodes<C: BeatStoreContext + 'static>(cx: &mut C) {
    register_shortcode(
        cx,
        "beatstore_catalog",
        Arc::new(|cx: &mut C, atts, _content, _tag| render_catalog_shortcode(cx, atts)),
    );
}

fn render_catalog_shortcode<C: BeatStoreContext>(cx: &mut C, atts: &PhpArray) -> String {
    let limit = att_str(atts, "limit")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(10)
        .clamp(1, 50);
    let genre_filter = att_str(atts, "genre")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();

    let settings = load_settings(cx);
    let posts = cx.host_list_posts(100);
    let mut rows = String::new();
    let mut count = 0usize;

    for post in posts {
        if post.post_type != "post" || post.status != "publish" {
            continue;
        }
        let meta = read_beat_meta(cx, post.id);
        if !meta.is_beat {
            continue;
        }
        if !genre_filter.is_empty() && !meta.genre.to_ascii_lowercase().contains(&genre_filter) {
            continue;
        }
        let title = safe_html(cx, &post.title);
        let url = safe_url(cx, &post.url);
        let audio = safe_attr(cx, &meta.audio_url);
        let bpm = safe_html(cx, &meta.bpm);
        let genre = safe_html(cx, &meta.genre);
        let price = if meta.price_mp3.trim().is_empty() {
            &settings.default_mp3_price
        } else {
            &meta.price_mp3
        };
        let esc_price = safe_html(cx, price);

        rows.push_str(&format!(
            "<li class=\"bs-shortcode-row\" data-beat-id=\"{id}\" data-beat-src=\"{audio}\">\
             <a href=\"{url}\">{title}</a> \
             <span class=\"bs-shortcode-meta\">{genre} · {bpm} BPM · ${esc_price}</span>\
             </li>",
            id = post.id,
        ));
        count += 1;
        if count >= limit {
            break;
        }
    }

    if rows.is_empty() {
        return "<p class=\"bs-shortcode-empty\">No beats found.</p>".into();
    }

    format!("<ul class=\"bs-shortcode-catalog\">{rows}</ul>")
}

fn att_str(atts: &PhpArray, key: &str) -> Option<String> {
    match atts.get(&Key::from_bytes(key.as_bytes().to_vec())) {
        Some(PhpValue::String(b)) => Some(String::from_utf8_lossy(b).into_owned()),
        Some(PhpValue::Int(i)) => Some(i.to_string()),
        _ => None,
    }
}
