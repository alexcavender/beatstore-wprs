//! Real PayPal REST Orders v2 integration (Sandbox + Live).

use crate::commerce::{CartItemSnapshot, OrderRecord};
use crate::model::{StoreSettings, format_cents_decimal};
use base64::Engine as _;
use serde_json::{Value as JsonValue, json};
use wprs_http_client::{HttpContext, RequestArgs, wp_remote_post};

#[derive(Debug, Clone)]
pub struct PayPalCreateResult {
    pub paypal_order_id: String,
    pub approve_url: String,
}

#[derive(Debug, Clone)]
pub struct PayPalCaptureResult {
    pub completed: bool,
    pub capture_id: String,
}

fn api_base(settings: &StoreSettings) -> &'static str {
    if settings.effective_paypal_mode() == "live" {
        "https://api-m.paypal.com"
    } else {
        "https://api-m.sandbox.paypal.com"
    }
}

fn truncate_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// PayPal soft descriptor: max 22 chars, mostly A–Z / 0–9 / spaces.
fn soft_descriptor(producer: &str) -> String {
    let mut out = String::new();
    for ch in producer.trim().chars() {
        if out.len() >= 18 {
            break;
        }
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_uppercase());
        } else if ch.is_whitespace() && out.chars().last().is_some_and(|c| c != ' ') {
            out.push(' ');
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        "BEATSTORE LIC".into()
    } else {
        format!("{trimmed} LIC")
    }
}

/// Order-level summary PayPal shows when line items are collapsed.
/// Example: `2 licenses: After Hours (MP3), Block Radio (WAV) · BS-123-ABC`
fn purchase_unit_summary(items: &[CartItemSnapshot], order_number: &str) -> String {
    let count = items.len();
    let label = if count == 1 { "license" } else { "licenses" };
    let list = items
        .iter()
        .map(|item| {
            let short_offer = item
                .offer_name
                .split_whitespace()
                .next()
                .unwrap_or(item.offer_id.as_str());
            format!("{} ({})", item.title.trim(), short_offer)
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("{count} {label}: {list} · {order_number}")
}

/// Split "Artist / Legal Name" into PayPal given_name + surname (max 140 chars each).
fn split_buyer_name(raw: &str) -> Option<(String, String)> {
    let cleaned = raw.split_whitespace().collect::<Vec<_>>();
    if cleaned.is_empty() {
        return None;
    }
    let given: String = cleaned[0].chars().take(140).collect();
    if given.is_empty() {
        return None;
    }
    let surname = if cleaned.len() > 1 {
        cleaned[1..].join(" ").chars().take(140).collect::<String>()
    } else {
        // PayPal accepts a single-token name more reliably with a placeholder surname.
        "Buyer".into()
    };
    Some((given, surname))
}

fn fetch_access_token<C: HttpContext>(
    cx: &mut C,
    settings: &StoreSettings,
) -> Result<String, String> {
    let client_id = settings.effective_paypal_client_id();
    let client_secret = settings.effective_paypal_client_secret();
    if client_id.is_empty() || client_secret.is_empty() {
        return Err("PayPal client ID or client secret is not configured.".into());
    }

    let basic = base64::engine::general_purpose::STANDARD
        .encode(format!("{client_id}:{client_secret}").as_bytes());

    let mut args = RequestArgs::default();
    args.timeout = Some(20.0);
    args.headers = vec![
        ("Authorization".into(), format!("Basic {basic}")),
        (
            "Content-Type".into(),
            "application/x-www-form-urlencoded".into(),
        ),
        ("Accept".into(), "application/json".into()),
    ];
    args.body = Some(b"grant_type=client_credentials".to_vec());

    let url = format!("{}/v1/oauth2/token", api_base(settings));
    let resp =
        wp_remote_post(cx, &url, args).map_err(|e| format!("PayPal OAuth request failed: {e}"))?;
    let json: JsonValue = serde_json::from_slice(&resp.body).map_err(|_| {
        format!(
            "PayPal OAuth returned invalid JSON (HTTP {}).",
            resp.response.code
        )
    })?;

    if resp.response.code < 200 || resp.response.code >= 300 {
        let msg = json
            .get("error_description")
            .and_then(JsonValue::as_str)
            .or_else(|| json.get("message").and_then(JsonValue::as_str))
            .unwrap_or("PayPal rejected client credentials.");
        let mode = settings.effective_paypal_mode();
        let hint = if resp.response.code == 401 {
            format!(
                " Check Apps & Credentials → toggle {mode} → copy Client ID and Secret from the same app/tab together. \
                 If you changed Client ID, re-paste Secret too (blank secret fields keep the old value). \
                 Sandbox keys only work on api-m.sandbox.paypal.com."
            )
        } else {
            String::new()
        };
        return Err(format!(
            "PayPal auth error ({}, mode={mode}): {msg}.{hint}",
            resp.response.code
        ));
    }

    json.get("access_token")
        .and_then(JsonValue::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "PayPal OAuth response missing access_token.".to_owned())
}

/// Create a real PayPal Orders v2 checkout session using authoritative server-computed prices.
pub fn create_order<C: HttpContext>(
    cx: &mut C,
    settings: &StoreSettings,
    order: &OrderRecord,
    items: &[CartItemSnapshot],
    site_url: &str,
) -> Result<PayPalCreateResult, String> {
    let token = fetch_access_token(cx, settings)?;
    let base = site_url.trim_end_matches('/');
    let return_url = format!(
        "{base}/order-complete/?order={}&token={}&gateway=paypal",
        order.order_number, order.access_token
    );
    let cancel_url = format!("{base}/beats/?checkout=canceled&order={}", order.order_number);
    let currency = order.currency.to_ascii_uppercase();
    let total_str = format_cents_decimal(order.total_cents);
    let brand = truncate_chars(settings.producer_name.trim(), 127);

    let paypal_items: Vec<JsonValue> = items
        .iter()
        .map(|item| {
            // Clear line label PayPal shows in order details.
            let name = truncate_chars(
                &format!("{} · {}", item.title.trim(), item.offer_name.trim()),
                127,
            );
            let desc = truncate_chars(
                &format!(
                    "Digital license · {} · {}",
                    item.files.trim(),
                    item.amount.trim()
                ),
                127,
            );
            let sku = truncate_chars(&format!("{}:{}", item.beat_id, item.offer_id.trim()), 127);
            json!({
                "name": name,
                "description": desc,
                "sku": sku,
                "quantity": "1",
                "category": "DIGITAL_GOODS",
                "unit_amount": {
                    "currency_code": currency,
                    "value": format_cents_decimal(item.price_cents),
                }
            })
        })
        .collect();

    let unit_description = truncate_chars(&purchase_unit_summary(items, &order.order_number), 127);

    // Prefill PayPal login / guest checkout with the email collected on our modal.
    // https://developer.paypal.com/platforms/checkout/standard/customize/pass-buyer-identifier
    let mut paypal_source = json!({
        "experience_context": {
            "brand_name": brand,
            "shipping_preference": "NO_SHIPPING",
            "user_action": "PAY_NOW",
            "return_url": return_url,
            "cancel_url": cancel_url,
        }
    });
    let buyer_email = order.buyer_email.trim();
    if buyer_email.contains('@') && buyer_email.len() >= 3 {
        paypal_source["email_address"] =
            JsonValue::String(buyer_email.chars().take(254).collect());
    }
    if let Some((given, surname)) = split_buyer_name(&order.buyer_name) {
        paypal_source["name"] = json!({
            "given_name": given,
            "surname": surname,
        });
    }

    let payload = json!({
        "intent": "CAPTURE",
        "payment_source": {
            "paypal": paypal_source,
        },
        "purchase_units": [{
            "reference_id": order.order_number,
            "invoice_id": order.order_number,
            "custom_id": order.order_number,
            "description": unit_description,
            "soft_descriptor": soft_descriptor(&settings.producer_name),
            "amount": {
                "currency_code": currency,
                "value": total_str,
                "breakdown": {
                    "item_total": {
                        "currency_code": currency,
                        "value": total_str,
                    }
                }
            },
            "items": paypal_items,
        }],
    });

    let mut args = RequestArgs::default();
    args.timeout = Some(25.0);
    args.headers = vec![
        ("Authorization".into(), format!("Bearer {token}")),
        ("Content-Type".into(), "application/json".into()),
        ("Accept".into(), "application/json".into()),
        ("PayPal-Request-Id".into(), format!("bs-{}", order.order_number)),
    ];
    args.body = Some(serde_json::to_vec(&payload).map_err(|e| e.to_string())?);

    let url = format!("{}/v2/checkout/orders", api_base(settings));
    let resp = wp_remote_post(cx, &url, args)
        .map_err(|e| format!("PayPal create order failed: {e}"))?;
    let json: JsonValue = serde_json::from_slice(&resp.body).map_err(|_| {
        format!(
            "PayPal create order returned invalid JSON (HTTP {}).",
            resp.response.code
        )
    })?;

    if resp.response.code < 200 || resp.response.code >= 300 {
        let msg = json
            .get("message")
            .and_then(JsonValue::as_str)
            .unwrap_or("PayPal rejected the order request.");
        return Err(format!("PayPal error ({}): {msg}", resp.response.code));
    }

    let paypal_order_id = json
        .get("id")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| "PayPal response missing order id.".to_owned())?
        .to_owned();

    let approve_url = json
        .get("links")
        .and_then(JsonValue::as_array)
        .and_then(|links| {
            links.iter().find_map(|link| {
                let rel = link.get("rel").and_then(JsonValue::as_str)?;
                if rel == "approve" || rel == "payer-action" {
                    link.get("href").and_then(JsonValue::as_str).map(str::to_owned)
                } else {
                    None
                }
            })
        })
        .ok_or_else(|| "PayPal response missing approval redirect link.".to_owned())?;

    Ok(PayPalCreateResult {
        paypal_order_id,
        approve_url,
    })
}

/// Capture an approved PayPal order server-side and verify `COMPLETED` status.
pub fn capture_order<C: HttpContext>(
    cx: &mut C,
    settings: &StoreSettings,
    paypal_order_id: &str,
) -> Result<PayPalCaptureResult, String> {
    if !paypal_order_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        || paypal_order_id.is_empty()
    {
        return Err("Invalid PayPal order identifier.".into());
    }

    let token = fetch_access_token(cx, settings)?;
    let mut args = RequestArgs::default();
    args.timeout = Some(25.0);
    args.headers = vec![
        ("Authorization".into(), format!("Bearer {token}")),
        ("Content-Type".into(), "application/json".into()),
        ("Accept".into(), "application/json".into()),
    ];
    args.body = Some(b"{}".to_vec());

    let url = format!(
        "{}/v2/checkout/orders/{paypal_order_id}/capture",
        api_base(settings)
    );
    let resp = wp_remote_post(cx, &url, args)
        .map_err(|e| format!("PayPal capture request failed: {e}"))?;
    let json: JsonValue = serde_json::from_slice(&resp.body).map_err(|_| {
        format!(
            "PayPal capture returned invalid JSON (HTTP {}).",
            resp.response.code
        )
    })?;

    if resp.response.code < 200 || resp.response.code >= 300 {
        let msg = json
            .get("message")
            .and_then(JsonValue::as_str)
            .unwrap_or("PayPal could not capture the order.");
        return Err(format!("PayPal capture error ({}): {msg}", resp.response.code));
    }

    let status = json.get("status").and_then(JsonValue::as_str).unwrap_or("");
    let capture_id = json
        .pointer("/purchase_units/0/payments/captures/0/id")
        .and_then(JsonValue::as_str)
        .unwrap_or(paypal_order_id)
        .to_owned();

    Ok(PayPalCaptureResult {
        completed: status == "COMPLETED",
        capture_id,
    })
}
