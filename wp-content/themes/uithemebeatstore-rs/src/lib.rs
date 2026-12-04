#![forbid(unsafe_code)]
//! **BeatStore UI (WPRS)** — Native Rust port of the BeatStore UI Theme for WPRS.
//!
//! Static CSS, fonts, images, SVGs, and the storefront player script live under
//! `assets/` in this directory and are served directly by `wprs`. All templates
//! and catalog queries are compiled into native Rust.

pub mod catalog;
pub mod functions;
pub mod icons;
pub mod templates;

use wprs_theme::classic::{Templates, Theme};
use wprs_theme::{ThemeContext, ThemeError};

pub const VERSION: &str = "1.0.0";

pub struct UiThemeBeatStoreRs;

pub static THEME: UiThemeBeatStoreRs = UiThemeBeatStoreRs;

const THEME_FILES: &[&str] = &[
    "style.css",
    "screenshot.png",
    "header.php",
    "footer.php",
    "front-page.php",
    "index.php",
    "archive.php",
    "single.php",
    "page.php",
    "search.php",
    "404.php",
    "assets/css/front.css",
    "assets/css/wprs-theme.css",
    "assets/js/player.js",
];

impl<C: ThemeContext + 'static> Theme<C> for UiThemeBeatStoreRs {
    fn stylesheet(&self) -> &'static str {
        "uithemebeatstore-rs"
    }

    fn style_css(&self) -> &'static str {
        include_str!("../style.css")
    }

    fn templates(&self, templates: &mut Templates<C>) {
        templates::register(templates);
    }

    fn files(&self) -> &'static [&'static str] {
        THEME_FILES
    }

    fn setup(&self, ctx: &mut C) -> Result<(), ThemeError> {
        functions::setup_theme(ctx)
    }
}
