//! Post-editor meta box ("BeatStore Track Options") with CSRF-verified save.

use crate::BeatStoreContext;
use crate::model::{BeatMeta, is_truthy, read_beat_meta, safe_attr, safe_html, write_beat_meta};
use std::sync::Arc;
use wprs_php::{Key, PhpArray, Value as PhpValue};
use wprs_sdk::{MetaBoxPost, MetaBoxRegistration, register_meta_box};

pub fn register_beat_meta_box<C: BeatStoreContext + 'static>(cx: &mut C) {
    register_meta_box(
        cx,
        MetaBoxRegistration {
            id: "beatstore-wprs-track-options".into(),
            title: "BeatStore Track Options".into(),
            post_types: vec!["post".into()],
            context: "normal".into(),
            render: Arc::new(|cx: &mut C, post: &MetaBoxPost| render_meta_box(cx, post)),
            save_post: Some(Arc::new(
                |cx: &mut C, post_id: i64, post_data: &PhpArray| {
                    let _ = handle_save_post(cx, post_id, post_data);
                },
            )),
        },
    );
}

fn nonce_action(post_id: i64) -> String {
    format!("beatstore_wprs_save_beat_{post_id}")
}

fn render_meta_box<C: BeatStoreContext>(cx: &mut C, post: &MetaBoxPost) -> String {
    let meta = read_beat_meta(cx, post.id);
    let nonce = cx.host_create_nonce(&nonce_action(post.id));
    let esc_nonce = safe_attr(cx, &nonce);

    let checked = |flag: bool| if flag { " checked" } else { "" };

    let audio_url = safe_attr(cx, &meta.audio_url);
    let bpm = safe_attr(cx, &meta.bpm);
    let musical_key = safe_attr(cx, &meta.musical_key);
    let genre = safe_attr(cx, &meta.genre);
    let mood = safe_attr(cx, &meta.mood);
    let producer = safe_attr(cx, &meta.producer);
    let duration = safe_attr(cx, &meta.duration);
    let cover_url = safe_attr(cx, &meta.cover_url);
    let p_mp3 = safe_attr(cx, &meta.price_mp3);
    let p_wav = safe_attr(cx, &meta.price_wav);
    let p_stems = safe_attr(cx, &meta.price_stems);
    let p_excl = safe_attr(cx, &meta.price_exclusive);
    let help = safe_html(
        cx,
        "Enable catalog listing to show this post in the storefront player and beat lists.",
    );

    format!(
        r#"<div class="beatstore-wprs-metabox">
<style>
.beatstore-wprs-metabox {{ padding: 8px 4px; }}
.beatstore-wprs-metabox .bs-grid {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 14px; margin-top: 12px; }}
.beatstore-wprs-metabox .bs-field label {{ display: block; font-weight: 600; margin-bottom: 4px; }}
.beatstore-wprs-metabox .bs-field input[type="text"],
.beatstore-wprs-metabox .bs-field input[type="url"],
.beatstore-wprs-metabox .bs-field input[type="number"] {{ width: 100%; }}
.beatstore-wprs-metabox .bs-toggles {{ display: flex; flex-wrap: wrap; gap: 18px; padding: 10px 12px; background: #f6f7f7; border: 1px solid #dcdcde; border-radius: 4px; }}
.beatstore-wprs-metabox .bs-toggles label {{ font-weight: 600; }}
.beatstore-wprs-metabox .bs-section {{ margin-top: 16px; padding-top: 12px; border-top: 1px solid #dcdcde; }}
.beatstore-wprs-metabox .bs-section h4 {{ margin: 0 0 8px; }}
</style>
<input type="hidden" name="beatstore_wprs_nonce" value="{esc_nonce}" />
<p class="description">{help}</p>
<div class="bs-toggles">
  <label><input type="checkbox" name="bs_is_beat" value="1"{is_beat} /> Include in BeatStore catalog</label>
  <label><input type="checkbox" name="bs_featured" value="1"{featured} /> Feature on Home page</label>
  <label><input type="checkbox" name="bs_free_download" value="1"{free} /> Allow free download</label>
</div>
<div class="bs-grid">
  <div class="bs-field" style="grid-column: 1 / -1;">
    <label for="bs_audio_url">Preview Audio URL</label>
    <input id="bs_audio_url" type="text" name="bs_audio_url" value="{audio_url}" placeholder="/wp-content/uploads/demo-beats/ancient-wun.mp3" />
  </div>
  <div class="bs-field" style="grid-column: 1 / -1;">
    <label for="bs_cover_url">Cover Art URL (optional, overrides featured image)</label>
    <input id="bs_cover_url" type="text" name="bs_cover_url" value="{cover_url}" placeholder="/wp-content/themes/uithemebeatstore-rs/assets/images/default-cover-art.png" />
  </div>
  <div class="bs-field">
    <label for="bs_bpm">BPM</label>
    <input id="bs_bpm" type="number" name="bs_bpm" value="{bpm}" placeholder="140" min="40" max="260" />
  </div>
  <div class="bs-field">
    <label for="bs_key">Musical Key</label>
    <input id="bs_key" type="text" name="bs_key" value="{musical_key}" placeholder="Am" />
  </div>
  <div class="bs-field">
    <label for="bs_genre">Genre</label>
    <input id="bs_genre" type="text" name="bs_genre" value="{genre}" placeholder="Trap" />
  </div>
  <div class="bs-field">
    <label for="bs_mood">Mood</label>
    <input id="bs_mood" type="text" name="bs_mood" value="{mood}" placeholder="Dark" />
  </div>
  <div class="bs-field">
    <label for="bs_duration">Duration</label>
    <input id="bs_duration" type="text" name="bs_duration" value="{duration}" placeholder="2:48" />
  </div>
  <div class="bs-field">
    <label for="bs_producer">Producer</label>
    <input id="bs_producer" type="text" name="bs_producer" value="{producer}" placeholder="Northline" />
  </div>
</div>
<div class="bs-section">
  <h4>License Prices (leave empty to use store defaults)</h4>
  <div class="bs-grid">
    <div class="bs-field">
      <label for="bs_price_mp3">MP3 Lease ($)</label>
      <input id="bs_price_mp3" type="text" name="bs_price_mp3" value="{p_mp3}" placeholder="29.99" />
    </div>
    <div class="bs-field">
      <label for="bs_price_wav">WAV Lease ($)</label>
      <input id="bs_price_wav" type="text" name="bs_price_wav" value="{p_wav}" placeholder="49.99" />
    </div>
    <div class="bs-field">
      <label for="bs_price_stems">Trackout Stems ($)</label>
      <input id="bs_price_stems" type="text" name="bs_price_stems" value="{p_stems}" placeholder="149.99" />
    </div>
    <div class="bs-field">
      <label for="bs_price_exclusive">Exclusive Rights ($)</label>
      <input id="bs_price_exclusive" type="text" name="bs_price_exclusive" value="{p_excl}" placeholder="499.00" />
    </div>
  </div>
</div>
</div>"#,
        is_beat = checked(meta.is_beat),
        featured = checked(meta.featured),
        free = checked(meta.free_download),
    )
}

fn handle_save_post<C: BeatStoreContext>(
    cx: &mut C,
    post_id: i64,
    post_data: &PhpArray,
) -> Result<(), String> {
    if post_id <= 0 || !cx.host_current_user_can("edit_posts") {
        return Ok(());
    }
    let Some(nonce) = arr_str(post_data, "beatstore_wprs_nonce") else {
        return Ok(());
    };
    if !cx.host_verify_nonce(&nonce, &nonce_action(post_id)) {
        return Ok(());
    }

    let existing = read_beat_meta(cx, post_id);
    let audio_url = arr_str(post_data, "bs_audio_url").unwrap_or_default();
    let is_beat = arr_str(post_data, "bs_is_beat")
        .as_deref()
        .is_some_and(is_truthy)
        || !audio_url.trim().is_empty();

    let meta = BeatMeta {
        is_beat,
        audio_url,
        bpm: arr_str(post_data, "bs_bpm").unwrap_or_default(),
        musical_key: arr_str(post_data, "bs_key").unwrap_or_default(),
        genre: arr_str(post_data, "bs_genre").unwrap_or_default(),
        mood: arr_str(post_data, "bs_mood").unwrap_or_default(),
        producer: arr_str(post_data, "bs_producer").unwrap_or_default(),
        duration: arr_str(post_data, "bs_duration").unwrap_or_default(),
        cover_url: arr_str(post_data, "bs_cover_url").unwrap_or_default(),
        price_mp3: arr_str(post_data, "bs_price_mp3").unwrap_or_default(),
        price_wav: arr_str(post_data, "bs_price_wav").unwrap_or_default(),
        price_stems: arr_str(post_data, "bs_price_stems").unwrap_or_default(),
        price_exclusive: arr_str(post_data, "bs_price_exclusive").unwrap_or_default(),
        free_download: arr_str(post_data, "bs_free_download")
            .as_deref()
            .is_some_and(is_truthy),
        featured: arr_str(post_data, "bs_featured")
            .as_deref()
            .is_some_and(is_truthy),
        plays: existing.plays,
        sold_exclusive: existing.sold_exclusive,
    };

    write_beat_meta(cx, post_id, &meta)
}

fn arr_str(arr: &PhpArray, name: &str) -> Option<String> {
    match arr.get(&Key::from_bytes(name.as_bytes().to_vec())) {
        Some(PhpValue::String(b)) => Some(String::from_utf8_lossy(b).into_owned()),
        Some(PhpValue::Int(i)) => Some(i.to_string()),
        Some(PhpValue::Float(f)) => Some(f.to_string()),
        _ => None,
    }
}
