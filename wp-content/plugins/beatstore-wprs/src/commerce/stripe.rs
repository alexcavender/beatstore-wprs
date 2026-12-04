//! Real Stripe Checkout Sessions API + constant-time HMAC-SHA256 webhook verification.

use crate::commerce::{CartItemSnapshot, OrderRecord};
use crate::model::StoreSettings;
use hmac::{Hmac, Mac};
use serde_json::Value as JsonValue;
use sha2::Sha256;
use std::time::{SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;
use wprs_http_client::{HttpContext, RequestArgs, wp_remote_get, wp_remote_post};

type HmacSha256 = Hmac<Sha256>;

const STRIPE_API_BASE: &str = "https://api.stripe.com/v1";

#[derive(Debug, Clone)]
pub struct StripeCheckoutResult {
    pub session_id: String,
    pub checkout_url: String,
}

#[derive(Debug, Clone)]
pub struct StripeVerification {
    pub paid: bool,
    pub payment_intent: String,
    pub client_reference_id: String,
}

/// Create a real Stripe Checkout Session using authoritative server-computed prices.
pub fn create_checkout_session<C: HttpContext>(
    cx: &mut C,
    settings: &StoreSettings,
    order: &OrderRecord,
    items: &[CartItemSnapshot],
    site_url: &str,
) -> Result<StripeCheckoutResult, String> {
    let secret = settings.effective_stripe_secret();
    if secret.is_empty() {
        return Err("Stripe secret key is not configured.".into());
    }

    let base = site_url.trim_end_matches('/');
    let success_url = format!(
        "{base}/order-complete/?order={}&token={}&gateway=stripe&session_id={{CHECKOUT_SESSION_ID}}",
        order.order_number, order.access_token
    );
    let cancel_url = format!("{base}/beats/?checkout=canceled&order={}", order.order_number);
    let currency_lower = order.currency.to_ascii_lowercase();

    let mut form = form_urlencoded::Serializer::new(String::new());
    form.append_pair("mode", "payment");
    form.append_pair("success_url", &success_url);
    form.append_pair("cancel_url", &cancel_url);
    form.append_pair("client_reference_id", &order.order_number);
    if !order.buyer_email.trim().is_empty() {
        form.append_pair("customer_email", order.buyer_email.trim());
    }
    form.append_pair("metadata[order_number]", &order.order_number);
    form.append_pair("metadata[buyer_name]", &order.buyer_name);

    for (idx, item) in items.iter().enumerate() {
        let prefix = format!("line_items[{idx}]");
        let product_name = format!("{} — {}", item.title, item.offer_name);
        form.append_pair(&format!("{prefix}[price_data][currency]"), &currency_lower);
        form.append_pair(
            &format!("{prefix}[price_data][unit_amount]"),
            &item.price_cents.to_string(),
        );
        form.append_pair(
            &format!("{prefix}[price_data][product_data][name]"),
            &product_name,
        );
        form.append_pair(
            &format!("{prefix}[price_data][product_data][description]"),
            &item.files,
        );
        form.append_pair(&format!("{prefix}[quantity]"), "1");
    }

    let body = form.finish().into_bytes();
    let mut args = RequestArgs::default();
    args.timeout = Some(25.0);
    args.headers = vec![
        ("Authorization".into(), format!("Bearer {secret}")),
        (
            "Content-Type".into(),
            "application/x-www-form-urlencoded".into(),
        ),
        ("Idempotency-Key".into(), format!("bs-{}", order.order_number)),
    ];
    args.body = Some(body);

    let url = format!("{STRIPE_API_BASE}/checkout/sessions");
    let resp = wp_remote_post(cx, &url, args)
        .map_err(|e| format!("Stripe API request failed: {e}"))?;

    let json: JsonValue = serde_json::from_slice(&resp.body)
        .map_err(|_| format!("Stripe returned invalid JSON (HTTP {}).", resp.response.code))?;

    if resp.response.code < 200 || resp.response.code >= 300 {
        let msg = json
            .pointer("/error/message")
            .and_then(JsonValue::as_str)
            .unwrap_or("Stripe rejected the checkout session request.");
        return Err(format!("Stripe error ({}): {msg}", resp.response.code));
    }

    let session_id = json
        .get("id")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| "Stripe response missing session id.".to_owned())?
        .to_owned();
    let checkout_url = json
        .get("url")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| "Stripe response missing checkout url.".to_owned())?
        .to_owned();

    Ok(StripeCheckoutResult {
        session_id,
        checkout_url,
    })
}

/// Server-to-server Stripe Checkout Session verification (works locally without webhooks).
pub fn retrieve_checkout_session<C: HttpContext>(
    cx: &mut C,
    settings: &StoreSettings,
    session_id: &str,
) -> Result<StripeVerification, String> {
    let secret = settings.effective_stripe_secret();
    if secret.is_empty() {
        return Err("Stripe secret key is not configured.".into());
    }
    if !session_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        || !session_id.starts_with("cs_")
    {
        return Err("Invalid Stripe Checkout session identifier.".into());
    }

    let mut args = RequestArgs::default();
    args.timeout = Some(20.0);
    args.headers = vec![("Authorization".into(), format!("Bearer {secret}"))];

    let url = format!("{STRIPE_API_BASE}/checkout/sessions/{session_id}");
    let resp =
        wp_remote_get(cx, &url, args).map_err(|e| format!("Stripe verify request failed: {e}"))?;
    let json: JsonValue = serde_json::from_slice(&resp.body)
        .map_err(|_| format!("Stripe returned invalid JSON (HTTP {}).", resp.response.code))?;

    if resp.response.code < 200 || resp.response.code >= 300 {
        let msg = json
            .pointer("/error/message")
            .and_then(JsonValue::as_str)
            .unwrap_or("Unable to retrieve Stripe session.");
        return Err(format!("Stripe error ({}): {msg}", resp.response.code));
    }

    let payment_status = json
        .get("payment_status")
        .and_then(JsonValue::as_str)
        .unwrap_or("");
    let payment_intent = json
        .get("payment_intent")
        .and_then(JsonValue::as_str)
        .unwrap_or("")
        .to_owned();
    let client_reference_id = json
        .get("client_reference_id")
        .and_then(JsonValue::as_str)
        .or_else(|| {
            json.pointer("/metadata/order_number")
                .and_then(JsonValue::as_str)
        })
        .unwrap_or("")
        .to_owned();

    Ok(StripeVerification {
        paid: payment_status == "paid",
        payment_intent,
        client_reference_id,
    })
}

/// Verify `Stripe-Signature` header (`t=<ts>,v1=<hex>`) with constant-time comparison and 5-minute replay tolerance.
pub fn verify_webhook_signature(
    payload: &[u8],
    sig_header: &str,
    webhook_secret: &str,
) -> Result<(), String> {
    if webhook_secret.trim().is_empty() {
        return Err("Stripe webhook secret is not configured.".into());
    }

    let mut timestamp: Option<&str> = None;
    let mut signatures: Vec<&str> = Vec::new();

    for part in sig_header.split(',') {
        let part = part.trim();
        if let Some(t) = part.strip_prefix("t=") {
            timestamp = Some(t.trim());
        } else if let Some(v1) = part.strip_prefix("v1=") {
            signatures.push(v1.trim());
        }
    }

    let ts_str = timestamp.ok_or_else(|| "Missing Stripe-Signature timestamp.".to_owned())?;
    let ts: i64 = ts_str
        .parse()
        .map_err(|_| "Invalid Stripe-Signature timestamp.".to_owned())?;
    if signatures.is_empty() {
        return Err("Missing Stripe-Signature v1 digest.".into());
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    if (now - ts).abs() > 300 {
        return Err("Stripe webhook timestamp is outside the 5-minute tolerance window.".into());
    }

    let mut mac = HmacSha256::new_from_slice(webhook_secret.trim().as_bytes())
        .map_err(|_| "Invalid webhook secret key.".to_owned())?;
    mac.update(ts_str.as_bytes());
    mac.update(b".");
    mac.update(payload);
    let expected = mac.finalize().into_bytes();

    for sig_hex in signatures {
        if let Some(sig_bytes) = decode_hex(sig_hex)
            && sig_bytes.len() == expected.len()
            && bool::from(sig_bytes.ct_eq(expected.as_slice()))
        {
            return Ok(());
        }
    }

    Err("Stripe webhook signature verification failed.".into())
}

fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    let bytes = hex.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let hi = hex_nibble(pair[0])?;
        let lo = hex_nibble(pair[1])?;
        out.push((hi << 4) | lo);
    }
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
