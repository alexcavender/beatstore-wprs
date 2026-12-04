# BeatStore on WPRS (preview)

A beat-licensing storefront that runs entirely on [WPRS](https://github.com/cullenwebber/wprs) — a native Rust WordPress binary with **no PHP**.

This preview ships:

- **`uithemebeatstore-rs`** — classic Rust theme with persistent audio, soft navigation, license picker, and cart drawer
- **`beatstore-wprs`** — companion Rust plugin with catalog meta, store settings, server-side cart, Stripe Checkout, PayPal Orders v2, and a test gateway
- **Docker one-liner** that compiles WPRS + both crates into a single binary on SQLite

> **Preview software.** This is not the commercial BeatStore WordPress plugin (PHP / EDD / Woo). It is an experiment that shows a real beat store can run on WPRS today.

## Quick start

```bash
docker compose up -d --build
```

First build compiles WPRS and the BeatStore crates (a few minutes). Later builds reuse the BuildKit cargo cache.

Then open:

| What | URL |
| --- | --- |
| Storefront | http://localhost:8080/ |
| Catalog | http://localhost:8080/beats/ |
| Licenses | http://localhost:8080/pricing/ |
| Admin | http://localhost:8080/wp-login.php (`admin` / `admin`) |
| BeatStore settings | http://localhost:8080/wp-admin/admin.php?page=beatstore-wprs |
| Health | http://localhost:8080/__wprs/health |

> [!WARNING]
> **Public deploy checklist — do this before any internet-facing instance.**
>
> The defaults in this repo are for **local demos only**:
>
> 1. **Rotate the WordPress salts** in [`docker/wprs/wprs.toml`](docker/wprs/wprs.toml) (`AUTH_KEY`, `SECURE_AUTH_KEY`, `LOGGED_IN_KEY`, `NONCE_KEY`, and all `*_SALT` values). Generate new random strings; do not ship the checked-in placeholders.
> 2. **Change the admin password.** Compose ships `WPRS_ADMIN_USER=admin` / `WPRS_ADMIN_PASSWORD=admin`. Set a strong password via env (or change it in wp-admin immediately after first boot).
> 3. Prefer a non-`admin` username and a real admin email before you put the site on a public URL (Coolify, VPS, etc.).
>
> Skipping these leaves a known login and known cookie-signing keys on the open internet.

## Repo layout

```
.
├── demo-beats/                          # seeded preview MP3s
├── docker-compose.yml
├── docker/wprs/                         # Dockerfile, entrypoint, WPRS patches
└── wp-content/
    ├── plugins/beatstore-wprs/          # Rust commerce plugin (compiled in)
    └── themes/uithemebeatstore-rs/      # Rust storefront theme (compiled in)
```

Paths stay under `wp-content/` on purpose so the Dockerfile matches how WPRS expects themes and plugins to live.

## Payments

Use **Test Checkout** in the cart for local demos with no keys.

For Stripe / PayPal sandbox, open BeatStore admin → Payment Gateways, or pass env vars:

```bash
BEATSTORE_STRIPE_SECRET_KEY=sk_test_... \
BEATSTORE_STRIPE_WEBHOOK_SECRET=whsec_... \
BEATSTORE_PAYPAL_MODE=sandbox \
BEATSTORE_PAYPAL_CLIENT_ID=... \
BEATSTORE_PAYPAL_CLIENT_SECRET=... \
docker compose up -d
```

## Reset the seeded catalog

```bash
docker compose down -v
docker compose up -d
```

## What works / what does not

**Works**

- Persistent sticky player across soft-navigated pages
- Server cart keyed by an HttpOnly session cookie
- Authoritative license prices from post meta (not the browser)
- Stripe Checkout + return verification, PayPal capture, test gateway
- Exclusive-sold lock after a paid exclusive order

**Does not (by WPRS design)**

- PHP plugins and PHP classic themes
- Drop-in use of the commercial BeatStore / Contracts zips
- Shared hosting that only runs PHP

**Known WPRS quirk this repo works around**

WPRS rewrites `CREATE TABLE` and strips `PRIMARY KEY` / `UNIQUE`. Cart saves therefore use `DELETE` + `INSERT` per session instead of `INSERT OR REPLACE`.

## Security

This is a **preview**, not a formal security audit. Still, the storefront is built with standard WordPress-style defenses:

| Area | What we do |
| --- | --- |
| **XSS** | Server templates escape with `e_html` / `e_attr` / `e_url` (blocks `javascript:` / `data:` URLs). Admin and shortcodes use WPRS `esc_html` / `esc_attr` / `esc_url`. The player JS escapes values before `innerHTML` and prefers `textContent` for labels. |
| **CSRF (admin)** | BeatStore settings and the beat meta box verify WordPress nonces (`host_create_nonce` / `host_verify_nonce`). |
| **CSRF (cart)** | The cart session cookie is `HttpOnly; SameSite=Lax`. Storefront cart/checkout calls use same-origin `fetch` with credentials. There is no separate REST nonce on those endpoints yet. |
| **SQL injection** | Catalog list/search SQL is fixed (filters run in Rust after the query). Numeric IDs are typed as `i64`. Order lookups allowlist identifier characters. Buyer fields and cart JSON go through quote-escaping (`'` → `''`) before string SQL. Not bound/prepared statements yet — defense is escaping + allowlists. |
| **Public deploys** | Rotate the salts in `docker/wprs/wprs.toml` and change the default `admin` / `admin` password before any internet-facing instance. See the warning under [Quick start](#quick-start). |

Do not treat this as bank-grade hardening. If you find an issue, open a GitHub issue on this repo.

## Credits

- [WPRS](https://github.com/cullenwebber/wprs) by Cullen Webber — GPLv2-or-later
- Storefront UX inspired by [BeatStore UI Theme](https://beatstore.co)

## License

GPLv2-or-later. See [LICENSE](LICENSE).

BeatStore on WPRS is an independent preview and is not affiliated with the WordPress Foundation or Automattic.
