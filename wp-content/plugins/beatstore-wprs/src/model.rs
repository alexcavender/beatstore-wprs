//! Shared data model, postmeta keys, payment settings, and `wp_options` storage for BeatStore WPRS.

use crate::BeatStoreContext;
use serde::{Deserialize, Serialize};
use wprs_php::Value as PhpValue;
use wprs_sdk::formatting::{esc_attr, esc_html, esc_url};

pub const OPTION_SETTINGS: &str = "beatstore_wprs_settings";

pub const META_IS_BEAT: &str = "_beatstore_is_beat";
pub const META_AUDIO_URL: &str = "_beatstore_audio_url";
pub const META_BPM: &str = "_beatstore_bpm";
pub const META_KEY: &str = "_beatstore_key";
pub const META_GENRE: &str = "_beatstore_genre";
pub const META_MOOD: &str = "_beatstore_mood";
pub const META_PRODUCER: &str = "_beatstore_producer";
pub const META_DURATION: &str = "_beatstore_duration";
pub const META_COVER_URL: &str = "_beatstore_cover_url";
pub const META_PRICE_MP3: &str = "_beatstore_price_mp3";
pub const META_PRICE_WAV: &str = "_beatstore_price_wav";
pub const META_PRICE_STEMS: &str = "_beatstore_price_stems";
pub const META_PRICE_EXCLUSIVE: &str = "_beatstore_price_exclusive";
pub const META_FILE_MP3: &str = "_beatstore_file_mp3";
pub const META_FILE_WAV: &str = "_beatstore_file_wav";
pub const META_FILE_STEMS: &str = "_beatstore_file_stems";
pub const META_FILE_EXCLUSIVE: &str = "_beatstore_file_exclusive";
pub const META_FREE_DOWNLOAD: &str = "_beatstore_free_download";
pub const META_FEATURED: &str = "_beatstore_featured";
pub const META_PLAYS: &str = "_beatstore_plays";
pub const META_SOLD_EXCLUSIVE: &str = "_beatstore_sold_exclusive";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicenseTier {
    pub id: String,
    pub name: String,
    pub files: String,
    pub price: String,
    pub price_cents: i64,
    pub deliverables: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StoreSettings {
    pub producer_name: String,
    pub accent_color: String,
    pub player_display: String,
    pub catalog_label: String,
    pub hero_headline: String,
    pub hero_text: String,
    pub popular_tier: usize,
    pub default_mp3_price: String,
    pub default_wav_price: String,
    pub default_stems_price: String,
    pub default_exclusive_price: String,
    // Commerce & payment gateways
    pub currency: String,
    pub stripe_enabled: bool,
    pub stripe_publishable_key: String,
    pub stripe_secret_key: String,
    pub stripe_webhook_secret: String,
    pub paypal_enabled: bool,
    pub paypal_mode: String,
    pub paypal_client_id: String,
    pub paypal_client_secret: String,
    pub test_checkout_enabled: bool,
}

impl Default for StoreSettings {
    fn default() -> Self {
        Self {
            producer_name: "Northline".into(),
            accent_color: "#10DDBB".into(),
            player_display: "waveform".into(),
            catalog_label: "Beats".into(),
            hero_headline: "Studio-Ready Beats on Native Rust WordPress".into(),
            hero_text: "Stream instant previews, pick a license, and browse the catalog without stopping playback."
                .into(),
            popular_tier: 2,
            default_mp3_price: "29.99".into(),
            default_wav_price: "49.99".into(),
            default_stems_price: "149.99".into(),
            default_exclusive_price: "499.00".into(),
            currency: "USD".into(),
            stripe_enabled: false,
            stripe_publishable_key: String::new(),
            stripe_secret_key: String::new(),
            stripe_webhook_secret: String::new(),
            paypal_enabled: false,
            paypal_mode: "sandbox".into(),
            paypal_client_id: String::new(),
            paypal_client_secret: String::new(),
            test_checkout_enabled: true,
        }
    }
}

impl StoreSettings {
    pub fn effective_currency(&self) -> String {
        let c = self.currency.trim().to_ascii_uppercase();
        if c.len() == 3 && c.bytes().all(|b| b.is_ascii_alphabetic()) {
            c
        } else {
            "USD".into()
        }
    }

    pub fn effective_stripe_secret(&self) -> String {
        let saved = self.stripe_secret_key.trim();
        if !saved.is_empty() {
            return saved.to_owned();
        }
        std::env::var("BEATSTORE_STRIPE_SECRET_KEY")
            .unwrap_or_default()
            .trim()
            .to_owned()
    }

    pub fn effective_stripe_webhook_secret(&self) -> String {
        let saved = self.stripe_webhook_secret.trim();
        if !saved.is_empty() {
            return saved.to_owned();
        }
        std::env::var("BEATSTORE_STRIPE_WEBHOOK_SECRET")
            .unwrap_or_default()
            .trim()
            .to_owned()
    }

    pub fn stripe_ready(&self) -> bool {
        let secret = self.effective_stripe_secret();
        !secret.is_empty() && (self.stripe_enabled || self.stripe_secret_key.trim().is_empty())
    }

    pub fn effective_paypal_mode(&self) -> String {
        let env_mode = std::env::var("BEATSTORE_PAYPAL_MODE").unwrap_or_default();
        let raw = if !self.paypal_mode.trim().is_empty() {
            self.paypal_mode.trim()
        } else {
            env_mode.trim()
        };
        if raw.eq_ignore_ascii_case("live") {
            "live".into()
        } else {
            "sandbox".into()
        }
    }

    pub fn effective_paypal_client_id(&self) -> String {
        let saved = sanitize_api_credential(&self.paypal_client_id);
        if !saved.is_empty() {
            return saved;
        }
        sanitize_api_credential(
            &std::env::var("BEATSTORE_PAYPAL_CLIENT_ID").unwrap_or_default(),
        )
    }

    pub fn effective_paypal_client_secret(&self) -> String {
        let saved = sanitize_api_credential(&self.paypal_client_secret);
        if !saved.is_empty() {
            return saved;
        }
        sanitize_api_credential(
            &std::env::var("BEATSTORE_PAYPAL_CLIENT_SECRET").unwrap_or_default(),
        )
    }

    pub fn paypal_ready(&self) -> bool {
        let cid = self.effective_paypal_client_id();
        let sec = self.effective_paypal_client_secret();
        !cid.is_empty()
            && !sec.is_empty()
            && (self.paypal_enabled || self.paypal_client_id.trim().is_empty())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BeatMeta {
    pub is_beat: bool,
    pub audio_url: String,
    pub bpm: String,
    pub musical_key: String,
    pub genre: String,
    pub mood: String,
    pub producer: String,
    pub duration: String,
    pub cover_url: String,
    pub price_mp3: String,
    pub price_wav: String,
    pub price_stems: String,
    pub price_exclusive: String,
    /// Buyer download for MP3 lease (falls back to preview audio when empty).
    pub file_mp3: String,
    /// Buyer download for WAV lease.
    pub file_wav: String,
    /// Buyer download for trackout stems (usually a ZIP).
    pub file_stems: String,
    /// Buyer download for exclusive rights.
    pub file_exclusive: String,
    pub free_download: bool,
    pub featured: bool,
    pub plays: u64,
    pub sold_exclusive: bool,
}

impl BeatMeta {
    /// Resolve the buyer download URL for a license offer id.
    pub fn delivery_url_for_offer(&self, offer_id: &str) -> String {
        let specific = match offer_id {
            "mp3" => self.file_mp3.trim(),
            "wav" => self.file_wav.trim(),
            "stems" => self.file_stems.trim(),
            "exclusive" => self.file_exclusive.trim(),
            _ => "",
        };
        if !specific.is_empty() {
            return specific.to_owned();
        }
        // Preview MP3 is the safe fallback so paid orders still get a file.
        self.audio_url.trim().to_owned()
    }

    pub fn offers(&self, settings: &StoreSettings) -> Vec<LicenseTier> {
        let mp3 = non_empty_or(&self.price_mp3, &settings.default_mp3_price);
        let wav = non_empty_or(&self.price_wav, &settings.default_wav_price);
        let stems = non_empty_or(&self.price_stems, &settings.default_stems_price);
        let excl = non_empty_or(&self.price_exclusive, &settings.default_exclusive_price);

        vec![
            LicenseTier {
                id: "mp3".into(),
                name: "MP3 Lease".into(),
                files: "Untagged MP3".into(),
                price_cents: parse_price_cents(&mp3),
                price: mp3,
                deliverables: vec![
                    "Instant untagged MP3 download".into(),
                    "Up to 5,000 commercial streams".into(),
                    "Non-exclusive license agreement".into(),
                ],
            },
            LicenseTier {
                id: "wav".into(),
                name: "WAV Lease".into(),
                files: "Untagged WAV + MP3".into(),
                price_cents: parse_price_cents(&wav),
                price: wav,
                deliverables: vec![
                    "24-bit WAV and untagged MP3".into(),
                    "Up to 100,000 commercial streams".into(),
                    "Music video and live performance rights".into(),
                ],
            },
            LicenseTier {
                id: "stems".into(),
                name: "Trackout Stems".into(),
                files: "Tracked WAV Stems + WAV + MP3".into(),
                price_cents: parse_price_cents(&stems),
                price: stems,
                deliverables: vec![
                    "Full tracked-out WAV stems".into(),
                    "Up to 500,000 commercial streams".into(),
                    "Radio broadcast and monetization rights".into(),
                ],
            },
            LicenseTier {
                id: "exclusive".into(),
                name: "Exclusive Rights".into(),
                files: "Full Stems + Exclusive Ownership".into(),
                price_cents: parse_price_cents(&excl),
                price: excl,
                deliverables: vec![
                    "Unlimited streams, sales, and broadcasts".into(),
                    "Beat removed from store after purchase".into(),
                    "Custom exclusive PDF contract".into(),
                ],
            },
        ]
    }
}

pub fn parse_price_cents(raw: &str) -> i64 {
    let clean = raw.trim().trim_start_matches('$').replace(',', "");
    if clean.is_empty() {
        return 2999;
    }
    if let Some((whole, frac)) = clean.split_once('.') {
        let w = whole.parse::<i64>().unwrap_or(0);
        let mut f_chars = frac.chars().filter(char::is_ascii_digit);
        let d1 = f_chars.next().and_then(|c| c.to_digit(10)).unwrap_or(0) as i64;
        let d2 = f_chars.next().and_then(|c| c.to_digit(10)).unwrap_or(0) as i64;
        (w * 100 + d1 * 10 + d2).max(50)
    } else {
        (clean.parse::<i64>().unwrap_or(29) * 100).max(50)
    }
}

pub fn format_cents(cents: i64, currency: &str) -> String {
    let abs = cents.unsigned_abs();
    let sign = if cents < 0 { "-" } else { "" };
    let symbol = match currency.to_ascii_uppercase().as_str() {
        "EUR" => "€",
        "GBP" => "£",
        _ => "$",
    };
    format!("{sign}{symbol}{}.{:02}", abs / 100, abs % 100)
}

pub fn format_cents_decimal(cents: i64) -> String {
    let abs = cents.unsigned_abs();
    format!("{}.{:02}", abs / 100, abs % 100)
}

fn non_empty_or(value: &str, fallback: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        fallback.trim().to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn load_settings<C: BeatStoreContext>(cx: &mut C) -> StoreSettings {
    match wprs_options::get(cx, OPTION_SETTINGS, None) {
        Ok(PhpValue::String(bytes)) => serde_json::from_slice(&bytes).unwrap_or_default(),
        _ => StoreSettings::default(),
    }
}

pub fn save_settings<C: BeatStoreContext>(
    cx: &mut C,
    settings: &StoreSettings,
) -> Result<(), String> {
    let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
    wprs_options::update(
        cx,
        OPTION_SETTINGS,
        PhpValue::String(json.into_bytes()),
        &PhpValue::String(b"yes".to_vec()),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn ensure_default_settings<C: BeatStoreContext>(cx: &mut C) {
    if matches!(
        wprs_options::get(cx, OPTION_SETTINGS, None),
        Ok(PhpValue::Bool(false))
    ) {
        let _ = save_settings(cx, &StoreSettings::default());
    }
}

pub fn read_beat_meta<C: BeatStoreContext>(cx: &mut C, post_id: i64) -> BeatMeta {
    let get = |cx: &mut C, key: &str| cx.host_get_post_meta(post_id, key).unwrap_or_default();
    let is_beat_raw = get(cx, META_IS_BEAT);
    let audio_url = get(cx, META_AUDIO_URL);
    let is_beat = is_truthy(&is_beat_raw) || !audio_url.trim().is_empty();
    let plays = get(cx, META_PLAYS).trim().parse::<u64>().unwrap_or(0);

    BeatMeta {
        is_beat,
        audio_url,
        bpm: get(cx, META_BPM),
        musical_key: get(cx, META_KEY),
        genre: get(cx, META_GENRE),
        mood: get(cx, META_MOOD),
        producer: get(cx, META_PRODUCER),
        duration: get(cx, META_DURATION),
        cover_url: get(cx, META_COVER_URL),
        price_mp3: get(cx, META_PRICE_MP3),
        price_wav: get(cx, META_PRICE_WAV),
        price_stems: get(cx, META_PRICE_STEMS),
        price_exclusive: get(cx, META_PRICE_EXCLUSIVE),
        file_mp3: get(cx, META_FILE_MP3),
        file_wav: get(cx, META_FILE_WAV),
        file_stems: get(cx, META_FILE_STEMS),
        file_exclusive: get(cx, META_FILE_EXCLUSIVE),
        free_download: is_truthy(&get(cx, META_FREE_DOWNLOAD)),
        featured: is_truthy(&get(cx, META_FEATURED)),
        plays,
        sold_exclusive: is_truthy(&get(cx, META_SOLD_EXCLUSIVE)),
    }
}

pub fn write_beat_meta<C: BeatStoreContext>(
    cx: &mut C,
    post_id: i64,
    meta: &BeatMeta,
) -> Result<(), String> {
    let bool_val = |v: bool| if v { "1" } else { "0" };
    cx.host_update_post_meta(post_id, META_IS_BEAT, bool_val(meta.is_beat))?;
    cx.host_update_post_meta(post_id, META_AUDIO_URL, meta.audio_url.trim())?;
    cx.host_update_post_meta(post_id, META_BPM, meta.bpm.trim())?;
    cx.host_update_post_meta(post_id, META_KEY, meta.musical_key.trim())?;
    cx.host_update_post_meta(post_id, META_GENRE, meta.genre.trim())?;
    cx.host_update_post_meta(post_id, META_MOOD, meta.mood.trim())?;
    cx.host_update_post_meta(post_id, META_PRODUCER, meta.producer.trim())?;
    cx.host_update_post_meta(post_id, META_DURATION, meta.duration.trim())?;
    cx.host_update_post_meta(post_id, META_COVER_URL, meta.cover_url.trim())?;
    cx.host_update_post_meta(post_id, META_PRICE_MP3, meta.price_mp3.trim())?;
    cx.host_update_post_meta(post_id, META_PRICE_WAV, meta.price_wav.trim())?;
    cx.host_update_post_meta(post_id, META_PRICE_STEMS, meta.price_stems.trim())?;
    cx.host_update_post_meta(post_id, META_PRICE_EXCLUSIVE, meta.price_exclusive.trim())?;
    cx.host_update_post_meta(post_id, META_FILE_MP3, meta.file_mp3.trim())?;
    cx.host_update_post_meta(post_id, META_FILE_WAV, meta.file_wav.trim())?;
    cx.host_update_post_meta(post_id, META_FILE_STEMS, meta.file_stems.trim())?;
    cx.host_update_post_meta(post_id, META_FILE_EXCLUSIVE, meta.file_exclusive.trim())?;
    cx.host_update_post_meta(post_id, META_FREE_DOWNLOAD, bool_val(meta.free_download))?;
    cx.host_update_post_meta(post_id, META_FEATURED, bool_val(meta.featured))?;
    Ok(())
}

pub fn is_truthy(val: &str) -> bool {
    matches!(
        val.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

/// Trim whitespace and optional wrapping quotes from pasted API credentials.
pub fn sanitize_api_credential(raw: &str) -> String {
    let mut s = raw.trim().to_owned();
    if s.len() >= 2 {
        let bytes = s.as_bytes();
        let quoted = (bytes[0] == b'"' && bytes[s.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[s.len() - 1] == b'\'');
        if quoted {
            s = s[1..s.len() - 1].trim().to_owned();
        }
    }
    s
}

pub fn sanitize_hex_color(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if (hex.len() == 3 || hex.len() == 6) && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        format!("#{hex}")
    } else {
        fallback.to_owned()
    }
}

pub fn safe_html<C: BeatStoreContext>(cx: &mut C, s: &str) -> String {
    esc_html(cx, s).unwrap_or_else(|_| html_fallback(s))
}

pub fn safe_attr<C: BeatStoreContext>(cx: &mut C, s: &str) -> String {
    esc_attr(cx, s).unwrap_or_else(|_| html_fallback(s))
}

pub fn safe_url<C: BeatStoreContext>(cx: &mut C, s: &str) -> String {
    esc_url(cx, s).unwrap_or_else(|_| html_fallback(s))
}

pub fn html_fallback(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
}
