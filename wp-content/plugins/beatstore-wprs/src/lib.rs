#![forbid(unsafe_code)]
//! **BeatStore for WPRS** (`wprs-plugin-beatstore-wprs`) — Native Rust companion
//! plugin for BeatStore storefronts running on WPRS.
//!
//! Provides:
//! - Post-editor meta box ("BeatStore Track Options") with CSRF-verified save
//! - Top-level `wp-admin` screen (`/wp-admin/admin.php?page=beatstore-wprs`)
//!   with catalog tracks, payment gateway settings, and server-side orders
//! - Server-side cart, order ledger, Stripe Checkout + webhook, and PayPal Orders v2
//! - Top-level `beatstore` REST field on `/wp/v2/posts` (GET + PUT/POST)
//! - `[beatstore_catalog]` shortcode for embedding track tables

pub mod admin_ui;
pub mod commerce;
pub mod meta_box;
pub mod model;
pub mod rest;
pub mod shortcodes;

use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::kses::KsesContext;
use wprs_formatting::url::UrlContext;
use wprs_query::QueryContext;
use wprs_sdk::{Plugin, PluginHost, PluginMeta};

/// Host capability surface required by `BeatStoreWprsPlugin`.
pub trait BeatStoreContext:
    PluginHost
    + QueryContext
    + EscapeContext
    + UrlContext
    + KsesContext
    + wprs_formatting::OptionSanitizeContext
{
}

impl<T> BeatStoreContext for T where
    T: PluginHost
        + QueryContext
        + EscapeContext
        + UrlContext
        + KsesContext
        + wprs_formatting::OptionSanitizeContext
{
}

/// Compiled-in BeatStore WPRS plugin (`beatstore-wprs/beatstore-wprs.php`).
#[derive(Debug, Default, Clone, Copy)]
pub struct BeatStoreWprsPlugin;

impl BeatStoreWprsPlugin {
    pub const SLUG: &'static str = "beatstore-wprs";
    pub const FILE: &'static str = "beatstore-wprs/beatstore-wprs.php";
    pub const VERSION: &'static str = "0.2.0";

    pub fn plugin_meta() -> PluginMeta {
        let mut meta = PluginMeta::new(Self::SLUG, "BeatStore for WPRS", Self::VERSION)
            .with_file(Self::FILE)
            .with_author("BeatStore.co")
            .with_description(
                "Beat catalog, server-side cart, Stripe Checkout, PayPal Orders v2, and REST API for WPRS.",
            )
            .with_text_domain(Self::SLUG);
        meta.author_uri = "https://beatstore.co".into();
        meta.plugin_uri = "https://beatstore.co".into();
        meta
    }
}

impl<C: BeatStoreContext + 'static> Plugin<C> for BeatStoreWprsPlugin {
    fn meta(&self) -> PluginMeta {
        Self::plugin_meta()
    }

    fn activate(&self, cx: &mut C) {
        model::ensure_default_settings(cx);
        let _ = commerce::ensure_commerce_tables(cx);
    }

    fn load(&self, cx: &mut C) {
        admin_ui::register_admin(cx);
        meta_box::register_beat_meta_box(cx);
        rest::register_rest_fields(cx);
        shortcodes::register_shortcodes(cx);
    }
}
