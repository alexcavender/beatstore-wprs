# BeatStore on WPRS (Rust WordPress)

This Docker setup runs WPRS 1.0 with an embedded SQLite database, the native Rust `uithemebeatstore-rs` theme, and the companion `beatstore-wprs` commerce plugin.

It does not connect to the PHP WordPress container or the MariaDB databases on port 8000.

**Public preview slice:** the standalone GitHub-ready copy lives next to this monorepo at `../beatstore-wprs` (same plugin/theme/Docker files, plus bundled `demo-beats/` and a root README). Keep product work here; publish snapshots from the sibling repo.

## Start the Stack

```bash
docker compose -f docker-compose.wprs.yml up -d --build
```

The first build compiles WPRS and both BeatStore Rust crates. Later builds reuse the BuildKit cargo cache.

## URLs and Credentials

- Storefront: `http://localhost:8080/`
- Beat Catalog: `http://localhost:8080/beats/`
- Licensing Page: `http://localhost:8080/pricing/`
- Admin Login: `http://localhost:8080/wp-login.php` (`admin` / `admin`)
- Tracks: `http://localhost:8080/wp-admin/admin.php?page=beatstore-wprs-tracks`
- Orders: `http://localhost:8080/wp-admin/admin.php?page=beatstore-wprs-orders`
- BeatStore Settings (Stripe, PayPal): `http://localhost:8080/wp-admin/admin.php?page=beatstore-wprs`
- Commerce API: `http://localhost:8080/wp-json/beatstore/v1/cart`
- Stripe Webhook: `http://localhost:8080/wp-json/beatstore/v1/webhooks/stripe`
- Health Check: `http://localhost:8080/__wprs/health`

> [!WARNING]
> **Before any public deploy:** rotate the salts in `wprs.toml` and change the default `admin` / `admin` password (and prefer a non-`admin` username). The checked-in values are local-demo placeholders only.

## Updating WPRS core

WPRS is pinned by `ARG WPRS_VERSION=1.0.0` in `Dockerfile`. The build fetches that GitHub tag, then runs `wire-extensions.py`.

Check GitHub and bump the Dockerfile when a newer tag exists:

```bash
./docker/wprs/bump-wprs-version.sh
```

Report only (no edit):

```bash
./docker/wprs/bump-wprs-version.sh --check
```

After a bump:

1. Rebuild: `docker compose -f docker-compose.wprs.yml up -d --build wprs`.
2. If the build fails on a patch mismatch, update `wire-extensions.py` for the new WPRS tree.

`wire-extensions.py` also softens two stock upload failures: strict MP3 getID3 walks, and JPEG IPTC creation-date tags.

You can still set a tag by hand in `Dockerfile`, or pass `--build-arg WPRS_VERSION=x.y.z`.

See the sibling README section **Updating WPRS core** for the public compose commands.

## Configure Stripe and PayPal

Public seller docs (PayPal Apps & Credentials, Stripe keys, sandbox buyers) live in the sibling repo README: `../beatstore-wprs/README.md` → Payments. Overview: [PayPal REST get-started](https://developer.paypal.com/api/rest/).

Quick path: open `http://localhost:8080/wp-admin/admin.php?page=beatstore-wprs` → Payment Gateways, or pass env vars:

```bash
BEATSTORE_STRIPE_SECRET_KEY=sk_test_... \
BEATSTORE_STRIPE_WEBHOOK_SECRET=whsec_... \
BEATSTORE_PAYPAL_MODE=sandbox \
BEATSTORE_PAYPAL_CLIENT_ID=... \
BEATSTORE_PAYPAL_CLIENT_SECRET=... \
docker compose -f docker-compose.wprs.yml up -d
```

For local Stripe testing without a public tunnel, `/order-complete/` verifies the Stripe `session_id` directly with the Stripe API on return.

## Reset the SQLite Database

If you want a fresh seeded catalog, remove the WPRS volume and start the stack again:

```bash
docker compose -f docker-compose.wprs.yml down -v
docker compose -f docker-compose.wprs.yml up -d
```
