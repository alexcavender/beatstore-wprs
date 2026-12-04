//! Top-level `beatstore` REST field on `/wp/v2/posts`.

use crate::BeatStoreContext;
use crate::meta_box::{sanitize_cover_image_url, sanitize_preview_audio_url};
use crate::model::{is_truthy, load_settings, read_beat_meta, write_beat_meta};
use serde_json::{Map, Value as JsonValue, json};
use std::sync::Arc;
use wprs_php::{Key, PhpArray, Value as PhpValue};
use wprs_sdk::{RestPostFieldRegistration, register_rest_post_field};

pub fn register_rest_fields<C: BeatStoreContext + 'static>(cx: &mut C) {
    register_rest_post_field(
        cx,
        RestPostFieldRegistration {
            field_name: "beatstore".into(),
            post_types: vec!["post".into()],
            get_callback: Arc::new(|cx: &mut C, post_id, _post_type| {
                let meta = read_beat_meta(cx, post_id);
                let settings = load_settings(cx);
                let producer = if meta.producer.trim().is_empty() {
                    settings.producer_name.clone()
                } else {
                    meta.producer.clone()
                };
                let payload = json!({
                    "is_beat": meta.is_beat,
                    "audio_url": meta.audio_url,
                    "bpm": meta.bpm,
                    "key": meta.musical_key,
                    "genre": meta.genre,
                    "mood": meta.mood,
                    "producer": producer,
                    "duration": meta.duration,
                    "cover_url": meta.cover_url,
                    "price_mp3": meta.price_mp3,
                    "price_wav": meta.price_wav,
                    "price_stems": meta.price_stems,
                    "price_exclusive": meta.price_exclusive,
                    "file_mp3": meta.file_mp3,
                    "file_wav": meta.file_wav,
                    "file_stems": meta.file_stems,
                    "file_exclusive": meta.file_exclusive,
                    "free_download": meta.free_download,
                    "featured": meta.featured,
                    "plays": meta.plays,
                    "offers": meta.offers(&settings),
                });
                Some(json_to_php(&payload))
            }),
            update_callback: Some(Arc::new(|cx: &mut C, post_id, _post_type, incoming| {
                update_rest_beat(cx, post_id, incoming)
            })),
        },
    );
}

fn update_rest_beat<C: BeatStoreContext>(
    cx: &mut C,
    post_id: i64,
    incoming: &PhpValue,
) -> Result<(), String> {
    if !cx.host_current_user_can("edit_posts") {
        return Err("You do not have permission to edit beat metadata.".into());
    }
    let JsonValue::Object(map) = php_to_json(incoming) else {
        return Err("BeatStore REST payload must be a JSON object.".into());
    };
    let mut meta = read_beat_meta(cx, post_id);
    if let Some(v) = map.get("is_beat") {
        meta.is_beat = json_bool(v);
    }
    if let Some(v) = map.get("audio_url").and_then(JsonValue::as_str) {
        meta.audio_url = sanitize_preview_audio_url(v);
        if !meta.audio_url.trim().is_empty() {
            meta.is_beat = true;
        }
    }
    if let Some(v) = map.get("bpm") {
        meta.bpm = json_scalar(v);
    }
    if let Some(v) = map.get("key").and_then(JsonValue::as_str) {
        meta.musical_key = v.to_owned();
    }
    if let Some(v) = map.get("genre").and_then(JsonValue::as_str) {
        meta.genre = v.to_owned();
    }
    if let Some(v) = map.get("mood").and_then(JsonValue::as_str) {
        meta.mood = v.to_owned();
    }
    if let Some(v) = map.get("producer").and_then(JsonValue::as_str) {
        meta.producer = v.to_owned();
    }
    if let Some(v) = map.get("duration").and_then(JsonValue::as_str) {
        meta.duration = v.to_owned();
    }
    if let Some(v) = map.get("cover_url").and_then(JsonValue::as_str) {
        meta.cover_url = sanitize_cover_image_url(v);
    }
    if let Some(v) = map.get("price_mp3") {
        meta.price_mp3 = json_scalar(v);
    }
    if let Some(v) = map.get("price_wav") {
        meta.price_wav = json_scalar(v);
    }
    if let Some(v) = map.get("price_stems") {
        meta.price_stems = json_scalar(v);
    }
    if let Some(v) = map.get("price_exclusive") {
        meta.price_exclusive = json_scalar(v);
    }
    if let Some(v) = map.get("file_mp3").and_then(JsonValue::as_str) {
        meta.file_mp3 = crate::meta_box::sanitize_delivery_file_url(v);
    }
    if let Some(v) = map.get("file_wav").and_then(JsonValue::as_str) {
        meta.file_wav = crate::meta_box::sanitize_delivery_file_url(v);
    }
    if let Some(v) = map.get("file_stems").and_then(JsonValue::as_str) {
        meta.file_stems = crate::meta_box::sanitize_delivery_file_url(v);
    }
    if let Some(v) = map.get("file_exclusive").and_then(JsonValue::as_str) {
        meta.file_exclusive = crate::meta_box::sanitize_delivery_file_url(v);
    }
    if let Some(v) = map.get("free_download") {
        meta.free_download = json_bool(v);
    }
    if let Some(v) = map.get("featured") {
        meta.featured = json_bool(v);
    }
    write_beat_meta(cx, post_id, &meta)
}

fn json_bool(v: &JsonValue) -> bool {
    match v {
        JsonValue::Bool(b) => *b,
        JsonValue::Number(n) => n.as_i64().unwrap_or(0) != 0,
        JsonValue::String(s) => is_truthy(s),
        _ => false,
    }
}

fn json_scalar(v: &JsonValue) -> String {
    match v {
        JsonValue::String(s) => s.clone(),
        JsonValue::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn json_to_php(val: &JsonValue) -> PhpValue {
    match val {
        JsonValue::Null => PhpValue::Null,
        JsonValue::Bool(b) => PhpValue::Bool(*b),
        JsonValue::Number(n) => {
            if let Some(i) = n.as_i64() {
                PhpValue::Int(i)
            } else if let Some(f) = n.as_f64() {
                PhpValue::Float(f)
            } else {
                PhpValue::String(n.to_string().into_bytes())
            }
        }
        JsonValue::String(s) => PhpValue::String(s.as_bytes().to_vec()),
        JsonValue::Array(items) => {
            let mut arr = PhpArray::new();
            for (i, item) in items.iter().enumerate() {
                arr.insert(Key::Int(i as i64), json_to_php(item));
            }
            PhpValue::Array(arr)
        }
        JsonValue::Object(map) => {
            let mut arr = PhpArray::new();
            for (k, v) in map {
                arr.insert(Key::from_bytes(k.as_bytes().to_vec()), json_to_php(v));
            }
            PhpValue::Array(arr)
        }
    }
}

fn php_to_json(val: &PhpValue) -> JsonValue {
    match val {
        PhpValue::Null => JsonValue::Null,
        PhpValue::Bool(b) => JsonValue::Bool(*b),
        PhpValue::Int(i) => JsonValue::from(*i),
        PhpValue::Float(f) => serde_json::Number::from_f64(*f)
            .map(JsonValue::Number)
            .unwrap_or(JsonValue::Null),
        PhpValue::String(bytes) => JsonValue::String(String::from_utf8_lossy(bytes).into_owned()),
        PhpValue::Array(arr) => {
            if arr.is_empty() {
                return JsonValue::Object(Map::new());
            }
            let is_seq = arr
                .iter()
                .enumerate()
                .all(|(idx, (k, _))| *k == Key::Int(idx as i64));
            if is_seq {
                JsonValue::Array(arr.iter().map(|(_, v)| php_to_json(v)).collect())
            } else {
                let mut map = Map::new();
                for (k, v) in arr.iter() {
                    let ks = match k {
                        Key::Int(i) => i.to_string(),
                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                    };
                    map.insert(ks, php_to_json(v));
                }
                JsonValue::Object(map)
            }
        }
        PhpValue::Object { properties, .. } => {
            let mut map = Map::new();
            for (k, v) in properties.iter() {
                let ks = match k {
                    Key::Int(i) => i.to_string(),
                    Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                };
                map.insert(ks, php_to_json(v));
            }
            JsonValue::Object(map)
        }
    }
}
