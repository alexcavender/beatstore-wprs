# BeatStore UI (WPRS)

This folder contains the native Rust rewrite of the BeatStore UI Theme for WPRS.

## Structure

- `Cargo.toml` defines the `wprs-theme-uithemebeatstore-rs` crate.
- `style.css` provides the WordPress theme header.
- `src/lib.rs` registers the theme with `wprs_theme::classic::Theme`.
- `src/functions.rs` registers theme supports, navigation menus, styles, and scripts.
- `src/catalog.rs` queries beat posts, `_beatstore_*` postmeta, and `beatstore_wprs_settings`.
- `src/templates.rs` renders the front page, beats catalog, single beat view, licensing page, blog, contact page, search page, and 404 page.
- `assets/` holds stylesheets, fonts, images, and the persistent audio player script.

## Requirements

- Run this theme inside the WPRS Docker stack (`docker-compose.wprs.yml`).
- Activate the companion `beatstore-wprs` plugin to edit track metadata and storefront settings in `/wp-admin/`.
