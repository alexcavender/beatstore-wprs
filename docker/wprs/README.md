# BeatStore on WPRS (Rust WordPress)

This Docker setup runs WPRS 1.0 with an embedded SQLite database, the native Rust `uithemebeatstore-rs` theme, and the companion `beatstore-wprs` commerce plugin.

It does not connect to the PHP WordPress container or the MariaDB databases on port 8000.

## Start the Stack

```bash
docker compose up -d --build
```

The first build compiles WPRS and both BeatStore Rust crates. Later builds reuse the BuildKit cargo cache.

## URLs and Credentials

- Storefront: `http://localhost:8080/`
- Beat Catalog: `http://localhost:8080/beats/`
- Licensing Page: `http://localhost:8080/pricing/`
- Admin Login: `http://localhost:8080/wp-login.php` (`admin` / `admin`)
- BeatStore Admin (Orders, Catalog, Stripe, PayPal): `http://localhost:8080/wp-admin/admin.php?page=beatstore-wprs`
- Commerce API: `http://localhost:8080/wp-json/beatstore/v1/cart`
- Stripe Webhook: `http://localhost:8080/wp-json/beatstore/v1/webhooks/stripe`
- Health Check: `http://localhost:8080/__wprs/health`

> [!WARNING]
> **Before any public deploy:** rotate the salts in `wprs.toml` and change the default `admin` / `admin` password (and prefer a non-`admin` username). The checked-in values are local-demo placeholders only.

## Configure Stripe and PayPal

Full seller setup (where to get REST Client ID/Secret, Stripe keys, sandbox buyers) lives in the root [README Payments section](../../README.md#payments).

Quick path: open `http://localhost:8080/wp-admin/admin.php?page=beatstore-wprs` → Payment Gateways, or pass env vars:

```bash
BEATSTORE_STRIPE_SECRET_KEY=sk_test_... \
BEATSTORE_STRIPE_WEBHOOK_SECRET=whsec_... \
BEATSTORE_PAYPAL_MODE=sandbox \
BEATSTORE_PAYPAL_CLIENT_ID=... \
BEATSTORE_PAYPAL_CLIENT_SECRET=... \
docker compose up -d
```

PayPal keys: [developer.paypal.com](https://developer.paypal.com/) → Apps & Credentials (see [REST get-started](https://developer.paypal.com/api/rest/)).

For local Stripe testing without a public tunnel, `/order-complete/` verifies the Stripe `session_id` directly with the Stripe API on return.

## Reset the SQLite Database

If you want a fresh seeded catalog, remove the WPRS volume and start the stack again:

```bash
docker compose down -v
docker compose up -d
```
