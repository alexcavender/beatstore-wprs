#!/usr/bin/env sh
set -eu

WPRS_BIN="${WPRS_BIN:-/usr/local/bin/wprs}"
WPRS_ROOT="${WPRS_ROOT:-/srv/wprs}"
CONFIG_PATH="${WPRS_CONFIG:-${WPRS_ROOT}/wprs.toml}"
PORT="${PORT:-8080}"
SITE_URL="${WPRS_SITE_URL:-http://localhost:8080}"
SITE_TITLE="${WPRS_SITE_TITLE:-Northline Beats}"
ADMIN_USER="${WPRS_ADMIN_USER:-admin}"
ADMIN_EMAIL="${WPRS_ADMIN_EMAIL:-admin@beatstore.local}"
ADMIN_PASSWORD="${WPRS_ADMIN_PASSWORD:-admin}"

if [ "$#" -gt 0 ]; then
  exec "$WPRS_BIN" "$@"
fi

mkdir -p "${WPRS_ROOT}/wp-content/database" "${WPRS_ROOT}/wp-content/uploads"

# First-boot WordPress install (safe no-op if already installed)
if printf '%s\n' "$ADMIN_PASSWORD" | "$WPRS_BIN" install \
    --config "$CONFIG_PATH" \
    --url "$SITE_URL" \
    --title "$SITE_TITLE" \
    --admin-user "$ADMIN_USER" \
    --admin-email "$ADMIN_EMAIL" \
    --admin-password-stdin >/dev/null 2>&1; then
  echo "beatstore-wprs: initialized fresh SQLite database at ${SITE_URL}" >&2
fi

wp_cli() {
  "$WPRS_BIN" wp --config "$CONFIG_PATH" "$@"
}

# Sync siteurl/home if WPRS_SITE_URL changed
CLEAN_URL="${SITE_URL%/}"
CUR_URL="$(wp_cli option get siteurl 2>/dev/null || true)"
if [ -n "$CUR_URL" ] && [ "$CUR_URL" != "$CLEAN_URL" ]; then
  wp_cli option update siteurl "$CLEAN_URL" >/dev/null 2>&1 || true
  wp_cli option update home "$CLEAN_URL" >/dev/null 2>&1 || true
fi

# Seed demo BeatStore catalog, pages, theme, and plugin once
SEEDED="$(wp_cli option get beatstore_wprs_seeded 2>/dev/null || true)"
if [ "$SEEDED" != "1" ]; then
  echo "beatstore-wprs: activating theme, companion plugin, and seeding demo catalog..." >&2

  wp_cli option update blogdescription "Studio-Ready Beats on Native Rust WordPress (WPRS)" >/dev/null
  wp_cli option update template uithemebeatstore-rs >/dev/null
  wp_cli option update stylesheet uithemebeatstore-rs >/dev/null
  wp_cli option update active_plugins --format=json '["beatstore-wprs/beatstore-wprs.php"]' >/dev/null
  wp_cli option update permalink_structure '/%postname%/' >/dev/null
  wp_cli rewrite flush >/dev/null 2>&1 || true

  # Storefront pages
  HOME_ID="$(wp_cli post create --post_type=page --post_status=publish --post_name=home --post_title='Home' --post_content='' --porcelain)"
  BLOG_ID="$(wp_cli post create --post_type=page --post_status=publish --post_name=blog --post_title='Studio Blog' --post_content='' --porcelain)"
  wp_cli post create --post_type=page --post_status=publish --post_name=beats --post_title='Beat Catalog' --post_content='' >/dev/null
  wp_cli post create --post_type=page --post_status=publish --post_name=pricing --post_title='Licensing & Pricing' --post_content='' >/dev/null
  wp_cli post create --post_type=page --post_status=publish --post_name=contact --post_title='Contact Studio' --post_content='' >/dev/null
  wp_cli post create --post_type=page --post_status=publish --post_name=search --post_title='Search' --post_content='' >/dev/null

  wp_cli option update show_on_front page >/dev/null
  wp_cli option update page_on_front "$HOME_ID" >/dev/null
  wp_cli option update page_for_posts "$BLOG_ID" >/dev/null

  create_beat() {
    title="$1"
    slug="$2"
    audio="$3"
    bpm="$4"
    key="$5"
    genre="$6"
    mood="$7"
    dur="$8"
    free="$9"
    feat="${10}"
    mp3="${11}"
    wav="${12}"
    stems="${13}"
    excl="${14}"
    desc="${15}"

    pid="$(wp_cli post create \
      --post_type=post \
      --post_status=publish \
      --post_name="$slug" \
      --post_title="$title" \
      --post_content="$desc" \
      --porcelain)"

    wp_cli post meta update "$pid" _beatstore_is_beat 1 >/dev/null
    wp_cli post meta update "$pid" _beatstore_audio_url "$audio" >/dev/null
    wp_cli post meta update "$pid" _beatstore_bpm "$bpm" >/dev/null
    wp_cli post meta update "$pid" _beatstore_key "$key" >/dev/null
    wp_cli post meta update "$pid" _beatstore_genre "$genre" >/dev/null
    wp_cli post meta update "$pid" _beatstore_mood "$mood" >/dev/null
    wp_cli post meta update "$pid" _beatstore_producer "Northline" >/dev/null
    wp_cli post meta update "$pid" _beatstore_duration "$dur" >/dev/null
    wp_cli post meta update "$pid" _beatstore_free_download "$free" >/dev/null
    wp_cli post meta update "$pid" _beatstore_featured "$feat" >/dev/null
    wp_cli post meta update "$pid" _beatstore_price_mp3 "$mp3" >/dev/null
    wp_cli post meta update "$pid" _beatstore_price_wav "$wav" >/dev/null
    wp_cli post meta update "$pid" _beatstore_price_stems "$stems" >/dev/null
    wp_cli post meta update "$pid" _beatstore_price_exclusive "$excl" >/dev/null
  }

  DEMO_BASE="/wp-content/uploads/demo-beats"

  create_beat "Ancient Wun" "ancient-wun" "${DEMO_BASE}/ancient-wun.mp3" "140" "A Minor" "Trap" "Dark" "2:48" "1" "1" "29.99" "49.99" "149.99" "499.00" \
    "<p>Hard-hitting 808 bounce with eerie plucked melodies and wide stereo percussion. Mixed with headroom for lead vocals.</p>"

  create_beat "Modsolu" "modsolu" "${DEMO_BASE}/modsolu.mp3" "80" "F Major" "Boom Bap" "Chill" "3:04" "1" "1" "29.99" "49.99" "149.99" "499.00" \
    "<p>Warm dusty Rhodes chords over crisp swung drums and analog tape saturation. Built for storytelling verses.</p>"

  create_beat "Redd" "redd" "${DEMO_BASE}/redd.mp3" "145" "D Minor" "Drill" "Aggressive" "2:36" "0" "1" "34.99" "59.99" "169.99" "599.00" \
    "<p>Sliding sub-bass, sharp hi-hat counter rhythms, and tense cinematic brass stabs ready for high-energy hooks.</p>"

  create_beat "Ambient Ent" "ambient-ent" "${DEMO_BASE}/ambient-ent.mp3" "80" "C Minor" "R&B" "Atmospheric" "3:18" "1" "1" "29.99" "49.99" "149.99" "499.00" \
    "<p>Lush late-night synth pads, subtle vocal textures, and deep pocket drums crafted for melodic R&B and trap soul.</p>"

  create_beat "Night Shift" "night-shift" "${DEMO_BASE}/ancient-wun.mp3" "132" "G Minor" "Trap" "Moody" "2:52" "0" "0" "29.99" "49.99" "149.99" "499.00" \
    "<p>Nocturnal synth arpeggios layered over punchy kick patterns and clean low-end separation.</p>"

  create_beat "Glass House" "glass-house" "${DEMO_BASE}/modsolu.mp3" "92" "E Minor" "Lo-Fi" "Reflective" "2:41" "1" "0" "24.99" "44.99" "129.99" "449.00" \
    "<p>Delicate electric piano motifs and vinyl crackle paired with a relaxed boom-bap groove.</p>"

  create_beat "Block Radio" "block-radio" "${DEMO_BASE}/redd.mp3" "150" "F# Minor" "Drill" "Energetic" "2:29" "0" "0" "34.99" "59.99" "169.99" "599.00" \
    "<p>Uptempo percussion and heavy 808 glides engineered for club playback and live performances.</p>"

  create_beat "After Hours" "after-hours" "${DEMO_BASE}/ambient-ent.mp3" "86" "Bb Minor" "R&B" "Smooth" "3:12" "1" "0" "29.99" "49.99" "149.99" "499.00" \
    "<p>Velvet sub-bass, filtered chords, and crisp rimshots for late-night vocal sessions.</p>"

  # Seed 3 editorial blog posts
  wp_cli post create --post_type=post --post_status=publish \
    --post_name=running-beatstore-on-native-rust-wordpress \
    --post_title="Running a Beat Store on Native Rust WordPress (WPRS)" \
    --post_content="<p>This storefront runs on WPRS 1.0 with zero PHP runtime. Both the BeatStore UI theme and the BeatStore catalog plugin compile directly into a single native Rust binary backed by SQLite.</p><p>Notice how the sticky audio player stays active when you switch between the catalog, single beat pages, licensing, and blog posts.</p>" >/dev/null

  wp_cli post create --post_type=post --post_status=publish \
    --post_name=choosing-between-wav-lease-and-trackout-stems \
    --post_title="Choosing Between a WAV Lease and Trackout Stems" \
    --post_content="<p>If you plan to have a mixing engineer carve space around your lead vocal, Trackout Stems give you separate drums, 808, and melody channels. For fast singles and mixtapes, a 24-bit WAV Lease delivers lossless quality at a fraction of the budget.</p>" >/dev/null

  wp_cli post create --post_type=post --post_status=publish \
    --post_name=prepping-stems-for-streaming-masters \
    --post_title="How We Prep 24-Bit Stems for Streaming Masters" \
    --post_content="<p>Every beat in the Northline catalog is exported at 24-bit / 48 kHz with at least -6 dB of headroom on the two-track mixdown so your vocal chain glues cleanly without fighting a limiter.</p>" >/dev/null

  wp_cli option update beatstore_wprs_seeded 1 >/dev/null
  echo "beatstore-wprs: demo catalog seeded (8 beats, 3 blog posts, 6 pages)." >&2
fi

echo "beatstore-wprs: starting WPRS on http://0.0.0.0:${PORT}" >&2
exec "$WPRS_BIN" serve \
  --config "$CONFIG_PATH" \
  --listen "0.0.0.0:${PORT}" \
  --root "$WPRS_ROOT"
