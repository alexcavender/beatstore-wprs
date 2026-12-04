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

You can demo checkout with **no API keys**, then add PayPal and/or Stripe when you want real sandbox (or live) payments.

### 1. Test Checkout (no keys)

In BeatStore admin, leave **Test Checkout** enabled (it is on by default). In the cart, choose **Complete Server Test Order**. That records a paid order in SQLite without calling a payment provider.

### 2. PayPal (REST / Orders v2)

Docs overview: [Get started with PayPal REST APIs](https://developer.paypal.com/api/rest/).

1. Sign in at [developer.paypal.com](https://developer.paypal.com/).
2. Open **Apps & Credentials**.
3. Stay on **Sandbox** while you develop (switch to **Live** only when you are ready to take real money).
4. Open the **Default Application**, or click **Create App**.
5. Copy the **Client ID** and **Secret**.
6. Paste them in **WP Admin → BeatStore → Payment Gateways** (enable PayPal, mode = Sandbox), **or** set env vars before `docker compose up`:

```bash
BEATSTORE_PAYPAL_MODE=sandbox \
BEATSTORE_PAYPAL_CLIENT_ID=your_sandbox_client_id \
BEATSTORE_PAYPAL_CLIENT_SECRET=your_sandbox_secret \
docker compose up -d
```

7. Under **Testing Tools → Sandbox Accounts**, open a **Personal** buyer account and note its email/password. Use that login on `sandbox.paypal.com` when the storefront redirects you to approve a payment.

This project exchanges the Client ID + Secret for an OAuth access token, then creates/captures **Orders v2**. You do not paste access tokens into the admin UI.

### 3. Stripe Checkout

1. Sign in at [dashboard.stripe.com](https://dashboard.stripe.com/).
2. Turn on **Test mode**.
3. Open **Developers → API keys** and copy the **Secret key** (`sk_test_...`). The publishable key (`pk_test_...`) can go in admin too.
4. Optional but recommended for webhooks: **Developers → Webhooks → Add endpoint**  
   URL: `https://YOUR_PUBLIC_HOST/wp-json/beatstore/v1/webhooks/stripe`  
   Event: `checkout.session.completed`  
   Copy the signing secret (`whsec_...`).
5. Paste keys in **WP Admin → BeatStore → Payment Gateways**, or:

```bash
BEATSTORE_STRIPE_SECRET_KEY=sk_test_... \
BEATSTORE_STRIPE_WEBHOOK_SECRET=whsec_... \
docker compose up -d
```

Local tip: without a public webhook URL, `/order-complete/` can still verify the Stripe `session_id` with the Stripe API on return.

### 4. Going live

- PayPal: create/use a **Live** REST app, set mode to `live`, and use Live Client ID/Secret.
- Stripe: turn off Test mode and use `sk_live_...` / live webhook secrets.
- Rotate `wprs.toml` salts and the admin password first (see [Quick start](#quick-start)).

Never commit real secrets. Prefer env vars or admin fields on the deployed host only.

### Troubleshooting: `PayPal auth error (401): Client Authentication failed`

That message means PayPal rejected the Client ID + Secret pair for the mode in use. Fix:

1. Open [Apps & Credentials](https://developer.paypal.com/dashboard/applications/sandbox) and confirm the **Sandbox** / **Live** toggle matches BeatStore (**sandbox** for local).
2. Open the same REST app and copy **Client ID** and **Secret** again (click the eye to reveal Secret).
3. In BeatStore admin, paste **both** fields and Save. Secret inputs stay blank when editing — leaving Secret empty keeps the previous value, so a new Client ID with an old Secret will 401.
4. Optional host check (replace placeholders; Sandbox URL for sandbox keys):

```bash
curl -sS -u 'CLIENT_ID:CLIENT_SECRET' \
  -d 'grant_type=client_credentials' \
  https://api-m.sandbox.paypal.com/v1/oauth2/token
```

A successful response includes `"access_token"`. If this curl 401s, the keys are wrong before our app is involved.

## Updating WPRS core

This image pins a WPRS release tag in [`docker/wprs/Dockerfile`](docker/wprs/Dockerfile):

```dockerfile
ARG WPRS_VERSION=1.0.0
```

The build downloads `https://github.com/cullenwebber/wprs/archive/refs/tags/v${WPRS_VERSION}.tar.gz`, then runs [`docker/wprs/wire-extensions.py`](docker/wprs/wire-extensions.py) so BeatStore compiles into the binary.

To move to a newer release:

```bash
./docker/wprs/bump-wprs-version.sh          # bump Dockerfile if a newer tag exists
./docker/wprs/bump-wprs-version.sh --check  # report only
```

Or set `WPRS_VERSION` in `docker/wprs/Dockerfile` by hand / pass a build arg:

```bash
docker compose build --build-arg WPRS_VERSION=1.1.0 wprs
docker compose up -d
```

Rebuild after any change to `wire-extensions.py`. That script patches WPRS source. A new release can break a patch. If the build fails, update the script for the new tree, then rebuild.

The SQLite volume keeps posts, media, and orders across rebuilds. You do not need `down -v` only to bump WPRS.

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

**Known WPRS quirks this repo works around**

- WPRS rewrites `CREATE TABLE` and strips `PRIMARY KEY` / `UNIQUE`. Cart saves therefore use `DELETE` + `INSERT` per session instead of `INSERT OR REPLACE`.
- Stock WPRS getID3 analysis rejects many real MP3s (padded frames, lavf / VBR header walks) and fails `async-upload.php` with HTTP 501. `docker/wprs/wire-extensions.py` softens that so preview uploads still succeed (filesize metadata when full analysis cannot run).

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
