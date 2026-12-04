//! Native Rust ecommerce engine for BeatStore on WPRS:
//! - SQLite/SQL server-side cart table keyed by `HttpOnly` 256-bit session cookie
//! - Authoritative server-side price hydration from `wp_posts` + `_beatstore_*` postmeta
//! - Order ledger (`wp_beatstore_orders`) with exclusive-rights locking
//! - Real Stripe Checkout + webhook + verify endpoints
//! - Real PayPal Orders v2 create + capture endpoints
//! - Verified `/order-complete/` receipt view

pub mod paypal;
pub mod stripe;

use crate::BeatStoreContext;
use crate::model::{
    META_SOLD_EXCLUSIVE, StoreSettings, format_cents, html_fallback, load_settings, read_beat_meta,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};
use std::time::{SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;
use wprs_feeds::Response;
use wprs_http_client::HttpContext;
use wprs_query::{QueryContext, Row};

pub const CART_COOKIE_NAME: &str = "beatstore_cart_sid";

/// Incoming HTTP request slice passed from the WPRS runtime to BeatStore commerce routes.
pub struct CommerceRequest<'a> {
    pub method: &'a str,
    pub body: &'a [u8],
    pub headers: &'a [(String, Vec<u8>)],
    pub cookies: &'a [(Vec<u8>, Vec<u8>)],
}

impl<'a> CommerceRequest<'a> {
    pub fn header(&self, name: &str) -> Option<&'a [u8]> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_slice())
    }

    pub fn cookie(&self, name: &str) -> Option<&'a [u8]> {
        self.cookies
            .iter()
            .find(|(k, _)| k.as_slice() == name.as_bytes())
            .map(|(_, v)| v.as_slice())
    }
}

/// Combined trait bound satisfied by `wprs_runtime::Ctx`.
pub trait CommerceContext: BeatStoreContext + HttpContext {}
impl<T: BeatStoreContext + HttpContext> CommerceContext for T {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredCartEntry {
    pub beat_id: i64,
    pub offer_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CartItemSnapshot {
    pub key: String,
    pub beat_id: i64,
    pub title: String,
    pub art: String,
    pub audio_url: String,
    pub offer_id: String,
    pub offer_name: String,
    pub files: String,
    pub price_cents: i64,
    pub amount: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderRecord {
    pub id: i64,
    pub order_number: String,
    pub access_token: String,
    pub session_id: String,
    pub buyer_name: String,
    pub buyer_email: String,
    pub gateway: String,
    pub status: String,
    pub currency: String,
    pub total_cents: i64,
    pub provider_session_id: String,
    pub provider_payment_id: String,
    pub items_json: String,
    pub created_at: i64,
    pub paid_at: i64,
}

#[derive(Debug, Deserialize)]
struct CartItemInput {
    beat_id: i64,
    offer_id: String,
}

#[derive(Debug, Deserialize)]
struct CheckoutInput {
    buyer_name: String,
    buyer_email: String,
}

#[derive(Debug, Deserialize)]
struct StripeVerifyInput {
    order_number: String,
    token: String,
    session_id: String,
}

#[derive(Debug, Deserialize)]
struct PayPalCaptureInput {
    order_number: String,
    token: String,
    paypal_order_id: String,
}

// ============================================================================
// Database Schema & Helpers
// ============================================================================

pub fn ensure_commerce_tables<C: QueryContext>(cx: &mut C) -> Result<(), String> {
    let p = cx.table_prefix();
    // WPRS rewrites CREATE TABLE and strips PRIMARY KEY / UNIQUE. Cart code must
    // therefore treat session_id as a logical key and replace rows via DELETE+INSERT.
    let carts_sql = format!(
        "CREATE TABLE IF NOT EXISTS {p}beatstore_carts (\
            session_id TEXT NOT NULL,\
            items_json TEXT NOT NULL,\
            updated_at INTEGER NOT NULL\
        )"
    );
    cx.query_execute(&carts_sql)
        .map_err(|_| "Failed to initialize beatstore_carts table.".to_owned())?;

    // Collapse legacy duplicate cart rows left by INSERT OR REPLACE without a PK.
    let _ = cx.query_execute(&format!(
        "DELETE FROM {p}beatstore_carts WHERE rowid NOT IN (\
            SELECT MAX(rowid) FROM {p}beatstore_carts GROUP BY session_id\
         )"
    ));

    let orders_sql = format!(
        "CREATE TABLE IF NOT EXISTS {p}beatstore_orders (\
            id INTEGER PRIMARY KEY AUTOINCREMENT,\
            order_number TEXT NOT NULL UNIQUE,\
            access_token TEXT NOT NULL,\
            session_id TEXT NOT NULL,\
            buyer_name TEXT NOT NULL,\
            buyer_email TEXT NOT NULL,\
            gateway TEXT NOT NULL,\
            status TEXT NOT NULL,\
            currency TEXT NOT NULL,\
            total_cents INTEGER NOT NULL,\
            provider_session_id TEXT NOT NULL,\
            provider_payment_id TEXT NOT NULL,\
            items_json TEXT NOT NULL,\
            created_at INTEGER NOT NULL,\
            paid_at INTEGER NOT NULL\
        )"
    );
    cx.query_execute(&orders_sql)
        .map_err(|_| "Failed to initialize beatstore_orders table.".to_owned())?;
    Ok(())
}

pub fn list_recent_orders<C: QueryContext>(cx: &mut C, limit: usize) -> Vec<OrderRecord> {
    if ensure_commerce_tables(cx).is_err() {
        return Vec::new();
    }
    let p = cx.table_prefix();
    let sql = format!(
        "SELECT id, order_number, access_token, session_id, buyer_name, buyer_email, \
                gateway, status, currency, total_cents, provider_session_id, \
                provider_payment_id, items_json, created_at, paid_at \
         FROM {p}beatstore_orders ORDER BY id DESC LIMIT {limit}"
    );
    match cx.query_rows(&sql) {
        Ok(rows) => rows.iter().map(row_to_order).collect(),
        Err(_) => Vec::new(),
    }
}

fn find_order_by_number<C: QueryContext>(cx: &mut C, order_number: &str) -> Option<OrderRecord> {
    let clean = sanitize_identifier(order_number)?;
    let p = cx.table_prefix();
    let sql = format!(
        "SELECT id, order_number, access_token, session_id, buyer_name, buyer_email, \
                gateway, status, currency, total_cents, provider_session_id, \
                provider_payment_id, items_json, created_at, paid_at \
         FROM {p}beatstore_orders WHERE order_number = '{clean}' LIMIT 1"
    );
    cx.query_rows(&sql).ok()?.first().map(row_to_order)
}

fn find_order_by_provider_session<C: QueryContext>(
    cx: &mut C,
    provider_session_id: &str,
) -> Option<OrderRecord> {
    let clean = sql_escape_literal(provider_session_id);
    let p = cx.table_prefix();
    let sql = format!(
        "SELECT id, order_number, access_token, session_id, buyer_name, buyer_email, \
                gateway, status, currency, total_cents, provider_session_id, \
                provider_payment_id, items_json, created_at, paid_at \
         FROM {p}beatstore_orders WHERE provider_session_id = '{clean}' LIMIT 1"
    );
    cx.query_rows(&sql).ok()?.first().map(row_to_order)
}

// ============================================================================
// HTTP Router (`/wp-json/beatstore/v1/*` and `/order-complete`)
// ============================================================================

pub fn serve_http<C: CommerceContext>(
    cx: &mut C,
    path: &str,
    query: &str,
    req: &CommerceRequest<'_>,
) -> Result<Option<Response>, String> {
    let trimmed = path.trim_end_matches('/');

    if trimmed == "/order-complete" {
        return Ok(Some(handle_order_complete_page(cx, query)));
    }

    let Some(sub) = trimmed.strip_prefix("/wp-json/beatstore/v1") else {
        return Ok(None);
    };

    if let Err(err) = ensure_commerce_tables(cx) {
        return Ok(Some(json_response(
            500,
            &json!({ "ok": false, "error": err }),
            None,
        )));
    }

    let method = req.method.to_ascii_uppercase();
    let resp = match (method.as_str(), sub) {
        ("GET", "/cart") => handle_get_cart(cx, req),
        ("DELETE", "/cart") => handle_clear_cart(cx, req),
        ("POST", "/cart/items") => handle_add_cart_item(cx, req),
        ("DELETE", "/cart/items") => handle_remove_cart_item(cx, req, query),
        ("POST", "/checkout/stripe") => handle_checkout_stripe(cx, req),
        ("POST", "/checkout/stripe/verify") => handle_stripe_verify(cx, req),
        ("POST", "/webhooks/stripe") => handle_stripe_webhook(cx, req),
        ("POST", "/checkout/paypal") => handle_checkout_paypal(cx, req),
        ("POST", "/checkout/paypal/capture") => handle_paypal_capture(cx, req),
        ("POST", "/checkout/test") => handle_checkout_test(cx, req),
        ("GET", s) if s.starts_with("/orders/") => {
            let num = s.trim_start_matches("/orders/");
            handle_get_order(cx, num, query)
        }
        _ => json_response(
            404,
            &json!({ "ok": false, "error": "Unknown BeatStore commerce route." }),
            None,
        ),
    };

    Ok(Some(resp))
}

// ============================================================================
// Server-Side Cart Endpoints
// ============================================================================

fn handle_get_cart<C: CommerceContext>(cx: &mut C, req: &CommerceRequest<'_>) -> Response {
    let (sid, is_new) = resolve_cart_session(req);
    let entries = load_cart_entries(cx, &sid);
    let settings = load_settings(cx);
    let (items, total_cents) = hydrate_cart_items(cx, &entries, &settings);
    let cookie = if is_new { Some(cart_cookie_header(&sid)) } else { None };
    cart_json_response(200, &items, total_cents, &settings, cookie)
}

fn handle_add_cart_item<C: CommerceContext>(cx: &mut C, req: &CommerceRequest<'_>) -> Response {
    let input: CartItemInput = match serde_json::from_slice(req.body) {
        Ok(v) => v,
        Err(_) => {
            return json_response(
                400,
                &json!({ "ok": false, "error": "Invalid JSON body. Expected beat_id and offer_id." }),
                None,
            );
        }
    };

    if !matches!(
        input.offer_id.as_str(),
        "mp3" | "wav" | "stems" | "exclusive"
    ) {
        return json_response(
            400,
            &json!({ "ok": false, "error": "Invalid license offer_id." }),
            None,
        );
    }

    let meta = read_beat_meta(cx, input.beat_id);
    if !meta.is_beat {
        return json_response(
            404,
            &json!({ "ok": false, "error": "Beat not found." }),
            None,
        );
    }
    if meta.sold_exclusive {
        return json_response(
            409,
            &json!({ "ok": false, "error": "Exclusive rights for this beat have already been sold." }),
            None,
        );
    }

    let (sid, _is_new) = resolve_cart_session(req);
    let mut entries = load_cart_entries(cx, &sid);
    // Keep one license tier per beat_id (upgrading/switching replaces the prior tier)
    entries.retain(|e| e.beat_id != input.beat_id);
    entries.push(StoredCartEntry {
        beat_id: input.beat_id,
        offer_id: input.offer_id,
    });

    if let Err(err) = save_cart_entries(cx, &sid, &entries) {
        return json_response(500, &json!({ "ok": false, "error": err }), None);
    }

    let settings = load_settings(cx);
    let (items, total_cents) = hydrate_cart_items(cx, &entries, &settings);
    cart_json_response(200, &items, total_cents, &settings, Some(cart_cookie_header(&sid)))
}

fn handle_remove_cart_item<C: CommerceContext>(
    cx: &mut C,
    req: &CommerceRequest<'_>,
    query: &str,
) -> Response {
    let mut beat_id = query_param(query, "beat_id").and_then(|v| v.parse::<i64>().ok());
    if beat_id.is_none()
        && let Ok(v) = serde_json::from_slice::<JsonValue>(req.body)
    {
        beat_id = v.get("beat_id").and_then(JsonValue::as_i64);
    }

    let Some(bid) = beat_id else {
        return json_response(
            400,
            &json!({ "ok": false, "error": "Missing beat_id parameter." }),
            None,
        );
    };

    let (sid, is_new) = resolve_cart_session(req);
    if is_new {
        // Do not mint an empty session and pretend a remove succeeded.
        return json_response(
            409,
            &json!({ "ok": false, "error": "No cart session cookie. Refresh and try again." }),
            Some(cart_cookie_header(&sid)),
        );
    }

    let mut entries = load_cart_entries(cx, &sid);
    entries.retain(|e| e.beat_id != bid);
    if let Err(err) = save_cart_entries(cx, &sid, &entries) {
        return json_response(500, &json!({ "ok": false, "error": err }), None);
    }

    let settings = load_settings(cx);
    let (items, total_cents) = hydrate_cart_items(cx, &entries, &settings);
    cart_json_response(
        200,
        &items,
        total_cents,
        &settings,
        Some(cart_cookie_header(&sid)),
    )
}

fn handle_clear_cart<C: CommerceContext>(cx: &mut C, req: &CommerceRequest<'_>) -> Response {
    let (sid, _) = resolve_cart_session(req);
    if let Err(err) = clear_cart_session(cx, &sid) {
        return json_response(500, &json!({ "ok": false, "error": err }), None);
    }
    let settings = load_settings(cx);
    cart_json_response(200, &[], 0, &settings, Some(cart_cookie_header(&sid)))
}

// ============================================================================
// Checkout Endpoints (Stripe, PayPal, and Server Test Checkout)
// ============================================================================

fn prepare_pending_order<C: CommerceContext>(
    cx: &mut C,
    req: &CommerceRequest<'_>,
    gateway: &str,
) -> Result<(StoreSettings, OrderRecord, Vec<CartItemSnapshot>), Response> {
    let input: CheckoutInput = match serde_json::from_slice(req.body) {
        Ok(v) => v,
        Err(_) => {
            return Err(json_response(
                400,
                &json!({ "ok": false, "error": "Enter your legal name and delivery email." }),
                None,
            ));
        }
    };

    let buyer_name = input.buyer_name.trim().to_owned();
    let buyer_email = input.buyer_email.trim().to_owned();
    if buyer_name.is_empty() || !buyer_email.contains('@') {
        return Err(json_response(
            400,
            &json!({ "ok": false, "error": "Enter a valid artist name and email address." }),
            None,
        ));
    }

    let (sid, _) = resolve_cart_session(req);
    let entries = load_cart_entries(cx, &sid);
    if entries.is_empty() {
        return Err(json_response(
            400,
            &json!({ "ok": false, "error": "Your server cart is empty." }),
            None,
        ));
    }

    // Re-verify none of the beats were sold exclusively while sitting in the cart
    for entry in &entries {
        let meta = read_beat_meta(cx, entry.beat_id);
        if !meta.is_beat || meta.sold_exclusive {
            return Err(json_response(
                409,
                &json!({ "ok": false, "error": "One of the beats in your cart is no longer available." }),
                None,
            ));
        }
    }

    let settings = load_settings(cx);
    let (items, total_cents) = hydrate_cart_items(cx, &entries, &settings);
    if items.is_empty() || total_cents <= 0 {
        return Err(json_response(
            400,
            &json!({ "ok": false, "error": "Unable to price the items in your cart." }),
            None,
        ));
    }

    let now = unix_now();
    let order_number = format!("BS-{}-{}", now % 100_000, random_hex(3).to_ascii_uppercase());
    let access_token = random_hex(24);
    let items_json = serde_json::to_string(&items).unwrap_or_else(|_| "[]".into());
    let currency = settings.effective_currency();

    let p = cx.table_prefix();
    let insert_sql = format!(
        "INSERT INTO {p}beatstore_orders (\
            order_number, access_token, session_id, buyer_name, buyer_email, \
            gateway, status, currency, total_cents, provider_session_id, \
            provider_payment_id, items_json, created_at, paid_at\
         ) VALUES (\
            '{order_num}', '{tok}', '{sid}', '{bname}', '{bemail}', \
            '{gw}', 'pending', '{curr}', {total_cents}, '', \
            '', '{items_esc}', {now}, 0\
         )",
        order_num = sql_escape_literal(&order_number),
        tok = sql_escape_literal(&access_token),
        sid = sql_escape_literal(&sid),
        bname = sql_escape_literal(&buyer_name),
        bemail = sql_escape_literal(&buyer_email),
        gw = sql_escape_literal(gateway),
        curr = sql_escape_literal(&currency),
        items_esc = sql_escape_literal(&items_json),
    );
    cx.query_execute(&insert_sql).map_err(|_| {
        json_response(
            500,
            &json!({ "ok": false, "error": "Failed to record pending order." }),
            None,
        )
    })?;

    let order = OrderRecord {
        id: 0,
        order_number,
        access_token,
        session_id: sid,
        buyer_name,
        buyer_email,
        gateway: gateway.to_owned(),
        status: "pending".into(),
        currency,
        total_cents,
        provider_session_id: String::new(),
        provider_payment_id: String::new(),
        items_json,
        created_at: now,
        paid_at: 0,
    };

    Ok((settings, order, items))
}

fn handle_checkout_stripe<C: CommerceContext>(cx: &mut C, req: &CommerceRequest<'_>) -> Response {
    let (settings, order, items) = match prepare_pending_order(cx, req, "stripe") {
        Ok(v) => v,
        Err(resp) => return resp,
    };

    if !settings.stripe_ready() {
        return json_response(
            400,
            &json!({
                "ok": false,
                "error": "Stripe is not configured. Add your Stripe secret key in BeatStore Admin or set BEATSTORE_STRIPE_SECRET_KEY."
            }),
            None,
        );
    }

    let site_url = cx.host_site_url();
    match stripe::create_checkout_session(cx, &settings, &order, &items, &site_url) {
        Ok(res) => {
            let _ = update_order_provider_session(cx, &order.order_number, &res.session_id);
            json_response(
                200,
                &json!({
                    "ok": true,
                    "gateway": "stripe",
                    "order_number": order.order_number,
                    "session_id": res.session_id,
                    "redirect_url": res.checkout_url,
                }),
                None,
            )
        }
        Err(err) => {
            let _ = mark_order_status(cx, &order.order_number, "failed");
            json_response(502, &json!({ "ok": false, "error": err }), None)
        }
    }
}

fn handle_stripe_verify<C: CommerceContext>(cx: &mut C, req: &CommerceRequest<'_>) -> Response {
    let input: StripeVerifyInput = match serde_json::from_slice(req.body) {
        Ok(v) => v,
        Err(_) => {
            return json_response(
                400,
                &json!({ "ok": false, "error": "Missing order_number, token, or session_id." }),
                None,
            );
        }
    };

    let Some(order) = find_order_by_number(cx, &input.order_number) else {
        return json_response(404, &json!({ "ok": false, "error": "Order not found." }), None);
    };
    if !tokens_equal(&order.access_token, &input.token) {
        return json_response(403, &json!({ "ok": false, "error": "Invalid order access token." }), None);
    }
    if order.status == "paid" {
        return order_json_response(&order);
    }

    let settings = load_settings(cx);
    match stripe::retrieve_checkout_session(cx, &settings, &input.session_id) {
        Ok(ver) if ver.paid && ver.client_reference_id == order.order_number => {
            let paid = finalize_paid_order(cx, &order, &ver.payment_intent);
            order_json_response(&paid)
        }
        Ok(_) => json_response(
            402,
            &json!({ "ok": false, "error": "Stripe session is not marked paid yet." }),
            None,
        ),
        Err(err) => json_response(502, &json!({ "ok": false, "error": err }), None),
    }
}

fn handle_stripe_webhook<C: CommerceContext>(cx: &mut C, req: &CommerceRequest<'_>) -> Response {
    let settings = load_settings(cx);
    let secret = settings.effective_stripe_webhook_secret();
    let sig_header = req
        .header("stripe-signature")
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_default();

    let payload = req.body.to_vec();
    if let Err(err) = stripe::verify_webhook_signature(&payload, &sig_header, &secret) {
        return json_response(400, &json!({ "ok": false, "error": err }), None);
    }

    let event: JsonValue = match serde_json::from_slice(&payload) {
        Ok(v) => v,
        Err(_) => {
            return json_response(
                400,
                &json!({ "ok": false, "error": "Invalid webhook JSON payload." }),
                None,
            );
        }
    };

    let event_type = event.get("type").and_then(JsonValue::as_str).unwrap_or("");
    if event_type == "checkout.session.completed"
        || event_type == "checkout.session.async_payment_succeeded"
    {
        let obj = event.pointer("/data/object");
        let paid = obj
            .and_then(|o| o.get("payment_status"))
            .and_then(JsonValue::as_str)
            == Some("paid");
        let session_id = obj
            .and_then(|o| o.get("id"))
            .and_then(JsonValue::as_str)
            .unwrap_or("");
        let order_number = obj
            .and_then(|o| o.get("client_reference_id"))
            .and_then(JsonValue::as_str)
            .or_else(|| {
                obj.and_then(|o| o.pointer("/metadata/order_number"))
                    .and_then(JsonValue::as_str)
            })
            .unwrap_or("");
        let payment_intent = obj
            .and_then(|o| o.get("payment_intent"))
            .and_then(JsonValue::as_str)
            .unwrap_or(session_id);

        if paid {
            let found = find_order_by_number(cx, order_number)
                .or_else(|| find_order_by_provider_session(cx, session_id));
            if let Some(order) = found {
                let _ = finalize_paid_order(cx, &order, payment_intent);
            }
        }
    }

    json_response(200, &json!({ "received": true }), None)
}

fn handle_checkout_paypal<C: CommerceContext>(cx: &mut C, req: &CommerceRequest<'_>) -> Response {
    let (settings, order, items) = match prepare_pending_order(cx, req, "paypal") {
        Ok(v) => v,
        Err(resp) => return resp,
    };

    if !settings.paypal_ready() {
        return json_response(
            400,
            &json!({
                "ok": false,
                "error": "PayPal is not configured. Add your PayPal client ID and secret in BeatStore Admin or environment variables."
            }),
            None,
        );
    }

    let site_url = cx.host_site_url();
    match paypal::create_order(cx, &settings, &order, &items, &site_url) {
        Ok(res) => {
            let _ = update_order_provider_session(cx, &order.order_number, &res.paypal_order_id);
            json_response(
                200,
                &json!({
                    "ok": true,
                    "gateway": "paypal",
                    "order_number": order.order_number,
                    "paypal_order_id": res.paypal_order_id,
                    "redirect_url": res.approve_url,
                }),
                None,
            )
        }
        Err(err) => {
            let _ = mark_order_status(cx, &order.order_number, "failed");
            json_response(502, &json!({ "ok": false, "error": err }), None)
        }
    }
}

fn handle_paypal_capture<C: CommerceContext>(cx: &mut C, req: &CommerceRequest<'_>) -> Response {
    let input: PayPalCaptureInput = match serde_json::from_slice(req.body) {
        Ok(v) => v,
        Err(_) => {
            return json_response(
                400,
                &json!({ "ok": false, "error": "Missing order_number, token, or paypal_order_id." }),
                None,
            );
        }
    };

    let Some(order) = find_order_by_number(cx, &input.order_number) else {
        return json_response(404, &json!({ "ok": false, "error": "Order not found." }), None);
    };
    if !tokens_equal(&order.access_token, &input.token) {
        return json_response(403, &json!({ "ok": false, "error": "Invalid order access token." }), None);
    }
    if order.status == "paid" {
        return order_json_response(&order);
    }
    if !order.provider_session_id.is_empty() && order.provider_session_id != input.paypal_order_id {
        return json_response(
            400,
            &json!({ "ok": false, "error": "PayPal order ID does not match this order." }),
            None,
        );
    }

    let settings = load_settings(cx);
    match paypal::capture_order(cx, &settings, &input.paypal_order_id) {
        Ok(cap) if cap.completed => {
            let paid = finalize_paid_order(cx, &order, &cap.capture_id);
            order_json_response(&paid)
        }
        Ok(_) => json_response(
            402,
            &json!({ "ok": false, "error": "PayPal payment was not completed." }),
            None,
        ),
        Err(err) => json_response(502, &json!({ "ok": false, "error": err }), None),
    }
}

fn handle_checkout_test<C: CommerceContext>(cx: &mut C, req: &CommerceRequest<'_>) -> Response {
    let (settings, order, _items) = match prepare_pending_order(cx, req, "test") {
        Ok(v) => v,
        Err(resp) => return resp,
    };

    if !settings.test_checkout_enabled {
        return json_response(
            403,
            &json!({ "ok": false, "error": "Server test checkout is disabled in BeatStore Admin." }),
            None,
        );
    }

    let payment_ref = format!("test_pay_{}", random_hex(6));
    let paid = finalize_paid_order(cx, &order, &payment_ref);
    let site = cx.host_site_url();
    let base = site.trim_end_matches('/');
    let redirect_url = format!(
        "{base}/order-complete/?order={}&token={}&gateway=test",
        paid.order_number, paid.access_token
    );

    json_response(
        200,
        &json!({
            "ok": true,
            "gateway": "test",
            "order_number": paid.order_number,
            "redirect_url": redirect_url,
        }),
        None,
    )
}

fn handle_get_order<C: CommerceContext>(
    cx: &mut C,
    order_number: &str,
    query: &str,
) -> Response {
    let token = query_param(query, "token").unwrap_or_default();
    let Some(order) = find_order_by_number(cx, order_number) else {
        return json_response(404, &json!({ "ok": false, "error": "Order not found." }), None);
    };
    if !tokens_equal(&order.access_token, &token) {
        return json_response(403, &json!({ "ok": false, "error": "Invalid order access token." }), None);
    }
    order_json_response(&order)
}

// ============================================================================
// Order Receipt Page (`/order-complete/`)
// ============================================================================

fn handle_order_complete_page<C: CommerceContext>(cx: &mut C, query: &str) -> Response {
    let _ = ensure_commerce_tables(cx);
    let order_number = query_param(query, "order").unwrap_or_default();
    let token = query_param(query, "token").unwrap_or_default();
    let gateway = query_param(query, "gateway").unwrap_or_default();
    let stripe_sid = query_param(query, "session_id").unwrap_or_default();
    // PayPal appends `&token=<PAYPAL_ORDER_ID>&PayerID=...` to return_url; our own
    // query param `token` comes first, so grab the second `token` param if present.
    let paypal_oid = query_param_last(query, "token")
        .filter(|v| v != &token)
        .or_else(|| query_param(query, "paypal_order_id"));

    let settings = load_settings(cx);
    let site_url = cx.host_site_url();
    let base = site_url.trim_end_matches('/');
    let accent = &settings.accent_color;

    let mut verify_notice = String::new();
    let mut resolved_order = find_order_by_number(cx, &order_number)
        .filter(|o| tokens_equal(&o.access_token, &token));

    if let Some(ref order) = resolved_order
        && order.status != "paid"
    {
        if gateway == "stripe" && !stripe_sid.is_empty() {
            match stripe::retrieve_checkout_session(cx, &settings, &stripe_sid) {
                Ok(ver) if ver.paid && ver.client_reference_id == order.order_number => {
                    resolved_order = Some(finalize_paid_order(cx, order, &ver.payment_intent));
                }
                Ok(_) => {
                    verify_notice =
                        "Payment is still processing at Stripe. Refresh this page in a few seconds."
                            .into();
                }
                Err(e) => verify_notice = e,
            }
        } else if gateway == "paypal" {
            let pp_id = paypal_oid
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&order.provider_session_id);
            if !pp_id.is_empty() {
                match paypal::capture_order(cx, &settings, pp_id) {
                    Ok(cap) if cap.completed => {
                        resolved_order = Some(finalize_paid_order(cx, order, &cap.capture_id));
                    }
                    Ok(_) => {
                        verify_notice =
                            "PayPal has not completed capture for this order yet.".into();
                    }
                    Err(e) => verify_notice = e,
                }
            }
        }
    }

    let body_html = if let Some(order) = resolved_order {
        let items: Vec<CartItemSnapshot> =
            serde_json::from_str(&order.items_json).unwrap_or_default();
        let status_badge = if order.status == "paid" {
            "<span class=\"badge badge--paid\">Paid &amp; Verified</span>"
        } else {
            "<span class=\"badge badge--pending\">Pending Verification</span>"
        };
        let notice_html = if verify_notice.is_empty() {
            String::new()
        } else {
            format!(
                "<p class=\"notice\">{}</p>",
                html_fallback(&verify_notice)
            )
        };
        let mut rows = String::new();
        for item in &items {
            let dl_btn = if order.status == "paid" && !item.audio_url.is_empty() {
                format!(
                    "<a class=\"btn btn--sm\" href=\"{}\" download>Download File</a>",
                    html_fallback(&item.audio_url)
                )
            } else {
                String::new()
            };
            rows.push_str(&format!(
                "<div class=\"item\">\
                    <div><strong>{}</strong><div class=\"muted\">{} &middot; {}</div></div>\
                    <div class=\"item__right\"><strong>{}</strong> {}</div>\
                 </div>",
                html_fallback(&item.title),
                html_fallback(&item.offer_name),
                html_fallback(&item.files),
                html_fallback(&item.amount),
                dl_btn,
            ));
        }

        format!(
            r##"<div class="card">
  <div class="card__top">
    <div>
      <div class="eyebrow">Order Confirmation &middot; {producer}</div>
      <h1>Order {num}</h1>
      <p class="muted">Licensed to <strong>{buyer}</strong> ({email}) &middot; Gateway: {gw}</p>
    </div>
    {status_badge}
  </div>
  {notice_html}
  <div class="items">{rows}</div>
  <div class="total">
    <span>Server-Verified Total ({curr})</span>
    <strong>{total}</strong>
  </div>
  <div class="actions">
    <a class="btn" href="{base}/beats/">Back to Beat Catalog</a>
    <a class="btn btn--ghost" href="{base}/">Return Home</a>
  </div>
</div>"##,
            producer = html_fallback(&settings.producer_name),
            num = html_fallback(&order.order_number),
            buyer = html_fallback(&order.buyer_name),
            email = html_fallback(&order.buyer_email),
            gw = html_fallback(&order.gateway.to_ascii_uppercase()),
            status_badge = status_badge,
            notice_html = notice_html,
            rows = rows,
            curr = html_fallback(&order.currency),
            total = html_fallback(&format_cents(order.total_cents, &order.currency)),
            base = html_fallback(base),
        )
    } else {
        format!(
            r##"<div class="card">
  <div class="eyebrow">Order Lookup</div>
  <h1>Order Not Found</h1>
  <p class="muted">We could not verify that order number and access token.</p>
  <div class="actions">
    <a class="btn" href="{base}/beats/">Browse Beats</a>
  </div>
</div>"##,
            base = html_fallback(base),
        )
    };

    let page = format!(
        r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Order Confirmation — {producer}</title>
<style>
  :root {{ --accent: {accent}; }}
  * {{ box-sizing: border-box; }}
  body {{ margin:0; font-family: "IBM Plex Sans", -apple-system, BlinkMacSystemFont, sans-serif; background:#12151a; color:#1d1e20; min-height:100vh; display:flex; align-items:center; justify-content:center; padding:24px; }}
  .card {{ width:min(680px, 100%); background:#fff; border-radius:16px; padding:32px; box-shadow:0 24px 60px rgba(0,0,0,0.45); }}
  .card__top {{ display:flex; justify-content:space-between; align-items:flex-start; gap:16px; margin-bottom:20px; }}
  .eyebrow {{ font-size:11px; font-weight:700; letter-spacing:0.12em; text-transform:uppercase; color:#0b9d85; margin-bottom:6px; }}
  h1 {{ margin:0 0 6px; font-size:26px; }}
  .muted {{ color:#5d626b; font-size:14px; margin:0; }}
  .badge {{ font-size:12px; font-weight:700; padding:6px 12px; border-radius:999px; white-space:nowrap; }}
  .badge--paid {{ background:rgba(16,221,187,0.18); color:#076e5d; }}
  .badge--pending {{ background:#fef3c7; color:#92400e; }}
  .notice {{ background:#fff7ed; border:1px solid #fdba74; color:#9a3412; padding:12px 14px; border-radius:8px; font-size:14px; }}
  .items {{ border-top:1px solid #e5e7eb; border-bottom:1px solid #e5e7eb; margin:20px 0; }}
  .item {{ display:flex; justify-content:space-between; align-items:center; gap:16px; padding:14px 0; border-bottom:1px solid #f3f4f6; }}
  .item:last-child {{ border-bottom:0; }}
  .item__right {{ display:flex; align-items:center; gap:12px; }}
  .total {{ display:flex; justify-content:space-between; align-items:center; font-size:18px; margin-bottom:24px; }}
  .actions {{ display:flex; gap:10px; flex-wrap:wrap; }}
  .btn {{ display:inline-flex; align-items:center; justify-content:center; padding:11px 18px; border-radius:8px; background:var(--accent); color:#141414; font-weight:700; text-decoration:none; font-size:14px; }}
  .btn--sm {{ padding:7px 12px; font-size:12px; }}
  .btn--ghost {{ background:#f3f4f6; color:#1d1e20; }}
</style>
</head>
<body>
{body_html}
</body>
</html>"##,
        producer = html_fallback(&settings.producer_name),
        accent = html_fallback(accent),
        body_html = body_html,
    );

    Response {
        status: 200,
        headers: vec![
            ("Content-Type".into(), "text/html; charset=UTF-8".into()),
            (
                "Cache-Control".into(),
                "no-cache, must-revalidate, max-age=0, no-store, private".into(),
            ),
        ],
        body: page.into_bytes(),
    }
}

// ============================================================================
// Order Finalization & Cart Hydration Internals
// ============================================================================

fn finalize_paid_order<C: CommerceContext>(
    cx: &mut C,
    order: &OrderRecord,
    payment_id: &str,
) -> OrderRecord {
    let now = unix_now();
    let p = cx.table_prefix();
    let num = sql_escape_literal(&order.order_number);
    let pay = sql_escape_literal(payment_id);
    let _ = cx.query_execute(&format!(
        "UPDATE {p}beatstore_orders \
         SET status = 'paid', provider_payment_id = '{pay}', paid_at = {now} \
         WHERE order_number = '{num}'"
    ));

    // Lock exclusive beats so they cannot be purchased twice
    let items: Vec<CartItemSnapshot> = serde_json::from_str(&order.items_json).unwrap_or_default();
    for item in &items {
        if item.offer_id == "exclusive" {
            let _ = cx.host_update_post_meta(item.beat_id, META_SOLD_EXCLUSIVE, "1");
        }
    }

    // Clear buyer's server-side cart
    if !order.session_id.is_empty() {
        let _ = clear_cart_session(cx, &order.session_id);
    }

    let mut updated = order.clone();
    updated.status = "paid".into();
    updated.provider_payment_id = payment_id.to_owned();
    updated.paid_at = now;
    updated
}

fn update_order_provider_session<C: QueryContext>(
    cx: &mut C,
    order_number: &str,
    provider_session_id: &str,
) -> Result<(), String> {
    let p = cx.table_prefix();
    let num = sql_escape_literal(order_number);
    let sid = sql_escape_literal(provider_session_id);
    cx.query_execute(&format!(
        "UPDATE {p}beatstore_orders SET provider_session_id = '{sid}' WHERE order_number = '{num}'"
    ))
    .map_err(|_| "Failed to update order session ID.".to_owned())?;
    Ok(())
}

fn mark_order_status<C: QueryContext>(
    cx: &mut C,
    order_number: &str,
    status: &str,
) -> Result<(), String> {
    let p = cx.table_prefix();
    let num = sql_escape_literal(order_number);
    let st = sql_escape_literal(status);
    cx.query_execute(&format!(
        "UPDATE {p}beatstore_orders SET status = '{st}' WHERE order_number = '{num}'"
    ))
    .map_err(|_| "Failed to update order status.".to_owned())?;
    Ok(())
}

fn hydrate_cart_items<C: BeatStoreContext>(
    cx: &mut C,
    entries: &[StoredCartEntry],
    settings: &StoreSettings,
) -> (Vec<CartItemSnapshot>, i64) {
    let site_url = cx.host_site_url();
    let default_art = format!(
        "{}/wp-content/themes/uithemebeatstore-rs/assets/images/default-cover-art.png",
        site_url.trim_end_matches('/')
    );
    let currency = settings.effective_currency();
    let mut items = Vec::new();
    let mut total_cents: i64 = 0;

    for entry in entries {
        let meta = read_beat_meta(cx, entry.beat_id);
        if !meta.is_beat || meta.sold_exclusive {
            continue;
        }
        let Some(summary) = cx.host_post_summary(entry.beat_id) else {
            continue;
        };
        if summary.status != "publish" {
            continue;
        }
        let offers = meta.offers(settings);
        let Some(offer) = offers.into_iter().find(|o| o.id == entry.offer_id) else {
            continue;
        };

        let art = if meta.cover_url.trim().is_empty() {
            default_art.clone()
        } else {
            meta.cover_url.clone()
        };

        let download_url = meta.delivery_url_for_offer(&offer.id);
        total_cents += offer.price_cents;
        items.push(CartItemSnapshot {
            key: format!("{}:{}", entry.beat_id, offer.id),
            beat_id: entry.beat_id,
            title: summary.title,
            art,
            audio_url: download_url,
            offer_id: offer.id,
            offer_name: offer.name,
            files: offer.files,
            price_cents: offer.price_cents,
            amount: format_cents(offer.price_cents, &currency),
        });
    }

    (items, total_cents)
}

fn resolve_cart_session(req: &CommerceRequest<'_>) -> (String, bool) {
    if let Some(raw) = req.cookie(CART_COOKIE_NAME) {
        let s = String::from_utf8_lossy(raw);
        let clean = s.trim();
        if clean.len() == 64 && clean.bytes().all(|b| b.is_ascii_hexdigit()) {
            return (clean.to_owned(), false);
        }
    }
    (random_hex(32), true)
}

fn cart_cookie_header(session_id: &str) -> String {
    format!(
        "{CART_COOKIE_NAME}={session_id}; Path=/; Max-Age=2592000; HttpOnly; SameSite=Lax"
    )
}

fn load_cart_entries<C: QueryContext>(cx: &mut C, session_id: &str) -> Vec<StoredCartEntry> {
    let sid = sql_escape_literal(session_id);
    let p = cx.table_prefix();
    // Prefer the newest row when legacy duplicates still exist.
    let sql = format!(
        "SELECT items_json FROM {p}beatstore_carts \
         WHERE session_id = '{sid}' \
         ORDER BY updated_at DESC, rowid DESC \
         LIMIT 1"
    );
    let Ok(rows) = cx.query_rows(&sql) else {
        return Vec::new();
    };
    let Some(first) = rows.first() else {
        return Vec::new();
    };
    let raw = row_str(first, "items_json");
    serde_json::from_str(&raw).unwrap_or_default()
}

fn save_cart_entries<C: QueryContext>(
    cx: &mut C,
    session_id: &str,
    entries: &[StoredCartEntry],
) -> Result<(), String> {
    let sid = sql_escape_literal(session_id);
    let json_str = serde_json::to_string(entries).map_err(|e| e.to_string())?;
    let escaped = sql_escape_literal(&json_str);
    let now = unix_now();
    let p = cx.table_prefix();
    // WPRS strips PRIMARY KEY, so INSERT OR REPLACE cannot upsert. Replace explicitly.
    cx.query_execute(&format!(
        "DELETE FROM {p}beatstore_carts WHERE session_id = '{sid}'"
    ))
    .map_err(|_| "Failed to save server cart.".to_owned())?;
    cx.query_execute(&format!(
        "INSERT INTO {p}beatstore_carts (session_id, items_json, updated_at) \
         VALUES ('{sid}', '{escaped}', {now})"
    ))
    .map_err(|_| "Failed to save server cart.".to_owned())?;
    Ok(())
}

fn clear_cart_session<C: QueryContext>(cx: &mut C, session_id: &str) -> Result<(), String> {
    let sid = sql_escape_literal(session_id);
    let p = cx.table_prefix();
    cx.query_execute(&format!(
        "DELETE FROM {p}beatstore_carts WHERE session_id = '{sid}'"
    ))
    .map_err(|_| "Failed to clear server cart.".to_owned())?;
    Ok(())
}

fn cart_json_response(
    status: u16,
    items: &[CartItemSnapshot],
    total_cents: i64,
    settings: &StoreSettings,
    set_cookie: Option<String>,
) -> Response {
    let currency = settings.effective_currency();
    let payload = json!({
        "ok": true,
        "server_cart": true,
        "currency": currency,
        "count": items.len(),
        "items": items,
        "total_cents": total_cents,
        "total": format_cents(total_cents, &currency),
        "gateways": {
            "stripe": settings.stripe_ready(),
            "paypal": settings.paypal_ready(),
            "paypal_mode": settings.effective_paypal_mode(),
            "test": settings.test_checkout_enabled,
        }
    });
    json_response(status, &payload, set_cookie)
}

fn order_json_response(order: &OrderRecord) -> Response {
    let items: Vec<CartItemSnapshot> = serde_json::from_str(&order.items_json).unwrap_or_default();
    let payload = json!({
        "ok": true,
        "order": {
            "order_number": order.order_number,
            "buyer_name": order.buyer_name,
            "buyer_email": order.buyer_email,
            "gateway": order.gateway,
            "status": order.status,
            "currency": order.currency,
            "total_cents": order.total_cents,
            "total": format_cents(order.total_cents, &order.currency),
            "provider_payment_id": order.provider_payment_id,
            "created_at": order.created_at,
            "paid_at": order.paid_at,
            "items": items,
        }
    });
    json_response(200, &payload, None)
}

fn json_response(status: u16, body: &JsonValue, set_cookie: Option<String>) -> Response {
    let mut headers = vec![
        ("Content-Type".into(), "application/json; charset=UTF-8".into()),
        (
            "Cache-Control".into(),
            "no-cache, must-revalidate, max-age=0, no-store, private".into(),
        ),
    ];
    if let Some(cookie) = set_cookie {
        headers.push(("Set-Cookie".into(), cookie));
    }
    Response {
        status,
        headers,
        body: serde_json::to_vec(body).unwrap_or_else(|_| b"{}".to_vec()),
    }
}

fn row_to_order(row: &Row) -> OrderRecord {
    OrderRecord {
        id: row_i64(row, "id"),
        order_number: row_str(row, "order_number"),
        access_token: row_str(row, "access_token"),
        session_id: row_str(row, "session_id"),
        buyer_name: row_str(row, "buyer_name"),
        buyer_email: row_str(row, "buyer_email"),
        gateway: row_str(row, "gateway"),
        status: row_str(row, "status"),
        currency: row_str(row, "currency"),
        total_cents: row_i64(row, "total_cents"),
        provider_session_id: row_str(row, "provider_session_id"),
        provider_payment_id: row_str(row, "provider_payment_id"),
        items_json: row_str(row, "items_json"),
        created_at: row_i64(row, "created_at"),
        paid_at: row_i64(row, "paid_at"),
    }
}

fn row_str(row: &Row, col: &str) -> String {
    row.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(col))
        .and_then(|(_, v)| v.as_ref())
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_default()
}

fn row_i64(row: &Row, col: &str) -> i64 {
    row_str(row, col).trim().parse::<i64>().unwrap_or(0)
}

fn query_param(query: &str, name: &str) -> Option<String> {
    form_urlencoded::parse(query.as_bytes())
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}

fn query_param_last(query: &str, name: &str) -> Option<String> {
    form_urlencoded::parse(query.as_bytes())
        .filter(|(k, _)| k == name)
        .last()
        .map(|(_, v)| v.into_owned())
}

fn sanitize_identifier(s: &str) -> Option<String> {
    let trimmed = s.trim();
    if !trimmed.is_empty()
        && trimmed.len() <= 64
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        Some(trimmed.to_owned())
    } else {
        None
    }
}

fn sql_escape_literal(s: &str) -> String {
    s.replace('\'', "''")
}

fn tokens_equal(a: &str, b: &str) -> bool {
    !a.is_empty() && a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

fn random_hex(num_bytes: usize) -> String {
    let mut buf = vec![0u8; num_bytes];
    let _ = getrandom::fill(&mut buf);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(num_bytes * 2);
    for b in buf {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
