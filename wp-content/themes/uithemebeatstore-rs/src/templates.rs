//! Native Rust templates for the BeatStore UI (WPRS) theme.

use crate::catalog::{self, BeatRecord, FilterParams, StoreConfig};
use crate::icons;
use wprs_php::PhpArray;
use wprs_theme::classic::{
    Templates, echo,
    general::{
        self, bloginfo, body_class, get_bloginfo, home_url, language_attributes,
    },
    head::{wp_body_open, wp_footer, wp_head},
    post, tags,
};
use wprs_theme::{ThemeContext, ThemeError};

pub fn register<C: ThemeContext + 'static>(templates: &mut Templates<C>) {
    templates.add("header", header::<C>);
    templates.add("footer", footer::<C>);
    templates.add("front-page", front_page::<C>);
    templates.add("page", page::<C>);
    templates.add("single", single::<C>);
    templates.add("index", index::<C>);
    templates.add("archive", archive::<C>);
    templates.add("search", search::<C>);
    templates.add("404", not_found::<C>);
}

fn s(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn e_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#039;"),
            _ => out.push(ch),
        }
    }
    out
}

fn e_attr(text: &str) -> String {
    e_html(text)
}

fn e_url(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("javascript:") || lower.starts_with("data:") || lower.starts_with("vbscript:") {
        return String::new();
    }
    e_html(trimmed)
}

fn site_home<C: ThemeContext>(ctx: &mut C, path: &str) -> Result<String, ThemeError> {
    Ok(s(&home_url(ctx, path)?))
}

fn theme_asset<C: ThemeContext>(ctx: &mut C, rel: &str) -> Result<String, ThemeError> {
    let base = wprs_theme::patterns::template_directory_uri(ctx)?;
    Ok(format!("{base}/{rel}"))
}

fn current_path<C: ThemeContext>(ctx: &C) -> String {
    let raw = s(&ctx.request_uri());
    raw.split('?').next().unwrap_or("/").to_owned()
}

fn is_active_nav(path: &str, slug: &str) -> bool {
    let clean = path.trim_matches('/');
    if slug.is_empty() {
        clean.is_empty()
    } else {
        clean == slug || clean.starts_with(&format!("{slug}/"))
    }
}

fn write_html<C: ThemeContext>(ctx: &mut C, html: &str) {
    echo(ctx, html.as_bytes());
}

// ============================================================================
// Header & Footer
// ============================================================================

fn header<C: ThemeContext>(ctx: &mut C, _args: &PhpArray) -> Result<(), ThemeError> {
    let home = site_home(ctx, "/")?;
    let beats_url = site_home(ctx, "/beats/")?;
    let pricing_url = site_home(ctx, "/pricing/")?;
    let blog_url = site_home(ctx, "/blog/")?;
    let contact_url = site_home(ctx, "/contact/")?;
    let search_url = site_home(ctx, "/search/")?;
    let site_name = s(&get_bloginfo(ctx, "name")?);
    let path = current_path(ctx);

    write_html(ctx, "<!doctype html>\n<html ");
    language_attributes(ctx)?;
    write_html(ctx, ">\n<head>\n<meta charset=\"");
    bloginfo(ctx, "charset")?;
    write_html(
        ctx,
        "\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <link rel=\"preconnect\" href=\"https://fonts.googleapis.com\">\n\
         <link rel=\"preconnect\" href=\"https://fonts.gstatic.com\" crossorigin>\n\
         <link rel=\"stylesheet\" href=\"https://fonts.googleapis.com/css2?family=IBM+Plex+Sans:wght@400;600;700&family=Montserrat:wght@600;700&display=swap\">\n",
    );
    wp_head(ctx)?;
    write_html(ctx, "</head>\n<body ");
    body_class(ctx)?;
    write_html(ctx, ">\n");
    wp_body_open(ctx)?;

    let nav_link = |href: &str, label: &str, slug: &str| {
        let active = if is_active_nav(&path, slug) {
            " is-active"
        } else {
            ""
        };
        format!(
            "<li class=\"ui-nav__item{active}\"><a href=\"{href}\" data-ui-nav=\"1\">{label}</a></li>",
            href = e_url(href),
            label = e_html(label),
        )
    };

    let nav_items = [
        nav_link(&home, "Home", ""),
        nav_link(&beats_url, "Beats", "beats"),
        nav_link(&pricing_url, "Licenses", "pricing"),
        nav_link(&blog_url, "Blog", "blog"),
        nav_link(&contact_url, "Contact", "contact"),
    ]
    .join("");

    let header_html = format!(
        r##"<div id="page" class="site ui-site">
<a class="skip-link screen-reader-text" href="#primary">Skip to content</a>
<header id="masthead" class="site-header ui-header" role="banner">
  <div class="ui-header__inner">
    <a class="ui-brand" href="{home}" data-ui-nav="1">
      <span class="ui-brand__icon">{wave}</span>
      <span class="ui-brand__name">{site_name}</span>
      <span class="ui-brand__pill" title="Running on native Rust WordPress (WPRS)">WPRS</span>
    </a>
    <nav class="ui-nav" aria-label="Primary navigation">
      <ul class="ui-nav__list">{nav_items}</ul>
    </nav>
    <div class="ui-header__actions">
      <a class="ui-icon-btn" href="{search_url}" data-ui-nav="1" aria-label="Search beats and posts">
        {search_icon}
      </a>
      <button type="button" class="ui-cart-trigger" data-ui-cart-toggle aria-label="Open shopping cart">
        {cart_icon}
        <span class="ui-cart-badge" data-ui-cart-count>0</span>
      </button>
      <button type="button" class="ui-mobile-toggle" data-ui-mobile-toggle aria-label="Open menu">
        {menu_icon}
      </button>
    </div>
  </div>
</header>
<div id="ui-page-shell" data-ui-shell>
"##,
        home = e_url(&home),
        wave = icons::WAVE_LOGO_SVG,
        site_name = e_html(&site_name),
        nav_items = nav_items,
        search_url = e_url(&search_url),
        search_icon = icons::SEARCH_ICON_SVG,
        cart_icon = icons::CART_ICON_SVG,
        menu_icon = icons::MENU_ICON_SVG,
    );
    write_html(ctx, &header_html);
    Ok(())
}

fn footer<C: ThemeContext>(ctx: &mut C, _args: &PhpArray) -> Result<(), ThemeError> {
    let home = site_home(ctx, "/")?;
    let beats_url = site_home(ctx, "/beats/")?;
    let pricing_url = site_home(ctx, "/pricing/")?;
    let blog_url = site_home(ctx, "/blog/")?;
    let contact_url = site_home(ctx, "/contact/")?;
    let admin_url = site_home(ctx, "/wp-admin/admin.php?page=beatstore-wprs")?;
    let site_name = s(&get_bloginfo(ctx, "name")?);
    let config = catalog::load_store_config(ctx);
    let beats = catalog::fetch_all_beats(ctx).unwrap_or_default();

    let payload = serde_json::json!({
        "config": config,
        "beats": beats,
    });
    // Escape `</` so serialized JSON can never close the `<script>` tag prematurely.
    let payload_json = serde_json::to_string(&payload)
        .unwrap_or_else(|_| "{}".into())
        .replace("</", "<\\/");

    let first_art = beats
        .first()
        .map(|b| b.art.clone())
        .unwrap_or_else(|| theme_asset(ctx, "assets/images/default-cover-art.png").unwrap_or_default());

    let footer_html = format!(
        r##"</div><!-- /#ui-page-shell -->

<footer id="colophon" class="site-footer ui-footer">
  <div class="ui-footer__inner">
    <div class="ui-footer__brand">
      <a class="ui-brand ui-brand--light" href="{home}" data-ui-nav="1">
        <span class="ui-brand__icon">{wave}</span>
        <span class="ui-brand__name">{site_name}</span>
      </a>
      <p class="ui-footer__tagline">BeatStore UI storefront compiled natively in Rust on WPRS. Zero PHP runtime, instant previews, and persistent audio playback.</p>
    </div>
    <div class="ui-footer__col">
      <h4>Catalog</h4>
      <ul>
        <li><a href="{beats_url}" data-ui-nav="1">All Beats</a></li>
        <li><a href="{pricing_url}" data-ui-nav="1">License Tiers</a></li>
        <li><a href="{blog_url}" data-ui-nav="1">Studio Blog</a></li>
      </ul>
    </div>
    <div class="ui-footer__col">
      <h4>Licensing</h4>
      <ul>
        <li><a href="{pricing_url}" data-ui-nav="1">MP3 &amp; WAV Leases</a></li>
        <li><a href="{pricing_url}" data-ui-nav="1">Trackout Stems</a></li>
        <li><a href="{pricing_url}" data-ui-nav="1">Exclusive Rights</a></li>
      </ul>
    </div>
    <div class="ui-footer__col">
      <h4>Studio</h4>
      <ul>
        <li><a href="{contact_url}" data-ui-nav="1">Contact Producer</a></li>
        <li><a href="{admin_url}">BeatStore Admin</a></li>
      </ul>
    </div>
  </div>
  <div class="ui-footer__bottom">
    <span>&copy; 2026 {site_name} &middot; Built with BeatStore UI (WPRS)</span>
    <span class="ui-footer__stack">Rust + SQLite + WPRS 1.0</span>
  </div>
</footer>

<!-- Persistent Sticky Audio Player (survives soft navigation) -->
<aside id="ui-sticky-player" class="ui-player" aria-label="Beat audio player" hidden>
  <div class="ui-player__inner">
    <div class="ui-player__track">
      <img class="ui-player__art" id="ui-player-art" src="{first_art}" alt="" width="48" height="48">
      <div class="ui-player__meta">
        <a class="ui-player__title" id="ui-player-title" href="{beats_url}" data-ui-nav="1">Select a beat</a>
        <div class="ui-player__sub" id="ui-player-sub">Ready to play</div>
      </div>
    </div>

    <div class="ui-player__controls">
      <button type="button" class="ui-player__btn" data-ui-prev aria-label="Previous beat">{prev_icon}</button>
      <button type="button" class="ui-player__play" data-ui-play-toggle aria-label="Play or pause">
        <span class="ui-icon-play">{play_icon}</span>
        <span class="ui-icon-pause">{pause_icon}</span>
      </button>
      <button type="button" class="ui-player__btn" data-ui-next aria-label="Next beat">{next_icon}</button>
      <button type="button" class="ui-player__btn" data-ui-repeat aria-label="Repeat track" aria-pressed="false">{repeat_icon}</button>
    </div>

    <div class="ui-player__wave-wrap">
      <span class="ui-player__time" id="ui-player-cur">0:00</span>
      <div class="ui-player__scrubber" id="ui-player-scrubber" role="slider" aria-label="Seek audio" aria-valuemin="0" aria-valuemax="100" aria-valuenow="0" tabindex="0">
        <canvas id="ui-player-canvas" width="520" height="40"></canvas>
      </div>
      <span class="ui-player__time" id="ui-player-dur">0:00</span>
    </div>

    <div class="ui-player__right">
      <div class="ui-player__vol">
        {vol_icon}
        <input id="ui-player-volume" type="range" min="0" max="1" step="0.02" value="0.9" aria-label="Volume">
      </div>
      <button type="button" class="ui-btn ui-btn--primary ui-player__buy" id="ui-player-buy" data-ui-buy-active>
        {cart_icon} <span id="ui-player-buy-label">License</span>
      </button>
    </div>
  </div>
  <audio id="ui-audio" preload="metadata" crossorigin="anonymous"></audio>
</aside>

<!-- License Picker Modal -->
<div id="ui-license-modal" class="ui-modal" role="dialog" aria-modal="true" aria-labelledby="ui-license-modal-title" hidden>
  <div class="ui-modal__backdrop" data-ui-modal-close></div>
  <div class="ui-modal__panel">
    <div class="ui-modal__header">
      <div class="ui-modal__track">
        <img id="ui-modal-art" src="{first_art}" alt="" width="56" height="56">
        <div>
          <span class="ui-eyebrow">Choose License</span>
          <h3 id="ui-license-modal-title">Select a License</h3>
          <p id="ui-modal-meta" class="ui-muted"></p>
        </div>
      </div>
      <button type="button" class="ui-modal__close" data-ui-modal-close aria-label="Close license modal">{close_icon}</button>
    </div>
    <div id="ui-modal-tiers" class="ui-license-grid"></div>
  </div>
</div>

<!-- Free Download Modal -->
<div id="ui-free-modal" class="ui-modal" role="dialog" aria-modal="true" aria-labelledby="ui-free-modal-title" hidden>
  <div class="ui-modal__backdrop" data-ui-modal-close></div>
  <div class="ui-modal__panel ui-modal__panel--sm">
    <div class="ui-modal__header">
      <div>
        <span class="ui-eyebrow">Free Tagged Preview</span>
        <h3 id="ui-free-modal-title">Download Beat</h3>
      </div>
      <button type="button" class="ui-modal__close" data-ui-modal-close aria-label="Close download modal">{close_icon}</button>
    </div>
    <p class="ui-muted">Enter an email address to unlock the non-commercial tagged MP3 preview for demo recording.</p>
    <form id="ui-free-form" class="ui-form">
      <label for="ui-free-email">Email Address</label>
      <input id="ui-free-email" type="email" required placeholder="artist@studio.com">
      <button type="submit" class="ui-btn ui-btn--primary ui-btn--full">Download MP3 Preview</button>
    </form>
  </div>
</div>

<!-- Slide-over Cart Drawer -->
<div id="ui-cart-drawer" class="ui-drawer" role="dialog" aria-modal="true" aria-label="Shopping cart" hidden>
  <div class="ui-drawer__backdrop" data-ui-cart-close></div>
  <div class="ui-drawer__panel">
    <div class="ui-drawer__header">
      <h3>Your Cart</h3>
      <button type="button" class="ui-modal__close" data-ui-cart-close aria-label="Close cart">{close_icon}</button>
    </div>
    <div id="ui-cart-items" class="ui-drawer__body"></div>
    <div class="ui-drawer__footer">
      <div class="ui-cart-total">
        <span>Server-Verified Total</span>
        <strong id="ui-cart-total">$0.00</strong>
      </div>
      <button type="button" class="ui-btn ui-btn--primary ui-btn--full" id="ui-checkout-btn">Proceed to Checkout</button>
      <button type="button" class="ui-btn ui-btn--ghost ui-btn--full" id="ui-cart-clear">Clear Cart</button>
    </div>
  </div>
</div>

<!-- Checkout Payment Modal (Server-Side Cart -> Stripe / PayPal / Test) -->
<div id="ui-checkout-modal" class="ui-modal" role="dialog" aria-modal="true" aria-labelledby="ui-checkout-title" hidden>
  <div class="ui-modal__backdrop" data-ui-modal-close></div>
  <div class="ui-modal__panel ui-modal__panel--sm">
    <div class="ui-modal__header">
      <div>
        <span class="ui-eyebrow">Secure Server Checkout</span>
        <h3 id="ui-checkout-title">Complete License Order</h3>
      </div>
      <button type="button" class="ui-modal__close" data-ui-modal-close aria-label="Close checkout">{close_icon}</button>
    </div>
    <div id="ui-checkout-summary"></div>
    <div id="ui-checkout-error" class="ui-alert ui-alert--error" hidden></div>
    <form id="ui-checkout-form" class="ui-form">
      <label for="ui-buyer-name">Artist / Legal Name (for license)</label>
      <input id="ui-buyer-name" type="text" required placeholder="Jordan Rivera">
      <label for="ui-buyer-email">Delivery Email</label>
      <input id="ui-buyer-email" type="email" required placeholder="jordan@example.com">
      <div id="ui-checkout-gateways" class="ui-gateway-actions"></div>
    </form>
  </div>
</div>

<!-- Mobile Navigation Drawer -->
<div id="ui-mobile-drawer" class="ui-drawer" role="dialog" aria-modal="true" aria-label="Mobile menu" hidden>
  <div class="ui-drawer__backdrop" data-ui-mobile-close></div>
  <div class="ui-drawer__panel ui-drawer__panel--nav">
    <div class="ui-drawer__header">
      <span class="ui-brand__name">{site_name}</span>
      <button type="button" class="ui-modal__close" data-ui-mobile-close aria-label="Close menu">{close_icon}</button>
    </div>
    <nav class="ui-mobile-nav">
      <a href="{home}" data-ui-nav="1" data-ui-mobile-close>Home</a>
      <a href="{beats_url}" data-ui-nav="1" data-ui-mobile-close>Beats</a>
      <a href="{pricing_url}" data-ui-nav="1" data-ui-mobile-close>Licenses</a>
      <a href="{blog_url}" data-ui-nav="1" data-ui-mobile-close>Blog</a>
      <a href="{contact_url}" data-ui-nav="1" data-ui-mobile-close>Contact</a>
      <a href="{admin_url}">BeatStore Admin</a>
    </nav>
  </div>
</div>

<div id="ui-toast" class="ui-toast" role="status" aria-live="polite" hidden></div>
<script type="application/json" id="ui-beatstore-catalog">{payload_json}</script>
</div><!-- /#page -->
"##,
        home = e_url(&home),
        beats_url = e_url(&beats_url),
        pricing_url = e_url(&pricing_url),
        blog_url = e_url(&blog_url),
        contact_url = e_url(&contact_url),
        admin_url = e_url(&admin_url),
        site_name = e_html(&site_name),
        wave = icons::WAVE_LOGO_SVG,
        first_art = e_url(&first_art),
        prev_icon = icons::PREV_ICON_SVG,
        play_icon = icons::PLAY_ICON_SVG,
        pause_icon = icons::PAUSE_ICON_SVG,
        next_icon = icons::NEXT_ICON_SVG,
        repeat_icon = icons::REPEAT_ICON_SVG,
        vol_icon = icons::VOLUME_ICON_SVG,
        cart_icon = icons::CART_ICON_SVG,
        close_icon = icons::CLOSE_ICON_SVG,
        payload_json = payload_json,
    );
    write_html(ctx, &footer_html);
    wp_footer(ctx)?;
    write_html(ctx, "</body>\n</html>\n");
    Ok(())
}

// ============================================================================
// Front Page
// ============================================================================

fn front_page<C: ThemeContext>(ctx: &mut C, _args: &PhpArray) -> Result<(), ThemeError> {
    tags::get_header(ctx, None, &PhpArray::new())?;

    let config = catalog::load_store_config(ctx);
    let beats = catalog::fetch_all_beats(ctx).unwrap_or_default();
    let params = catalog::parse_filter_params(ctx);
    let filtered = catalog::filter_beats(&beats, &params);
    let featured: Vec<&BeatRecord> = beats.iter().filter(|b| b.featured).take(4).collect();
    let featured_list: Vec<&BeatRecord> = if featured.is_empty() {
        beats.iter().take(4).collect()
    } else {
        featured
    };

    let hero_bg = theme_asset(ctx, "assets/images/header-dj.jpg")?;
    let pricing_bg = theme_asset(ctx, "assets/images/pricing-table-bg.jpg")?;
    let beats_url = site_home(ctx, "/beats/")?;
    let blog_posts = catalog::fetch_blog_posts(ctx, 3).unwrap_or_default();

    let hero_html = format!(
        r##"<main id="primary" class="site-main">
<section class="ui-hero" style="background-image:url('{hero_bg}')">
  <div class="ui-hero__scrim"></div>
  <div class="ui-hero__inner">
    <div class="ui-hero__eyebrow">
      <span class="ui-dot"></span>
      <span>{producer} &middot; Native Rust WordPress (WPRS)</span>
    </div>
    <h1 class="ui-hero__title">{headline}</h1>
    <p class="ui-hero__lead">{lead}</p>
    <form class="ui-hero__search" action="{beats_url}" method="get" data-ui-search-form>
      <input type="search" name="q" value="{query}" placeholder="Search beats by title, genre, mood, key, or BPM..." aria-label="Search beats">
      <button type="submit" class="ui-btn ui-btn--primary">{search_icon} <span>Search</span></button>
    </form>
  </div>
</section>
"##,
        hero_bg = e_url(&hero_bg),
        producer = e_html(&config.producer_name),
        headline = e_html(&config.hero_headline),
        lead = e_html(&config.hero_text),
        beats_url = e_url(&beats_url),
        query = e_attr(&params.query),
        search_icon = icons::SEARCH_ICON_SVG,
    );
    write_html(ctx, &hero_html);

    if !featured_list.is_empty() {
        write_html(
            ctx,
            r##"<section class="ui-section ui-section--featured">
  <div class="ui-container">
    <div class="ui-section__head">
      <div>
        <span class="ui-eyebrow">Spotlight</span>
        <h2>Featured Beats</h2>
      </div>
      <a class="ui-link" href=""##,
        );
        write_html(ctx, &e_url(&beats_url));
        write_html(ctx, r##"" data-ui-nav="1">Browse Full Catalog &rarr;</a>
    </div>
    <div class="ui-featured-grid">
"##);
        for beat in featured_list {
            write_html(ctx, &render_beat_card(beat));
        }
        write_html(ctx, "</div></div></section>\n");
    }

    // Main Beat Catalog Section
    write_html(
        ctx,
        &render_catalog_section(&config, &beats, &filtered, &params, &beats_url, true),
    );

    // Licensing Tiers Section
    write_html(ctx, &render_pricing_section(&config, &pricing_bg));

    // Latest Blog Posts Section
    if !blog_posts.is_empty() {
        let blog_url = site_home(ctx, "/blog/")?;
        write_html(
            ctx,
            &format!(
                r##"<section class="ui-section ui-section--blog">
  <div class="ui-container">
    <div class="ui-section__head">
      <div>
        <span class="ui-eyebrow">Studio Notes</span>
        <h2>Latest From the Blog</h2>
      </div>
      <a class="ui-link" href="{blog_url}" data-ui-nav="1">All Articles &rarr;</a>
    </div>
    <div class="ui-post-grid">
"##,
                blog_url = e_url(&blog_url),
            ),
        );
        for row in &blog_posts {
            let card = render_post_card(ctx, row)?;
            write_html(ctx, &card);
        }
        write_html(ctx, "</div></div></section>\n");
    }

    write_html(ctx, "</main>\n");
    tags::get_footer(ctx, None, &PhpArray::new())?;
    Ok(())
}

// ============================================================================
// Page Dispatcher (beats, pricing, contact, search, generic pages)
// ============================================================================

fn page<C: ThemeContext>(ctx: &mut C, _args: &PhpArray) -> Result<(), ThemeError> {
    tags::get_header(ctx, None, &PhpArray::new())?;

    let mut slug = String::new();
    let mut title = String::new();
    if let Some(row) = wprs_theme::classic::conditional::main_query(ctx)?
        .posts
        .first()
        .cloned()
    {
        slug = s(&post::field(&row, "post_name"));
        title = s(&post::field(&row, "post_title"));
    }

    match slug.as_str() {
        "beats" | "catalog" | "store" => render_beats_page(ctx, &title)?,
        "pricing" | "licenses" => render_pricing_page(ctx, &title)?,
        "contact" => render_contact_page(ctx, &title)?,
        "search" => render_search_content(ctx)?,
        "blog" => render_blog_index(ctx, &title)?,
        _ => render_generic_page(ctx)?,
    }

    tags::get_footer(ctx, None, &PhpArray::new())?;
    Ok(())
}

fn render_beats_page<C: ThemeContext>(ctx: &mut C, title: &str) -> Result<(), ThemeError> {
    let config = catalog::load_store_config(ctx);
    let beats = catalog::fetch_all_beats(ctx).unwrap_or_default();
    let params = catalog::parse_filter_params(ctx);
    let filtered = catalog::filter_beats(&beats, &params);
    let banner = theme_asset(ctx, "assets/images/header-headphones.jpg")?;
    let beats_url = site_home(ctx, "/beats/")?;
    let heading = if title.is_empty() {
        &config.catalog_label
    } else {
        title
    };

    write_html(
        ctx,
        &format!(
            r##"<main id="primary" class="site-main">
<section class="ui-page-banner" style="background-image:url('{banner}')">
  <div class="ui-page-banner__scrim"></div>
  <div class="ui-container ui-page-banner__inner">
    <span class="ui-eyebrow">BeatStore Catalog</span>
    <h1>{heading}</h1>
    <p>Filter by genre, mood, or BPM. Click any track to audition in the persistent studio player.</p>
  </div>
</section>
"##,
            banner = e_url(&banner),
            heading = e_html(heading),
        ),
    );
    write_html(
        ctx,
        &render_catalog_section(&config, &beats, &filtered, &params, &beats_url, false),
    );
    write_html(ctx, "</main>\n");
    Ok(())
}

fn render_pricing_page<C: ThemeContext>(ctx: &mut C, title: &str) -> Result<(), ThemeError> {
    let config = catalog::load_store_config(ctx);
    let pricing_bg = theme_asset(ctx, "assets/images/pricing-table-bg.jpg")?;
    let banner = theme_asset(ctx, "assets/images/header-dj.jpg")?;
    let beats_url = site_home(ctx, "/beats/")?;
    let heading = if title.is_empty() {
        "Licensing & Pricing"
    } else {
        title
    };

    write_html(
        ctx,
        &format!(
            r##"<main id="primary" class="site-main">
<section class="ui-page-banner" style="background-image:url('{banner}')">
  <div class="ui-page-banner__scrim"></div>
  <div class="ui-container ui-page-banner__inner">
    <span class="ui-eyebrow">Commercial Rights</span>
    <h1>{heading}</h1>
    <p>Clear, instant licensing terms for independent artists, labels, and sync placements.</p>
  </div>
</section>
"##,
            banner = e_url(&banner),
            heading = e_html(heading),
        ),
    );
    write_html(ctx, &render_pricing_section(&config, &pricing_bg));

    write_html(
        ctx,
        &format!(
            r##"<section class="ui-section">
  <div class="ui-container ui-faq-grid">
    <div class="ui-card-box">
      <h3>Instant File Delivery</h3>
      <p>Every license includes untagged audio files ready for mastering and release on Spotify, Apple Music, and YouTube.</p>
    </div>
    <div class="ui-card-box">
      <h3>Upgrade Anytime</h3>
      <p>Start with an MP3 or WAV lease and pay only the difference if you later upgrade to Trackout Stems or Exclusive Rights.</p>
    </div>
    <div class="ui-card-box">
      <h3>Ready to Audition?</h3>
      <p>Browse the full catalog, add licenses to your cart, and keep your audio playing across every page.</p>
      <a class="ui-btn ui-btn--primary" href="{beats_url}" data-ui-nav="1">Open Beat Catalog</a>
    </div>
  </div>
</section>
</main>
"##,
            beats_url = e_url(&beats_url),
        ),
    );
    Ok(())
}

fn render_contact_page<C: ThemeContext>(ctx: &mut C, title: &str) -> Result<(), ThemeError> {
    let config = catalog::load_store_config(ctx);
    let banner = theme_asset(ctx, "assets/images/header-headphones.jpg")?;
    let heading = if title.is_empty() {
        "Contact Studio"
    } else {
        title
    };

    write_html(
        ctx,
        &format!(
            r##"<main id="primary" class="site-main">
<section class="ui-page-banner" style="background-image:url('{banner}')">
  <div class="ui-page-banner__scrim"></div>
  <div class="ui-container ui-page-banner__inner">
    <span class="ui-eyebrow">Custom Production &amp; Exclusive Inquiries</span>
    <h1>{heading}</h1>
    <p>Reach out to {producer} for exclusive buyouts, custom beats, mixing, or sync clearances.</p>
  </div>
</section>
<section class="ui-section">
  <div class="ui-container ui-contact-grid">
    <div class="ui-card-box">
      <h2>Send a Studio Inquiry</h2>
      <form class="ui-form" data-ui-contact-form>
        <label for="ui-contact-name">Your Name</label>
        <input id="ui-contact-name" type="text" required placeholder="Artist or manager name">
        <label for="ui-contact-email">Email Address</label>
        <input id="ui-contact-email" type="email" required placeholder="you@label.com">
        <label for="ui-contact-topic">Inquiry Type</label>
        <select id="ui-contact-topic">
          <option>Exclusive Rights Offer</option>
          <option>Custom Beat Production</option>
          <option>Mixing &amp; Mastering</option>
          <option>License Support</option>
        </select>
        <label for="ui-contact-msg">Project Details</label>
        <textarea id="ui-contact-msg" rows="5" required placeholder="Share beat title, release timeline, or reference links..."></textarea>
        <button type="submit" class="ui-btn ui-btn--primary">Send Inquiry</button>
      </form>
    </div>
    <div class="ui-card-box ui-card-box--dark">
      <span class="ui-eyebrow">Direct Studio Desk</span>
      <h3>{producer}</h3>
      <p class="ui-muted">Typical response time is under 24 hours for exclusive offers and custom sessions.</p>
      <ul class="ui-check-list">
        <li>{check} Custom exclusive contracts</li>
        <li>{check} 24-bit WAV + tracked stems</li>
        <li>{check} Sync &amp; TV/Film clearance ready</li>
      </ul>
    </div>
  </div>
</section>
</main>
"##,
            banner = e_url(&banner),
            heading = e_html(heading),
            producer = e_html(&config.producer_name),
            check = icons::CHECK_ICON_SVG,
        ),
    );
    Ok(())
}

fn render_generic_page<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let banner = theme_asset(ctx, "assets/images/header-headphones.jpg")?;
    write_html(ctx, "<main id=\"primary\" class=\"site-main\">");
    post::each_post(ctx, |ctx| {
        let title = s(&post::get_the_title(ctx)?);
        write_html(
            ctx,
            &format!(
                r##"<section class="ui-page-banner ui-page-banner--sm" style="background-image:url('{banner}')">
  <div class="ui-page-banner__scrim"></div>
  <div class="ui-container ui-page-banner__inner">
    <h1>{title}</h1>
  </div>
</section>
<section class="ui-section">
  <div class="ui-container ui-prose">
"##,
                banner = e_url(&banner),
                title = e_html(&title),
            ),
        );
        post::the_content(ctx, None)?;
        write_html(ctx, "</div></section>");
        Ok(())
    })?;
    write_html(ctx, "</main>\n");
    Ok(())
}

// ============================================================================
// Single Post (Beat Detail OR Editorial Blog Post)
// ============================================================================

fn single<C: ThemeContext>(ctx: &mut C, _args: &PhpArray) -> Result<(), ThemeError> {
    tags::get_header(ctx, None, &PhpArray::new())?;

    let first_post = wprs_theme::classic::conditional::main_query(ctx)?
        .posts
        .first()
        .cloned();

    if let Some(ref row) = first_post
        && let Some(beat) = catalog::beat_from_post_row(ctx, row)?
    {
        render_single_beat(ctx, &beat)?;
        tags::get_footer(ctx, None, &PhpArray::new())?;
        return Ok(());
    }

    // Regular Blog Article
    let banner = theme_asset(ctx, "assets/images/default-sidebar.jpg")?;
    let beats_url = site_home(ctx, "/beats/")?;
    write_html(ctx, "<main id=\"primary\" class=\"site-main\">");
    post::each_post(ctx, |ctx| {
        let title = s(&post::get_the_title(ctx)?);
        let date = s(&post::get_the_date(ctx, "")?);
        write_html(
            ctx,
            &format!(
                r##"<article class="ui-article">
<section class="ui-page-banner ui-page-banner--sm" style="background-image:url('{banner}')">
  <div class="ui-page-banner__scrim"></div>
  <div class="ui-container ui-page-banner__inner">
    <span class="ui-eyebrow">Studio Blog &middot; {date}</span>
    <h1>{title}</h1>
  </div>
</section>
<section class="ui-section">
  <div class="ui-container ui-article__layout">
    <div class="ui-prose">
"##,
                banner = e_url(&banner),
                date = e_html(&date),
                title = e_html(&title),
            ),
        );
        post::the_content(ctx, None)?;
        write_html(
            ctx,
            &format!(
                r##"    </div>
    <aside class="ui-article__aside">
      <div class="ui-card-box ui-card-box--dark">
        <span class="ui-eyebrow">Listen While Reading</span>
        <h3>Audition the Beat Catalog</h3>
        <p class="ui-muted">Start any preview in the sticky player and continue reading without audio dropouts.</p>
        <a class="ui-btn ui-btn--primary ui-btn--full" href="{beats_url}" data-ui-nav="1">Browse Beats</a>
      </div>
    </aside>
  </div>
</section>
</article>
"##,
                beats_url = e_url(&beats_url),
            ),
        );
        Ok(())
    })?;
    write_html(ctx, "</main>\n");

    tags::get_footer(ctx, None, &PhpArray::new())?;
    Ok(())
}

fn render_single_beat<C: ThemeContext>(ctx: &mut C, beat: &BeatRecord) -> Result<(), ThemeError> {
    let beats_url = site_home(ctx, "/beats/")?;
    let all_beats = catalog::fetch_all_beats(ctx).unwrap_or_default();
    let related: Vec<BeatRecord> = all_beats
        .into_iter()
        .filter(|b| b.id != beat.id)
        .take(5)
        .collect();

    let free_btn = if beat.free_download {
        format!(
            r##"<button type="button" class="ui-btn ui-btn--glass" data-ui-free-id="{id}">{dl} Free Download</button>"##,
            id = beat.id,
            dl = icons::DOWNLOAD_ICON_SVG,
        )
    } else {
        String::new()
    };

    let bpm_pill = if beat.bpm.is_empty() {
        String::new()
    } else {
        format!(
            "<span class=\"ui-meta-pill\">{} BPM</span>",
            e_html(&beat.bpm)
        )
    };
    let key_pill = if beat.key.is_empty() {
        String::new()
    } else {
        format!(
            "<span class=\"ui-meta-pill\">Key: {}</span>",
            e_html(&beat.key)
        )
    };
    let genre_pill = if beat.genre.is_empty() {
        String::new()
    } else {
        format!("<span class=\"ui-meta-pill\">{}</span>", e_html(&beat.genre))
    };
    let mood_pill = if beat.mood.is_empty() {
        String::new()
    } else {
        format!("<span class=\"ui-meta-pill\">{}</span>", e_html(&beat.mood))
    };

    write_html(
        ctx,
        &format!(
            r##"<main id="primary" class="site-main">
<section class="ui-single-beat">
  <div class="ui-container ui-single-beat__grid">
    <div class="ui-single-beat__art-wrap">
      <img class="ui-single-beat__art" src="{art}" alt="{title}" width="360" height="360">
      <button type="button" class="ui-single-beat__play" data-ui-play-id="{id}" aria-label="Play {title}">
        <span class="ui-state-play">{play_circle}</span>
        <span class="ui-state-eq">{eq}</span>
      </button>
    </div>
    <div class="ui-single-beat__info">
      <a class="ui-breadcrumb" href="{beats_url}" data-ui-nav="1">&larr; Back to Beat Catalog</a>
      <h1 class="ui-single-beat__title">{title}</h1>
      <p class="ui-single-beat__producer">Produced by <strong>{producer}</strong> &middot; {duration}</p>
      <div class="ui-single-beat__pills">{bpm_pill}{key_pill}{genre_pill}{mood_pill}</div>
      <div class="ui-single-beat__actions">
        <button type="button" class="ui-btn ui-btn--primary" data-ui-play-id="{id}">
          {play_icon} <span>Play Preview</span>
        </button>
        <button type="button" class="ui-btn ui-btn--accent-outline" data-ui-buy-id="{id}">
          {cart_icon} <span>License from {min_price}</span>
        </button>
        {free_btn}
        <button type="button" class="ui-btn ui-btn--glass" data-ui-share-url="{url}" data-ui-share-title="{title}">
          {share_icon} <span>Share</span>
        </button>
      </div>
    </div>
  </div>
</section>
"##,
            art = e_url(&beat.art),
            title = e_html(&beat.title),
            id = beat.id,
            play_circle = icons::PLAY_CIRCLE_SVG,
            eq = icons::EQUALIZER_SVG,
            beats_url = e_url(&beats_url),
            producer = e_html(&beat.producer),
            duration = e_html(&beat.duration),
            bpm_pill = bpm_pill,
            key_pill = key_pill,
            genre_pill = genre_pill,
            mood_pill = mood_pill,
            play_icon = icons::PLAY_ICON_SVG,
            cart_icon = icons::CART_ICON_SVG,
            min_price = e_html(&beat.min_price),
            free_btn = free_btn,
            url = e_url(&beat.url),
            share_icon = icons::SHARE_ICON_SVG,
        ),
    );

    // Inline License Picker Grid
    write_html(
        ctx,
        r##"<section class="ui-section">
  <div class="ui-container">
    <div class="ui-section__head">
      <div>
        <span class="ui-eyebrow">Instant Checkout</span>
        <h2>Select a License for This Beat</h2>
      </div>
    </div>
    <div class="ui-license-grid ui-license-grid--4">
"##,
    );
    for (idx, offer) in beat.offers.iter().enumerate() {
        let popular_cls = if idx == 1 { " is-popular" } else { "" };
        let items: String = offer
            .lines
            .iter()
            .map(|l| format!("<li>{} {}</li>", icons::CHECK_ICON_SVG, e_html(l)))
            .collect();
        write_html(
            ctx,
            &format!(
                r##"<div class="ui-license-card{popular_cls}">
  <div class="ui-license-card__top">
    <h3>{name}</h3>
    <div class="ui-license-card__price">{amount}</div>
    <div class="ui-license-card__files">{files}</div>
  </div>
  <ul class="ui-check-list">{items}</ul>
  <button type="button" class="ui-btn ui-btn--primary ui-btn--full" data-ui-add-cart="{beat_id}" data-ui-offer-id="{offer_id}">
    Add to Cart &middot; {amount}
  </button>
</div>
"##,
                name = e_html(&offer.name),
                amount = e_html(&offer.amount),
                files = e_html(&offer.files),
                items = items,
                beat_id = beat.id,
                offer_id = e_attr(&offer.id),
            ),
        );
    }
    write_html(ctx, "</div></div></section>\n");

    // Track Description / Notes
    write_html(ctx, "<section class=\"ui-section ui-section--tight\"><div class=\"ui-container ui-prose\">");
    post::each_post(ctx, |ctx| {
        post::the_content(ctx, None)?;
        Ok(())
    })?;
    write_html(ctx, "</div></section>\n");

    // Related Beats
    if !related.is_empty() {
        write_html(
            ctx,
            r##"<section class="ui-section">
  <div class="ui-container">
    <div class="ui-section__head">
      <div>
        <span class="ui-eyebrow">Keep Listening</span>
        <h2>More Beats From the Catalog</h2>
      </div>
    </div>
    <div class="ui-tracklist" data-ui-tracklist>
"##,
        );
        for b in &related {
            write_html(ctx, &render_track_row(b));
        }
        write_html(ctx, "</div></div></section>\n");
    }

    write_html(ctx, "</main>\n");
    Ok(())
}

// ============================================================================
// Blog Index, Archive, Search, 404
// ============================================================================

fn index<C: ThemeContext>(ctx: &mut C, _args: &PhpArray) -> Result<(), ThemeError> {
    tags::get_header(ctx, None, &PhpArray::new())?;
    render_blog_index(ctx, "Studio Blog")?;
    tags::get_footer(ctx, None, &PhpArray::new())?;
    Ok(())
}

fn archive<C: ThemeContext>(ctx: &mut C, _args: &PhpArray) -> Result<(), ThemeError> {
    tags::get_header(ctx, None, &PhpArray::new())?;
    render_blog_index(ctx, "Archive")?;
    tags::get_footer(ctx, None, &PhpArray::new())?;
    Ok(())
}

fn render_blog_index<C: ThemeContext>(ctx: &mut C, heading: &str) -> Result<(), ThemeError> {
    let banner = theme_asset(ctx, "assets/images/default-sidebar.jpg")?;
    let posts = catalog::fetch_blog_posts(ctx, 12).unwrap_or_default();

    write_html(
        ctx,
        &format!(
            r##"<main id="primary" class="site-main">
<section class="ui-page-banner ui-page-banner--sm" style="background-image:url('{banner}')">
  <div class="ui-page-banner__scrim"></div>
  <div class="ui-container ui-page-banner__inner">
    <span class="ui-eyebrow">BeatStore Journal</span>
    <h1>{heading}</h1>
  </div>
</section>
<section class="ui-section">
  <div class="ui-container">
"##,
            banner = e_url(&banner),
            heading = e_html(heading),
        ),
    );

    if posts.is_empty() {
        write_html(ctx, "<p class=\"ui-empty\">No blog posts published yet.</p>");
    } else {
        write_html(ctx, "<div class=\"ui-post-grid\">");
        for row in &posts {
            let card = render_post_card(ctx, row)?;
            write_html(ctx, &card);
        }
        write_html(ctx, "</div>");
    }

    write_html(ctx, "</div></section></main>\n");
    Ok(())
}

fn search<C: ThemeContext>(ctx: &mut C, _args: &PhpArray) -> Result<(), ThemeError> {
    tags::get_header(ctx, None, &PhpArray::new())?;
    render_search_content(ctx)?;
    tags::get_footer(ctx, None, &PhpArray::new())?;
    Ok(())
}

fn render_search_content<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let params = catalog::parse_filter_params(ctx);
    let q = if params.query.is_empty() {
        s(&general::get_search_query(ctx, false)?)
    } else {
        params.query.clone()
    };
    let search_url = site_home(ctx, "/search/")?;
    let all_beats = catalog::fetch_all_beats(ctx).unwrap_or_default();
    let matched_beats = if q.is_empty() {
        all_beats.clone()
    } else {
        catalog::filter_beats(
            &all_beats,
            &FilterParams {
                query: q.clone(),
                ..FilterParams::default()
            },
        )
    };
    let matched_posts = if q.is_empty() {
        Vec::new()
    } else {
        catalog::search_articles(ctx, &q, 6).unwrap_or_default()
    };

    write_html(
        ctx,
        &format!(
            r##"<main id="primary" class="site-main">
<section class="ui-section ui-section--search-head">
  <div class="ui-container">
    <span class="ui-eyebrow">Storefront Search</span>
    <h1>{title}</h1>
    <form class="ui-hero__search ui-hero__search--light" action="{search_url}" method="get" data-ui-search-form>
      <input type="search" name="q" value="{q_attr}" placeholder="Search beats, genres, moods, BPM, or blog articles...">
      <button type="submit" class="ui-btn ui-btn--primary">{search_icon} <span>Search</span></button>
    </form>
  </div>
</section>
<section class="ui-section">
  <div class="ui-container">
    <div class="ui-section__head">
      <h2>Matching Beats ({beat_count})</h2>
    </div>
"##,
            title = if q.is_empty() {
                "Search Catalog".into()
            } else {
                format!("Results for \"{}\"", e_html(&q))
            },
            search_url = e_url(&search_url),
            q_attr = e_attr(&q),
            search_icon = icons::SEARCH_ICON_SVG,
            beat_count = matched_beats.len(),
        ),
    );

    if matched_beats.is_empty() {
        write_html(ctx, "<p class=\"ui-empty\">No beats matched that search.</p>");
    } else {
        write_html(ctx, "<div class=\"ui-tracklist\" data-ui-tracklist>");
        for beat in &matched_beats {
            write_html(ctx, &render_track_row(beat));
        }
        write_html(ctx, "</div>");
    }

    if !matched_posts.is_empty() {
        write_html(
            ctx,
            &format!(
                "<div class=\"ui-section__head\" style=\"margin-top:48px\"><h2>Articles ({})</h2></div><div class=\"ui-post-grid\">",
                matched_posts.len()
            ),
        );
        for row in &matched_posts {
            let card = render_post_card(ctx, row)?;
            write_html(ctx, &card);
        }
        write_html(ctx, "</div>");
    }

    write_html(ctx, "</div></section></main>\n");
    Ok(())
}

fn not_found<C: ThemeContext>(ctx: &mut C, _args: &PhpArray) -> Result<(), ThemeError> {
    tags::get_header(ctx, None, &PhpArray::new())?;
    let home = site_home(ctx, "/")?;
    let beats_url = site_home(ctx, "/beats/")?;
    write_html(
        ctx,
        &format!(
            r##"<main id="primary" class="site-main">
<section class="ui-section ui-404">
  <div class="ui-container ui-404__inner">
    <span class="ui-eyebrow">404 &middot; Track Not Found</span>
    <h1>That page is off the grid.</h1>
    <p class="ui-muted">The beat or page you requested could not be found.</p>
    <div class="ui-404__actions">
      <a class="ui-btn ui-btn--primary" href="{beats_url}" data-ui-nav="1">Browse Beats</a>
      <a class="ui-btn ui-btn--ghost" href="{home}" data-ui-nav="1">Return Home</a>
    </div>
  </div>
</section>
</main>
"##,
            beats_url = e_url(&beats_url),
            home = e_url(&home),
        ),
    );
    tags::get_footer(ctx, None, &PhpArray::new())?;
    Ok(())
}

// ============================================================================
// Reusable UI Partials
// ============================================================================

fn render_catalog_section(
    config: &StoreConfig,
    all_beats: &[BeatRecord],
    filtered: &[BeatRecord],
    params: &FilterParams,
    action_url: &str,
    show_heading: bool,
) -> String {
    let genres = catalog::unique_genres(all_beats);
    let moods = catalog::unique_moods(all_beats);

    let mut genre_opts = String::from("<option value=\"\">All Genres</option>");
    for g in &genres {
        let sel = if params.genre.eq_ignore_ascii_case(g) {
            " selected"
        } else {
            ""
        };
        genre_opts.push_str(&format!(
            "<option value=\"{v}\"{sel}>{l}</option>",
            v = e_attr(g),
            l = e_html(g),
        ));
    }

    let mut mood_opts = String::from("<option value=\"\">All Moods</option>");
    for m in &moods {
        let sel = if params.mood.eq_ignore_ascii_case(m) {
            " selected"
        } else {
            ""
        };
        mood_opts.push_str(&format!(
            "<option value=\"{v}\"{sel}>{l}</option>",
            v = e_attr(m),
            l = e_html(m),
        ));
    }

    let cur_bpm = match (params.bpm_min, params.bpm_max) {
        (Some(lo), Some(hi)) => format!("{lo}-{hi}"),
        _ => String::new(),
    };
    let bpm_ranges = [
        ("", "Any BPM"),
        ("60-95", "Slow (60–95 BPM)"),
        ("96-129", "Mid (96–129 BPM)"),
        ("130-160", "Fast (130–160 BPM)"),
        ("161-220", "Double-Time (161+ BPM)"),
    ];
    let mut bpm_opts = String::new();
    for (val, lbl) in bpm_ranges {
        let sel = if cur_bpm == val { " selected" } else { "" };
        bpm_opts.push_str(&format!("<option value=\"{val}\"{sel}>{lbl}</option>"));
    }

    let mut rows_html = String::new();
    if filtered.is_empty() {
        rows_html.push_str(
            "<div class=\"ui-empty\">No beats matched the current filters. Try clearing your filter selection.</div>",
        );
    } else {
        for beat in filtered {
            rows_html.push_str(&render_track_row(beat));
        }
    }

    let heading_html = if show_heading {
        format!(
            r##"<div class="ui-section__head">
  <div>
    <span class="ui-eyebrow">Instant Stream &amp; License</span>
    <h2>{label} Catalog</h2>
  </div>
  <span class="ui-count-pill" data-ui-visible-count>{count} Tracks</span>
</div>"##,
            label = e_html(&config.catalog_label),
            count = filtered.len(),
        )
    } else {
        String::new()
    };

    format!(
        r##"<section id="catalog" class="ui-section ui-section--catalog">
  <div class="ui-container">
    {heading_html}
    <form class="ui-filter-bar" action="{action_url}" method="get" data-ui-filter-form>
      <div class="ui-filter-bar__search">
        {search_icon}
        <input type="search" name="q" value="{query}" placeholder="Filter beats instantly..." data-ui-filter-q>
      </div>
      <select name="genre" aria-label="Filter by genre" data-ui-filter-genre>{genre_opts}</select>
      <select name="mood" aria-label="Filter by mood" data-ui-filter-mood>{mood_opts}</select>
      <select name="bpm" aria-label="Filter by BPM" data-ui-filter-bpm>{bpm_opts}</select>
      <button type="button" class="ui-btn ui-btn--ghost ui-filter-reset" data-ui-filter-reset>Reset</button>
    </form>

    <div class="ui-tracklist__header" aria-hidden="true">
      <span>Track</span>
      <span>Mood / Genre</span>
      <span>BPM</span>
      <span>Key</span>
      <span>Time</span>
      <span class="ui-align-right">License</span>
    </div>
    <div class="ui-tracklist" data-ui-tracklist>
      {rows_html}
    </div>
  </div>
</section>
"##,
        heading_html = heading_html,
        action_url = e_url(action_url),
        search_icon = icons::SEARCH_ICON_SVG,
        query = e_attr(&params.query),
        genre_opts = genre_opts,
        mood_opts = mood_opts,
        bpm_opts = bpm_opts,
        rows_html = rows_html,
    )
}

fn render_beat_card(beat: &BeatRecord) -> String {
    format!(
        r##"<article class="ui-beat-card" data-beat-id="{id}">
  <div class="ui-beat-card__media">
    <img src="{art}" alt="{title}" loading="lazy" width="320" height="320">
    <button type="button" class="ui-beat-card__play" data-ui-play-id="{id}" aria-label="Play {title}">
      <span class="ui-state-play">{play_circle}</span>
      <span class="ui-state-eq">{eq}</span>
    </button>
    <span class="ui-beat-card__bpm">{bpm} BPM</span>
  </div>
  <div class="ui-beat-card__body">
    <div class="ui-beat-card__meta">{genre} &middot; {key}</div>
    <h3 class="ui-beat-card__title"><a href="{url}" data-ui-nav="1">{title}</a></h3>
    <div class="ui-beat-card__foot">
      <span class="ui-beat-card__producer">{producer}</span>
      <button type="button" class="ui-btn ui-btn--primary ui-btn--sm" data-ui-buy-id="{id}">
        {cart} <span>{price}</span>
      </button>
    </div>
  </div>
</article>
"##,
        id = beat.id,
        art = e_url(&beat.art),
        title = e_html(&beat.title),
        play_circle = icons::PLAY_CIRCLE_SVG,
        eq = icons::EQUALIZER_SVG,
        bpm = if beat.bpm.is_empty() { "—" } else { &beat.bpm },
        genre = e_html(if beat.genre.is_empty() {
            "Instrumental"
        } else {
            &beat.genre
        }),
        key = e_html(if beat.key.is_empty() { "—" } else { &beat.key }),
        url = e_url(&beat.url),
        producer = e_html(&beat.producer),
        cart = icons::CART_ICON_SVG,
        price = e_html(&beat.min_price),
    )
}

fn render_track_row(beat: &BeatRecord) -> String {
    let free_icon = if beat.free_download {
        format!(
            r##"<button type="button" class="ui-row-icon" data-ui-free-id="{id}" title="Free tagged download" aria-label="Free download {title}">{dl}</button>"##,
            id = beat.id,
            title = e_attr(&beat.title),
            dl = icons::DOWNLOAD_ICON_SVG,
        )
    } else {
        String::new()
    };

    let tags_html = [beat.genre.as_str(), beat.mood.as_str()]
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .map(|t| format!("<span class=\"ui-tag\">{}</span>", e_html(t)))
        .collect::<Vec<_>>()
        .join("");

    format!(
        r##"<div class="ui-track-row" data-beat-id="{id}" data-genre="{genre_attr}" data-mood="{mood_attr}" data-bpm="{bpm_num}" data-search="{search_attr}">
  <div class="ui-track-row__main">
    <button type="button" class="ui-track-row__thumb" data-ui-play-id="{id}" aria-label="Play {title_attr}">
      <img src="{art}" alt="" width="48" height="48" loading="lazy">
      <span class="ui-track-row__overlay ui-state-play">{play}</span>
      <span class="ui-track-row__overlay ui-state-eq">{eq}</span>
    </button>
    <div class="ui-track-row__titles">
      <a class="ui-track-row__title" href="{url}" data-ui-nav="1">{title}</a>
      <span class="ui-track-row__producer">{producer}</span>
    </div>
  </div>
  <div class="ui-track-row__tags">{tags_html}</div>
  <div class="ui-track-row__cell ui-track-row__bpm">{bpm}</div>
  <div class="ui-track-row__cell ui-track-row__key">{key}</div>
  <div class="ui-track-row__cell ui-track-row__dur">{duration}</div>
  <div class="ui-track-row__actions">
    {free_icon}
    <button type="button" class="ui-row-icon" data-ui-share-url="{url}" data-ui-share-title="{title_attr}" title="Copy beat link" aria-label="Share {title_attr}">{share}</button>
    <button type="button" class="ui-btn ui-btn--primary ui-btn--sm" data-ui-buy-id="{id}">
      {cart} <span>{price}</span>
    </button>
  </div>
</div>
"##,
        id = beat.id,
        genre_attr = e_attr(&beat.genre.to_ascii_lowercase()),
        mood_attr = e_attr(&beat.mood.to_ascii_lowercase()),
        bpm_num = beat.bpm_num,
        search_attr = e_attr(
            &format!(
                "{} {} {} {} {} {}",
                beat.title, beat.genre, beat.mood, beat.key, beat.bpm, beat.producer
            )
            .to_ascii_lowercase()
        ),
        title_attr = e_attr(&beat.title),
        art = e_url(&beat.art),
        play = icons::PLAY_ICON_SVG,
        eq = icons::EQUALIZER_SVG,
        url = e_url(&beat.url),
        title = e_html(&beat.title),
        producer = e_html(&beat.producer),
        tags_html = tags_html,
        bpm = if beat.bpm.is_empty() {
            "—".into()
        } else {
            e_html(&beat.bpm)
        },
        key = if beat.key.is_empty() {
            "—".into()
        } else {
            e_html(&beat.key)
        },
        duration = e_html(&beat.duration),
        free_icon = free_icon,
        share = icons::SHARE_ICON_SVG,
        cart = icons::CART_ICON_SVG,
        price = e_html(&beat.min_price),
    )
}

fn render_pricing_section(config: &StoreConfig, pricing_bg: &str) -> String {
    let offers = catalog::default_offers(config, "", "", "", "");
    let mut cols = String::new();
    for offer in &offers {
        let items: String = offer
            .lines
            .iter()
            .map(|l| format!("<li>{} <span>{}</span></li>", icons::CHECK_ICON_SVG, e_html(l)))
            .collect();
        cols.push_str(&format!(
            r##"<div class="pricing-tables__column ui-pricing-col">
  <div class="ui-pricing-col__head">
    <h3>{name}</h3>
    <div class="ui-pricing-col__price">{amount}</div>
    <p class="ui-pricing-col__files">{files}</p>
  </div>
  <ul class="ui-check-list">{items}</ul>
  <a class="ui-btn ui-btn--primary ui-btn--full" href="#catalog">Choose a Beat</a>
</div>
"##,
            name = e_html(&offer.name),
            amount = e_html(&offer.amount),
            files = e_html(&offer.files),
            items = items,
        ));
    }

    format!(
        r##"<section class="ui-section ui-section--pricing" style="background-image:url('{pricing_bg}')">
  <div class="ui-section--pricing__scrim"></div>
  <div class="ui-container ui-section--pricing__inner">
    <div class="ui-section__head ui-section__head--center">
      <span class="ui-eyebrow">Transparent Terms</span>
      <h2>Licensing Info</h2>
      <p>Instant untagged downloads with commercial streaming and monetization rights.</p>
    </div>
    <div class="ui-pricing-grid">{cols}</div>
  </div>
</section>
"##,
        pricing_bg = e_url(pricing_bg),
        cols = cols,
    )
}

fn render_post_card<C: ThemeContext>(
    ctx: &mut C,
    row: &wprs_theme::Row,
) -> Result<String, ThemeError> {
    let title = s(&post::field(row, "post_title"));
    let url = s(&post::get_permalink_of(ctx, row)?);
    let date_raw = s(&post::field(row, "post_date"));
    let date = date_raw.split(' ').next().unwrap_or(&date_raw).to_owned();
    let raw_excerpt = s(&post::field(row, "post_excerpt"));
    let snippet_src = if raw_excerpt.trim().is_empty() {
        s(&post::field(row, "post_content"))
    } else {
        raw_excerpt
    };
    let clean_excerpt = strip_tags_excerpt(&snippet_src, 140);

    Ok(format!(
        r##"<article class="ui-post-card">
  <div class="ui-post-card__date">{date}</div>
  <h3 class="ui-post-card__title"><a href="{url}" data-ui-nav="1">{title}</a></h3>
  <p class="ui-post-card__excerpt">{excerpt}</p>
  <a class="ui-link" href="{url}" data-ui-nav="1">Read Article &rarr;</a>
</article>
"##,
        date = e_html(&date),
        url = e_url(&url),
        title = e_html(&title),
        excerpt = e_html(&clean_excerpt),
    ))
}

fn strip_tags_excerpt(input: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    let normalized = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.chars().count() <= max_chars {
        normalized
    } else {
        let cut: String = normalized.chars().take(max_chars).collect();
        format!("{}...", cut.trim_end())
    }
}

#[allow(dead_code)]
fn bpm_range_label(beats: &[BeatRecord]) -> String {
    let mut min_bpm = u32::MAX;
    let mut max_bpm = 0;
    for b in beats {
        if b.bpm_num > 0 {
            min_bpm = min_bpm.min(b.bpm_num);
            max_bpm = max_bpm.max(b.bpm_num);
        }
    }
    if min_bpm <= max_bpm && max_bpm > 0 {
        format!("{min_bpm}–{max_bpm}")
    } else {
        "80–160".into()
    }
}
