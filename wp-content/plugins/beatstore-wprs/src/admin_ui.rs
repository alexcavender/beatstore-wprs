//! Top-level `wp-admin` screens for BeatStore WPRS.
//!
//! WPRS plugin admin pages are always top-level menu items (no submenu parent).
//! Tracks, Orders, and Settings each get their own sidebar entry.

use crate::BeatStoreContext;
use crate::commerce::{self, CartItemSnapshot};
use crate::model::{
    StoreSettings, format_cents, load_settings, read_beat_meta, safe_attr, safe_html, safe_url,
    sanitize_hex_color, save_settings,
};
use std::sync::Arc;
use wprs_sdk::{
    AdminPageMeta, AdminPageRegistration, AdminPageRequest, AdminPageResponse, register_admin_page,
};

pub const SETTINGS_PAGE_SLUG: &str = "beatstore-wprs";
pub const TRACKS_PAGE_SLUG: &str = "beatstore-wprs-tracks";
pub const ORDERS_PAGE_SLUG: &str = "beatstore-wprs-orders";

/// Kept for older links / docs that still name the settings slug.
pub const ADMIN_PAGE_SLUG: &str = SETTINGS_PAGE_SLUG;

const SETTINGS_NONCE_ACTION: &str = "beatstore_wprs_save_settings";

pub fn register_admin<C: BeatStoreContext + 'static>(cx: &mut C) {
    register_admin_page(
        cx,
        AdminPageRegistration {
            meta: AdminPageMeta {
                slug: TRACKS_PAGE_SLUG.into(),
                page_title: "Tracks".into(),
                menu_title: "Tracks".into(),
                capability: "manage_options".into(),
                icon: "dashicons-playlist-audio".into(),
                position: 25,
            },
            handler: Arc::new(|cx: &mut C, req: &AdminPageRequest| handle_tracks_page(cx, req)),
        },
    );

    register_admin_page(
        cx,
        AdminPageRegistration {
            meta: AdminPageMeta {
                slug: ORDERS_PAGE_SLUG.into(),
                page_title: "Orders".into(),
                menu_title: "Orders".into(),
                capability: "manage_options".into(),
                icon: "dashicons-cart".into(),
                position: 26,
            },
            handler: Arc::new(|cx: &mut C, req: &AdminPageRequest| handle_orders_page(cx, req)),
        },
    );

    register_admin_page(
        cx,
        AdminPageRegistration {
            meta: AdminPageMeta {
                slug: SETTINGS_PAGE_SLUG.into(),
                page_title: "BeatStore Settings".into(),
                menu_title: "BeatStore".into(),
                capability: "manage_options".into(),
                icon: "dashicons-admin-generic".into(),
                position: 27,
            },
            handler: Arc::new(|cx: &mut C, req: &AdminPageRequest| handle_settings_page(cx, req)),
        },
    );
}

fn deny_if_needed<C: BeatStoreContext>(cx: &mut C) -> Option<AdminPageResponse> {
    if cx.host_current_user_can("manage_options") {
        None
    } else {
        Some(AdminPageResponse::Error {
            status: 403,
            message: "You do not have permission to manage BeatStore.".into(),
        })
    }
}

fn handle_tracks_page<C: BeatStoreContext>(
    cx: &mut C,
    _req: &AdminPageRequest,
) -> AdminPageResponse {
    if let Some(err) = deny_if_needed(cx) {
        return err;
    }
    AdminPageResponse::Html(render_tracks_page(cx))
}

fn handle_orders_page<C: BeatStoreContext>(
    cx: &mut C,
    _req: &AdminPageRequest,
) -> AdminPageResponse {
    if let Some(err) = deny_if_needed(cx) {
        return err;
    }
    AdminPageResponse::Html(render_orders_page(cx))
}

fn handle_settings_page<C: BeatStoreContext>(
    cx: &mut C,
    req: &AdminPageRequest,
) -> AdminPageResponse {
    if let Some(err) = deny_if_needed(cx) {
        return err;
    }
    if req.is_post() {
        return handle_settings_post(cx, req);
    }
    let notice = match req.get_str("notice").as_deref() {
        Some("saved") => Some(("success", "Store and payment settings saved.")),
        Some("nonce") => Some(("error", "Security check failed. Submit the form again.")),
        _ => None,
    };
    AdminPageResponse::Html(render_settings_page(cx, notice))
}

fn handle_settings_post<C: BeatStoreContext>(
    cx: &mut C,
    req: &AdminPageRequest,
) -> AdminPageResponse {
    let nonce = req
        .post_str("beatstore_wprs_settings_nonce")
        .unwrap_or_default();
    if !cx.host_verify_nonce(&nonce, SETTINGS_NONCE_ACTION) {
        let dest = cx.host_admin_url(&format!("admin.php?page={SETTINGS_PAGE_SLUG}&notice=nonce"));
        return AdminPageResponse::Redirect(dest);
    }

    let prev = load_settings(cx);
    let defaults = StoreSettings::default();
    let get = |k: &str, fallback: &str| {
        let v = req.post_str(k).unwrap_or_default();
        let t = v.trim();
        if t.is_empty() {
            fallback.to_owned()
        } else {
            t.to_owned()
        }
    };
    let get_opt = |k: &str| crate::model::sanitize_api_credential(&req.post_str(k).unwrap_or_default());
    let keep_secret = |k: &str, existing: &str| {
        let t = crate::model::sanitize_api_credential(&req.post_str(k).unwrap_or_default());
        if t.is_empty() {
            existing.to_owned()
        } else if t == "__CLEAR__" {
            String::new()
        } else {
            t
        }
    };
    let is_checked = |k: &str| req.post_str(k).is_some_and(|v| v == "1");

    let player_display = match req.post_str("player_display").as_deref() {
        Some("visualizer") => "visualizer".into(),
        _ => "waveform".into(),
    };
    let paypal_mode = match req.post_str("paypal_mode").as_deref() {
        Some("live") => "live".into(),
        _ => "sandbox".into(),
    };
    let popular_tier = req
        .post_str("popular_tier")
        .and_then(|s| s.trim().parse::<usize>().ok())
        .filter(|&n| (1..=4).contains(&n))
        .unwrap_or(2);
    let currency = get("currency", &defaults.currency).to_ascii_uppercase();

    let settings = StoreSettings {
        producer_name: get("producer_name", &defaults.producer_name),
        accent_color: sanitize_hex_color(
            &req.post_str("accent_color").unwrap_or_default(),
            &defaults.accent_color,
        ),
        player_display,
        catalog_label: get("catalog_label", &defaults.catalog_label),
        hero_headline: get("hero_headline", &defaults.hero_headline),
        hero_text: get("hero_text", &defaults.hero_text),
        popular_tier,
        default_mp3_price: get("default_mp3_price", &defaults.default_mp3_price),
        default_wav_price: get("default_wav_price", &defaults.default_wav_price),
        default_stems_price: get("default_stems_price", &defaults.default_stems_price),
        default_exclusive_price: get("default_exclusive_price", &defaults.default_exclusive_price),
        currency,
        stripe_enabled: is_checked("stripe_enabled"),
        stripe_publishable_key: get_opt("stripe_publishable_key"),
        stripe_secret_key: keep_secret("stripe_secret_key", &prev.stripe_secret_key),
        stripe_webhook_secret: keep_secret("stripe_webhook_secret", &prev.stripe_webhook_secret),
        paypal_enabled: is_checked("paypal_enabled"),
        paypal_mode,
        paypal_client_id: get_opt("paypal_client_id"),
        paypal_client_secret: keep_secret("paypal_client_secret", &prev.paypal_client_secret),
        test_checkout_enabled: is_checked("test_checkout_enabled"),
    };

    let _ = save_settings(cx, &settings);
    let dest = cx.host_admin_url(&format!("admin.php?page={SETTINGS_PAGE_SLUG}&notice=saved"));
    AdminPageResponse::Redirect(dest)
}

fn nav_links<C: BeatStoreContext>(cx: &mut C, current: &str) -> String {
    let tracks_raw = cx.host_admin_url(&format!("admin.php?page={TRACKS_PAGE_SLUG}"));
    let orders_raw = cx.host_admin_url(&format!("admin.php?page={ORDERS_PAGE_SLUG}"));
    let settings_raw = cx.host_admin_url(&format!("admin.php?page={SETTINGS_PAGE_SLUG}"));
    let tracks = safe_url(cx, &tracks_raw);
    let orders = safe_url(cx, &orders_raw);
    let settings = safe_url(cx, &settings_raw);
    let link = |slug: &str, href: &str, label: &str| {
        if slug == current {
            format!(r#"<a class="button button-primary" href="{href}" aria-current="page">{label}</a>"#)
        } else {
            format!(r#"<a class="button" href="{href}">{label}</a>"#)
        }
    };
    format!(
        r#"<p class="beatstore-wprs-admin-nav" style="display:flex;flex-wrap:wrap;gap:8px;margin:12px 0 20px;">{}{}{}</p>"#,
        link(TRACKS_PAGE_SLUG, &tracks, "Tracks"),
        link(ORDERS_PAGE_SLUG, &orders, "Orders"),
        link(SETTINGS_PAGE_SLUG, &settings, "Settings"),
    )
}

fn render_tracks_page<C: BeatStoreContext>(cx: &mut C) -> String {
    let settings = load_settings(cx);
    let raw_new_post = cx.host_admin_url("post-new.php");
    let raw_site_url = cx.host_site_url();
    let new_post_url = safe_url(cx, &raw_new_post);
    let site_url = safe_url(cx, &raw_site_url);

    let mut out = String::with_capacity(12 * 1024);
    out.push_str(
        r#"<div class="wrap">
<h1>Tracks</h1>
<p>Beat catalog posts with BeatStore Track Options enabled. Edit a track to set preview audio, cover art, and license prices.</p>"#,
    );
    out.push_str(&nav_links(cx, TRACKS_PAGE_SLUG));
    out.push_str(&format!(
        r#"<p><a class="button button-primary" href="{new_post_url}">Add New Track</a> <a class="button" href="{site_url}" target="_blank" rel="noopener">Open Storefront</a></p>"#
    ));

    let posts = cx.host_list_posts(100);
    let mut rows_html = String::new();
    let mut beat_count = 0usize;
    for post in posts {
        if post.post_type != "post" {
            continue;
        }
        let meta = read_beat_meta(cx, post.id);
        if !meta.is_beat {
            continue;
        }
        beat_count += 1;
        let raw_edit_url = cx.host_admin_url(&format!("post.php?post={}&action=edit", post.id));
        let edit_url = safe_url(cx, &raw_edit_url);
        let view_url = safe_url(cx, &post.url);
        let title = safe_html(cx, &post.title);
        let genre = safe_html(cx, if meta.genre.is_empty() { "-" } else { &meta.genre });
        let mood = safe_html(cx, if meta.mood.is_empty() { "-" } else { &meta.mood });
        let bpm = safe_html(cx, if meta.bpm.is_empty() { "-" } else { &meta.bpm });
        let key = safe_html(
            cx,
            if meta.musical_key.is_empty() {
                "-"
            } else {
                &meta.musical_key
            },
        );
        let price = if meta.price_mp3.trim().is_empty() {
            &settings.default_mp3_price
        } else {
            &meta.price_mp3
        };
        let esc_price = safe_html(cx, price);
        let availability = if meta.sold_exclusive {
            "Sold Exclusive"
        } else {
            "Available"
        };

        rows_html.push_str(&format!(
            "<tr>\
             <td><strong><a href=\"{edit_url}\">{title}</a></strong> \
             <div class=\"row-actions\"><a href=\"{edit_url}\">Edit</a> | <a href=\"{view_url}\" target=\"_blank\" rel=\"noopener\">View</a></div></td>\
             <td>{genre}</td>\
             <td>{mood}</td>\
             <td>{bpm}</td>\
             <td>{key}</td>\
             <td>${esc_price}</td>\
             <td>{availability}</td>\
             </tr>"
        ));
    }

    if beat_count == 0 {
        out.push_str(
            "<p>No tracks exist in the catalog. Create a post and enable BeatStore Track Options.</p>",
        );
    } else {
        out.push_str(
            r#"<table class="widefat striped">
<thead><tr><th>Title</th><th>Genre</th><th>Mood</th><th>BPM</th><th>Key</th><th>From</th><th>Availability</th></tr></thead>
<tbody>"#,
        );
        out.push_str(&rows_html);
        out.push_str("</tbody></table>");
    }

    out.push_str("</div>");
    out
}

fn render_orders_page<C: BeatStoreContext>(cx: &mut C) -> String {
    let raw_site_url = cx.host_site_url();
    let mut out = String::with_capacity(12 * 1024);
    out.push_str(
        r#"<div class="wrap">
<h1>Orders</h1>
<p>Paid and test checkouts from Stripe, PayPal, and Server Test Checkout.</p>"#,
    );
    out.push_str(&nav_links(cx, ORDERS_PAGE_SLUG));

    let orders = commerce::list_recent_orders(cx, 50);
    if orders.is_empty() {
        out.push_str("<p>No orders exist yet. Orders from Stripe, PayPal, and Test Checkout appear in this table.</p>");
    } else {
        out.push_str(
            r#"<table class="widefat striped">
<thead><tr><th>Order</th><th>Buyer</th><th>Items</th><th>Gateway</th><th>Total</th><th>Status</th><th>Receipt</th></tr></thead>
<tbody>"#,
        );
        for order in &orders {
            let items: Vec<CartItemSnapshot> =
                serde_json::from_str(&order.items_json).unwrap_or_default();
            let item_list = items
                .iter()
                .map(|i| format!("{} ({})", i.title, i.offer_name))
                .collect::<Vec<_>>()
                .join(", ");
            let num = safe_html(cx, &order.order_number);
            let buyer = safe_html(cx, &format!("{} <{}>", order.buyer_name, order.buyer_email));
            let esc_items = safe_html(cx, &item_list);
            let gw = safe_html(cx, &order.gateway.to_ascii_uppercase());
            let total = safe_html(cx, &format_cents(order.total_cents, &order.currency));
            let st = safe_html(cx, &order.status);
            let receipt_raw = format!(
                "{}/order-complete/?order={}&token={}",
                raw_site_url.trim_end_matches('/'),
                order.order_number,
                order.access_token
            );
            let receipt_url = safe_url(cx, &receipt_raw);
            out.push_str(&format!(
                "<tr>\
                 <td><strong>{num}</strong></td>\
                 <td>{buyer}</td>\
                 <td>{esc_items}</td>\
                 <td>{gw}</td>\
                 <td><strong>{total}</strong></td>\
                 <td>{st}</td>\
                 <td><a href=\"{receipt_url}\" target=\"_blank\" rel=\"noopener\">View Receipt</a></td>\
                 </tr>"
            ));
        }
        out.push_str("</tbody></table>");
    }

    out.push_str("</div>");
    out
}

fn render_settings_page<C: BeatStoreContext>(cx: &mut C, notice: Option<(&str, &str)>) -> String {
    let settings = load_settings(cx);
    let nonce = cx.host_create_nonce(SETTINGS_NONCE_ACTION);
    let esc_nonce = safe_attr(cx, &nonce);
    let raw_form_action = cx.host_admin_url(&format!("admin.php?page={SETTINGS_PAGE_SLUG}"));
    let raw_site_url = cx.host_site_url();
    let form_action = safe_url(cx, &raw_form_action);
    let webhook_url = format!(
        "{}/wp-json/beatstore/v1/webhooks/stripe",
        raw_site_url.trim_end_matches('/')
    );
    let esc_webhook_url = safe_html(cx, &webhook_url);

    let mut out = String::with_capacity(16 * 1024);
    out.push_str(
        r#"<div class="wrap">
<h1>BeatStore Settings</h1>
<p>Payment gateways and storefront defaults for the WPRS beat store.</p>"#,
    );
    out.push_str(&nav_links(cx, SETTINGS_PAGE_SLUG));

    if let Some((kind, msg)) = notice {
        let cls = if kind == "error" {
            "notice notice-error is-dismissible"
        } else {
            "notice notice-success is-dismissible"
        };
        let esc_msg = safe_html(cx, msg);
        out.push_str(&format!("<div class=\"{cls}\"><p>{esc_msg}</p></div>"));
    }

    let producer_name = safe_attr(cx, &settings.producer_name);
    let accent_color = safe_attr(cx, &settings.accent_color);
    let catalog_label = safe_attr(cx, &settings.catalog_label);
    let hero_headline = safe_attr(cx, &settings.hero_headline);
    let hero_text = safe_html(cx, &settings.hero_text);
    let d_mp3 = safe_attr(cx, &settings.default_mp3_price);
    let d_wav = safe_attr(cx, &settings.default_wav_price);
    let d_stems = safe_attr(cx, &settings.default_stems_price);
    let d_excl = safe_attr(cx, &settings.default_exclusive_price);
    let currency = safe_attr(cx, &settings.effective_currency());
    let stripe_pk = safe_attr(cx, &settings.stripe_publishable_key);
    let paypal_cid = safe_attr(cx, &settings.paypal_client_id);

    let wave_sel = if settings.player_display != "visualizer" {
        " selected"
    } else {
        ""
    };
    let viz_sel = if settings.player_display == "visualizer" {
        " selected"
    } else {
        ""
    };
    let pp_sandbox = if settings.effective_paypal_mode() != "live" {
        " selected"
    } else {
        ""
    };
    let pp_live = if settings.effective_paypal_mode() == "live" {
        " selected"
    } else {
        ""
    };
    let stripe_chk = if settings.stripe_enabled { " checked" } else { "" };
    let paypal_chk = if settings.paypal_enabled { " checked" } else { "" };
    let test_chk = if settings.test_checkout_enabled {
        " checked"
    } else {
        ""
    };
    let stripe_secret_hint = if !settings.effective_stripe_secret().is_empty() {
        "A secret key is saved. Leave this field blank to keep it. Enter __CLEAR__ to remove it."
    } else {
        "Enter sk_test_... or sk_live_..., or set BEATSTORE_STRIPE_SECRET_KEY in the container."
    };
    let stripe_wh_hint = if !settings.effective_stripe_webhook_secret().is_empty() {
        "A webhook secret is saved. Leave this field blank to keep it."
    } else {
        "Enter whsec_... from Stripe, or set BEATSTORE_STRIPE_WEBHOOK_SECRET in the container."
    };
    let paypal_secret_hint = if !settings.effective_paypal_client_secret().is_empty() {
        "A client secret is saved. Leave this field blank to keep it."
    } else {
        "Enter your PayPal REST app secret, or set BEATSTORE_PAYPAL_CLIENT_SECRET in the container."
    };

    out.push_str(&format!(
        r#"<form method="post" action="{form_action}">
<input type="hidden" name="beatstore_wprs_settings_nonce" value="{esc_nonce}" />

<h2>Payment Gateways</h2>
<p>The server stores every cart in SQLite with an HttpOnly session cookie. The server calculates every checkout total from the database.</p>
<table class="form-table" role="presentation">
  <tr>
    <th scope="row"><label for="currency">Store Currency</label></th>
    <td><input id="currency" name="currency" type="text" class="small-text" value="{currency}" maxlength="3" />
    <p class="description">Use a 3-letter ISO code such as USD, EUR, or GBP.</p></td>
  </tr>
  <tr>
    <th scope="row">Stripe Checkout</th>
    <td>
      <label><input type="checkbox" name="stripe_enabled" value="1"{stripe_chk} /> Enable Stripe Checkout (cards, Apple Pay, Google Pay)</label>
      <p class="description">Webhook URL: <code>{esc_webhook_url}</code> (listen for <code>checkout.session.completed</code>).</p>
    </td>
  </tr>
  <tr>
    <th scope="row"><label for="stripe_publishable_key">Stripe Publishable Key</label></th>
    <td><input id="stripe_publishable_key" name="stripe_publishable_key" type="text" class="regular-text" value="{stripe_pk}" placeholder="pk_test_..." /></td>
  </tr>
  <tr>
    <th scope="row"><label for="stripe_secret_key">Stripe Secret Key</label></th>
    <td><input id="stripe_secret_key" name="stripe_secret_key" type="password" class="regular-text" value="" autocomplete="new-password" placeholder="sk_test_..." />
    <p class="description">{stripe_secret_hint}</p></td>
  </tr>
  <tr>
    <th scope="row"><label for="stripe_webhook_secret">Stripe Webhook Signing Secret</label></th>
    <td><input id="stripe_webhook_secret" name="stripe_webhook_secret" type="password" class="regular-text" value="" autocomplete="new-password" placeholder="whsec_..." />
    <p class="description">{stripe_wh_hint}</p></td>
  </tr>
  <tr>
    <th scope="row">PayPal Orders v2</th>
    <td><label><input type="checkbox" name="paypal_enabled" value="1"{paypal_chk} /> Enable PayPal Checkout</label></td>
  </tr>
  <tr>
    <th scope="row"><label for="paypal_mode">PayPal Environment</label></th>
    <td>
      <select id="paypal_mode" name="paypal_mode">
        <option value="sandbox"{pp_sandbox}>Sandbox (api-m.sandbox.paypal.com)</option>
        <option value="live"{pp_live}>Live (api-m.paypal.com)</option>
      </select>
    </td>
  </tr>
  <tr>
    <th scope="row"><label for="paypal_client_id">PayPal Client ID</label></th>
    <td><input id="paypal_client_id" name="paypal_client_id" type="text" class="regular-text" value="{paypal_cid}" /></td>
  </tr>
  <tr>
    <th scope="row"><label for="paypal_client_secret">PayPal Client Secret</label></th>
    <td><input id="paypal_client_secret" name="paypal_client_secret" type="password" class="regular-text" value="" autocomplete="new-password" />
    <p class="description">{paypal_secret_hint}</p></td>
  </tr>
  <tr>
    <th scope="row">Server Test Checkout</th>
    <td>
      <label><input type="checkbox" name="test_checkout_enabled" value="1"{test_chk} /> Allow server-side test orders without live payment keys</label>
      <p class="description">Turn off this option before you accept real buyers.</p>
    </td>
  </tr>
</table>

<h2>Storefront Settings</h2>
<table class="form-table" role="presentation">
  <tr>
    <th scope="row"><label for="producer_name">Producer or Store Name</label></th>
    <td><input id="producer_name" name="producer_name" type="text" class="regular-text" value="{producer_name}" /></td>
  </tr>
  <tr>
    <th scope="row"><label for="accent_color">Primary Accent Color</label></th>
    <td><input id="accent_color" name="accent_color" type="text" class="regular-text" value="{accent_color}" />
    <p class="description">Use a hex color such as #10DDBB.</p></td>
  </tr>
  <tr>
    <th scope="row"><label for="player_display">Footer Player Graphic</label></th>
    <td>
      <select id="player_display" name="player_display">
        <option value="waveform"{wave_sel}>Waveform (scrubbable audio peaks)</option>
        <option value="visualizer"{viz_sel}>Visualizer (live frequency bars)</option>
      </select>
    </td>
  </tr>
  <tr>
    <th scope="row"><label for="catalog_label">Catalog Plural Label</label></th>
    <td><input id="catalog_label" name="catalog_label" type="text" class="regular-text" value="{catalog_label}" /></td>
  </tr>
  <tr>
    <th scope="row"><label for="hero_headline">Home Banner Headline</label></th>
    <td><input id="hero_headline" name="hero_headline" type="text" class="large-text" value="{hero_headline}" /></td>
  </tr>
  <tr>
    <th scope="row"><label for="hero_text">Home Banner Subtext</label></th>
    <td><textarea id="hero_text" name="hero_text" rows="3" class="large-text">{hero_text}</textarea></td>
  </tr>
  <tr>
    <th scope="row"><label for="default_mp3_price">Default MP3 Lease Price</label></th>
    <td><input id="default_mp3_price" name="default_mp3_price" type="text" class="small-text" value="{d_mp3}" /></td>
  </tr>
  <tr>
    <th scope="row"><label for="default_wav_price">Default WAV Lease Price</label></th>
    <td><input id="default_wav_price" name="default_wav_price" type="text" class="small-text" value="{d_wav}" /></td>
  </tr>
  <tr>
    <th scope="row"><label for="default_stems_price">Default Trackout Stems Price</label></th>
    <td><input id="default_stems_price" name="default_stems_price" type="text" class="small-text" value="{d_stems}" /></td>
  </tr>
  <tr>
    <th scope="row"><label for="default_exclusive_price">Default Exclusive Price</label></th>
    <td><input id="default_exclusive_price" name="default_exclusive_price" type="text" class="small-text" value="{d_excl}" /></td>
  </tr>
  <tr>
    <th scope="row"><label for="popular_tier">Popular Pricing Column (1 to 4)</label></th>
    <td><input id="popular_tier" name="popular_tier" type="number" min="1" max="4" class="small-text" value="{popular}" /></td>
  </tr>
</table>
<p class="submit"><button type="submit" class="button button-primary">Save Settings</button></p>
</form>
</div>"#,
        popular = settings.popular_tier,
    ));

    out
}
