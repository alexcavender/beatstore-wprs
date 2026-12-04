//! Native Rust catalog queries against `wp_posts`, `wp_postmeta`, and `wp_options`.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use wprs_php::{Key, Value};
use wprs_query::QueryContext;
use wprs_theme::classic::post;
use wprs_theme::{Row, ThemeContext, ThemeError};

const OPTION_SETTINGS: &str = "beatstore_wprs_settings";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StoreConfig {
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
}

impl Default for StoreConfig {
    fn default() -> Self {
        Self {
            producer_name: "Northline".into(),
            accent_color: "#10DDBB".into(),
            player_display: "waveform".into(),
            catalog_label: "Beats".into(),
            hero_headline: "Studio-Ready Beats on Native Rust WordPress".into(),
            hero_text: "Stream instant previews, pick a license, and browse the catalog without stopping playback.".into(),
            popular_tier: 2,
            default_mp3_price: "29.99".into(),
            default_wav_price: "49.99".into(),
            default_stems_price: "149.99".into(),
            default_exclusive_price: "499.00".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicenseOffer {
    pub id: String,
    pub name: String,
    pub files: String,
    pub amount: String,
    pub price_num: f64,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeatRecord {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub url: String,
    pub src: String,
    pub art: String,
    pub bpm: String,
    pub bpm_num: u32,
    pub key: String,
    pub genre: String,
    pub mood: String,
    pub producer: String,
    pub duration: String,
    pub free_download: bool,
    pub featured: bool,
    pub plays: u64,
    pub min_price: String,
    pub offers: Vec<LicenseOffer>,
}

#[derive(Debug, Clone, Default)]
pub struct FilterParams {
    pub genre: String,
    pub mood: String,
    pub bpm_min: Option<u32>,
    pub bpm_max: Option<u32>,
    pub query: String,
}

pub fn load_store_config<C: ThemeContext>(ctx: &mut C) -> StoreConfig {
    match wprs_options::get(ctx, OPTION_SETTINGS, None) {
        Ok(Value::String(bytes)) => serde_json::from_slice(&bytes).unwrap_or_default(),
        _ => StoreConfig::default(),
    }
}

pub fn default_offers(
    config: &StoreConfig,
    mp3_override: &str,
    wav_override: &str,
    stems_override: &str,
    excl_override: &str,
) -> Vec<LicenseOffer> {
    let pick = |o: &str, def: &str| {
        let t = o.trim();
        if t.is_empty() {
            def.trim().to_owned()
        } else {
            t.to_owned()
        }
    };
    let mp3 = pick(mp3_override, &config.default_mp3_price);
    let wav = pick(wav_override, &config.default_wav_price);
    let stems = pick(stems_override, &config.default_stems_price);
    let excl = pick(excl_override, &config.default_exclusive_price);

    vec![
        LicenseOffer {
            id: "mp3".into(),
            name: "MP3 Lease".into(),
            files: "Untagged MP3".into(),
            price_num: parse_price(&mp3),
            amount: format!("${mp3}"),
            lines: vec![
                "Instant untagged MP3 download".into(),
                "Up to 5,000 commercial streams".into(),
                "Non-exclusive distribution rights".into(),
                "Standard PDF license agreement".into(),
            ],
        },
        LicenseOffer {
            id: "wav".into(),
            name: "WAV Lease".into(),
            files: "24-Bit WAV + Untagged MP3".into(),
            price_num: parse_price(&wav),
            amount: format!("${wav}"),
            lines: vec![
                "24-bit uncompressed WAV + MP3".into(),
                "Up to 100,000 commercial streams".into(),
                "Music video & live show rights".into(),
                "Commercial PDF license agreement".into(),
            ],
        },
        LicenseOffer {
            id: "stems".into(),
            name: "Trackout Stems".into(),
            files: "Tracked WAV Stems + WAV + MP3".into(),
            price_num: parse_price(&stems),
            amount: format!("${stems}"),
            lines: vec![
                "Individual tracked-out WAV stems".into(),
                "Up to 500,000 commercial streams".into(),
                "Radio broadcast & full monetization".into(),
                "Commercial PDF license agreement".into(),
            ],
        },
        LicenseOffer {
            id: "exclusive".into(),
            name: "Exclusive Rights".into(),
            files: "Full Stems + Exclusive Ownership".into(),
            price_num: parse_price(&excl),
            amount: format!("${excl}"),
            lines: vec![
                "Unlimited streams, sales & sync".into(),
                "Beat removed from catalog immediately".into(),
                "Full tracked-out stems included".into(),
                "Custom exclusive PDF contract".into(),
            ],
        },
    ]
}

fn parse_price(s: &str) -> f64 {
    s.trim().trim_start_matches('$').parse::<f64>().unwrap_or(29.99)
}

/// Fetch all published Beat posts ordered newest-first, hydrating `_beatstore_*` postmeta.
pub fn fetch_all_beats<C: ThemeContext>(ctx: &mut C) -> Result<Vec<BeatRecord>, ThemeError> {
    let config = load_store_config(ctx);
    let theme_uri = wprs_theme::patterns::template_directory_uri(ctx)?;
    let default_cover = format!("{theme_uri}/assets/images/default-cover-art.png");
    let p = QueryContext::table_prefix(ctx);

    let post_rows = QueryContext::query_rows(
        ctx,
        &format!(
            "SELECT p.* FROM {p}posts p \
             INNER JOIN {p}postmeta pm ON pm.post_id = p.ID \
             WHERE p.post_type = 'post' \
               AND p.post_status = 'publish' \
               AND pm.meta_key = '_beatstore_is_beat' \
               AND pm.meta_value IN ('1', 'true', 'yes') \
             ORDER BY p.post_date DESC, p.ID DESC \
             LIMIT 200"
        ),
    )?;

    if post_rows.is_empty() {
        return Ok(Vec::new());
    }

    let ids: Vec<i64> = post_rows
        .iter()
        .map(wprs_query::wp_query::post_id)
        .filter(|&id| id > 0)
        .collect();
    let meta_map = load_meta_for_ids(ctx, &ids)?;

    let mut out = Vec::with_capacity(post_rows.len());
    for row in &post_rows {
        if let Some(beat) = build_beat_record(ctx, row, &meta_map, &config, &default_cover)? {
            out.push(beat);
        }
    }
    Ok(out)
}

/// Fetch a single beat record if the given post row has `_beatstore_is_beat = 1`.
pub fn beat_from_post_row<C: ThemeContext>(
    ctx: &mut C,
    row: &Row,
) -> Result<Option<BeatRecord>, ThemeError> {
    let id = wprs_query::wp_query::post_id(row);
    if id <= 0 {
        return Ok(None);
    }
    let meta_map = load_meta_for_ids(ctx, &[id])?;
    let Some(fields) = meta_map.get(&id) else {
        return Ok(None);
    };
    let is_beat = fields
        .get("_beatstore_is_beat")
        .is_some_and(|v| is_truthy(v))
        || fields
            .get("_beatstore_audio_url")
            .is_some_and(|v| !v.trim().is_empty());
    if !is_beat {
        return Ok(None);
    }
    let config = load_store_config(ctx);
    let theme_uri = wprs_theme::patterns::template_directory_uri(ctx)?;
    let default_cover = format!("{theme_uri}/assets/images/default-cover-art.png");
    build_beat_record(ctx, row, &meta_map, &config, &default_cover)
}

/// Fetch published regular blog posts (excluding beats).
pub fn fetch_blog_posts<C: ThemeContext>(
    ctx: &mut C,
    limit: usize,
) -> Result<Vec<Row>, ThemeError> {
    let p = QueryContext::table_prefix(ctx);
    let rows = QueryContext::query_rows(
        ctx,
        &format!(
            "SELECT p.* FROM {p}posts p \
             WHERE p.post_type = 'post' \
               AND p.post_status = 'publish' \
               AND NOT EXISTS ( \
                 SELECT 1 FROM {p}postmeta pm \
                 WHERE pm.post_id = p.ID \
                   AND pm.meta_key = '_beatstore_is_beat' \
                   AND pm.meta_value IN ('1', 'true', 'yes') \
               ) \
             ORDER BY p.post_date DESC, p.ID DESC \
             LIMIT {limit}"
        ),
    )?;
    Ok(rows)
}

/// Search non-beat posts and pages by title or content.
pub fn search_articles<C: ThemeContext>(
    ctx: &mut C,
    term: &str,
    limit: usize,
) -> Result<Vec<Row>, ThemeError> {
    let q = term.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let p = QueryContext::table_prefix(ctx);
    let rows = QueryContext::query_rows(
        ctx,
        &format!(
            "SELECT p.* FROM {p}posts p \
             WHERE p.post_type IN ('post', 'page') \
               AND p.post_status = 'publish' \
               AND NOT EXISTS ( \
                 SELECT 1 FROM {p}postmeta pm \
                 WHERE pm.post_id = p.ID \
                   AND pm.meta_key = '_beatstore_is_beat' \
                   AND pm.meta_value IN ('1', 'true', 'yes') \
               ) \
             ORDER BY p.post_date DESC LIMIT 100"
        ),
    )?;

    let mut matched = Vec::new();
    for row in rows {
        let title = String::from_utf8_lossy(&post::field(&row, "post_title")).to_ascii_lowercase();
        let body = String::from_utf8_lossy(&post::field(&row, "post_content")).to_ascii_lowercase();
        if title.contains(&q) || body.contains(&q) {
            matched.push(row);
            if matched.len() >= limit {
                break;
            }
        }
    }
    Ok(matched)
}

pub fn parse_filter_params<C: ThemeContext>(ctx: &C) -> FilterParams {
    let uri = ctx.request_uri();
    let qs = uri
        .iter()
        .position(|&b| b == b'?')
        .map_or(&b""[..], |idx| &uri[idx + 1..]);
    let Some(parsed) = wprs_php::functions::parse_str(qs) else {
        return FilterParams::default();
    };
    let get = |name: &str| match parsed.get(&Key::from_bytes(name.as_bytes().to_vec())) {
        Some(Value::String(b)) => String::from_utf8_lossy(b).trim().to_owned(),
        _ => String::new(),
    };

    let mut bpm_min = None;
    let mut bpm_max = None;
    let bpm_raw = get("bpm");
    if let Some((lo, hi)) = bpm_raw.split_once('-') {
        bpm_min = lo.trim().parse::<u32>().ok();
        bpm_max = hi.trim().parse::<u32>().ok();
    }

    let q = {
        let primary = get("q");
        if primary.is_empty() {
            get("s")
        } else {
            primary
        }
    };

    FilterParams {
        genre: get("genre"),
        mood: get("mood"),
        bpm_min,
        bpm_max,
        query: q,
    }
}

pub fn filter_beats(beats: &[BeatRecord], params: &FilterParams) -> Vec<BeatRecord> {
    let genre_q = params.genre.trim().to_ascii_lowercase();
    let mood_q = params.mood.trim().to_ascii_lowercase();
    let text_q = params.query.trim().to_ascii_lowercase();

    beats
        .iter()
        .filter(|b| {
            if !genre_q.is_empty() && !b.genre.to_ascii_lowercase().contains(&genre_q) {
                return false;
            }
            if !mood_q.is_empty() && !b.mood.to_ascii_lowercase().contains(&mood_q) {
                return false;
            }
            if let Some(lo) = params.bpm_min
                && b.bpm_num > 0
                && b.bpm_num < lo
            {
                return false;
            }
            if let Some(hi) = params.bpm_max
                && b.bpm_num > 0
                && b.bpm_num > hi
            {
                return false;
            }
            if !text_q.is_empty() {
                let hay = format!(
                    "{} {} {} {} {} {}",
                    b.title, b.genre, b.mood, b.key, b.bpm, b.producer
                )
                .to_ascii_lowercase();
                if !hay.contains(&text_q) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect()
}

pub fn unique_genres(beats: &[BeatRecord]) -> Vec<String> {
    let mut set = BTreeSet::new();
    for b in beats {
        for part in b.genre.split(',') {
            let t = part.trim();
            if !t.is_empty() {
                set.insert(t.to_owned());
            }
        }
    }
    set.into_iter().collect()
}

pub fn unique_moods(beats: &[BeatRecord]) -> Vec<String> {
    let mut set = BTreeSet::new();
    for b in beats {
        for part in b.mood.split(',') {
            let t = part.trim();
            if !t.is_empty() {
                set.insert(t.to_owned());
            }
        }
    }
    set.into_iter().collect()
}

fn load_meta_for_ids<C: ThemeContext>(
    ctx: &mut C,
    ids: &[i64],
) -> Result<HashMap<i64, HashMap<String, String>>, ThemeError> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let p = QueryContext::table_prefix(ctx);
    let id_list = ids
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let rows = QueryContext::query_rows(
        ctx,
        &format!(
            "SELECT post_id, meta_key, meta_value FROM {p}postmeta \
             WHERE post_id IN ({id_list}) \
               AND (meta_key LIKE '_beatstore_%' OR meta_key = '_thumbnail_id')"
        ),
    )?;

    let mut map: HashMap<i64, HashMap<String, String>> = HashMap::new();
    for row in rows {
        let pid = Value::String(post::field(&row, "post_id")).to_int();
        let key = String::from_utf8_lossy(&post::field(&row, "meta_key")).into_owned();
        let val = String::from_utf8_lossy(&post::field(&row, "meta_value")).into_owned();
        map.entry(pid).or_default().insert(key, val);
    }
    Ok(map)
}

fn build_beat_record<C: ThemeContext>(
    ctx: &mut C,
    row: &Row,
    meta_map: &HashMap<i64, HashMap<String, String>>,
    config: &StoreConfig,
    default_cover: &str,
) -> Result<Option<BeatRecord>, ThemeError> {
    let id = wprs_query::wp_query::post_id(row);
    let slug = String::from_utf8_lossy(&post::field(row, "post_name")).into_owned();
    let title = String::from_utf8_lossy(&post::field(row, "post_title")).into_owned();
    let url_bytes = post::get_permalink_of(ctx, row)?;
    let url = String::from_utf8_lossy(&url_bytes).into_owned();

    let empty = HashMap::new();
    let meta = meta_map.get(&id).unwrap_or(&empty);
    let get = |k: &str| meta.get(k).cloned().unwrap_or_default();

    let src = get("_beatstore_audio_url");
    let bpm = get("_beatstore_bpm");
    let bpm_num = bpm.trim().parse::<u32>().unwrap_or(0);
    let key = get("_beatstore_key");
    let genre = get("_beatstore_genre");
    let mood = get("_beatstore_mood");
    let producer = {
        let p = get("_beatstore_producer");
        if p.trim().is_empty() {
            config.producer_name.clone()
        } else {
            p
        }
    };
    let duration = {
        let d = get("_beatstore_duration");
        if d.trim().is_empty() {
            "2:45".into()
        } else {
            d
        }
    };

    let cover_meta = get("_beatstore_cover_url");
    let art = if !cover_meta.trim().is_empty() {
        cover_meta
    } else if let Some(thumb_id) = meta
        .get("_thumbnail_id")
        .and_then(|s| s.trim().parse::<i64>().ok())
        .filter(|&tid| tid > 0)
    {
        post::wp_get_attachment_url(ctx, thumb_id)?
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default_cover.to_owned())
    } else {
        default_cover.to_owned()
    };

    let offers = default_offers(
        config,
        &get("_beatstore_price_mp3"),
        &get("_beatstore_price_wav"),
        &get("_beatstore_price_stems"),
        &get("_beatstore_price_exclusive"),
    );
    let min_price = offers
        .first()
        .map(|o| o.amount.clone())
        .unwrap_or_else(|| format!("${}", config.default_mp3_price));

    Ok(Some(BeatRecord {
        id,
        slug,
        title,
        url,
        src,
        art,
        bpm,
        bpm_num,
        key,
        genre,
        mood,
        producer,
        duration,
        free_download: is_truthy(&get("_beatstore_free_download")),
        featured: is_truthy(&get("_beatstore_featured")),
        plays: get("_beatstore_plays").trim().parse::<u64>().unwrap_or(0),
        min_price,
        offers,
    }))
}

fn is_truthy(v: &str) -> bool {
    matches!(
        v.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}
