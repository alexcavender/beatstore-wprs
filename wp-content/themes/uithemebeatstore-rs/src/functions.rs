//! Theme setup, asset enqueueing, dynamic accent CSS, and body classes.

use crate::VERSION;
use crate::catalog;
use serde_json::json;
use wprs_php::Value;
use wprs_theme::classic::{
    self, add_action, add_filter,
    head::{self, Script},
    menus, supports,
};
use wprs_theme::{ThemeContext, ThemeError};

fn json_val(v: serde_json::Value) -> Value {
    Value::from_json(v)
}

pub fn setup_theme<C: ThemeContext + 'static>(ctx: &mut C) -> Result<(), ThemeError> {
    add_action(
        ctx,
        "after_setup_theme",
        "uithemebeatstore_rs_setup",
        10,
        after_setup_theme,
    );
    add_action(
        ctx,
        "wp_enqueue_scripts",
        "uithemebeatstore_rs_scripts",
        10,
        enqueue_scripts,
    );
    add_filter(
        ctx,
        "body_class",
        "uithemebeatstore_rs_body_class",
        10,
        1,
        filter_body_class,
    );
    Ok(())
}

fn after_setup_theme<C: ThemeContext + 'static>(ctx: &mut C) -> Result<(), ThemeError> {
    supports::add_theme_support(ctx, "automatic-feed-links", Vec::new())?;
    supports::add_theme_support(ctx, "title-tag", Vec::new())?;
    supports::add_theme_support(ctx, "post-thumbnails", Vec::new())?;
    supports::add_theme_support(
        ctx,
        "html5",
        vec![json_val(json!([
            "search-form",
            "comment-form",
            "comment-list",
            "gallery",
            "caption",
            "style",
            "script"
        ]))],
    )?;
    supports::add_theme_support(
        ctx,
        "custom-logo",
        vec![json_val(json!({
            "height": 60,
            "width": 250,
            "flex-width": true,
            "flex-height": true
        }))],
    )?;
    menus::register_nav_menus(
        ctx,
        &[
            ("primary", "Primary Navigation"),
            ("quick-links-1", "Footer Quick Links 1"),
            ("quick-links-2", "Footer Quick Links 2"),
            ("quick-links-3", "Footer Quick Links 3"),
        ],
    )?;
    classic::add_image_size(ctx, "beatstore_ui_grid_image", 360, 360, false);
    classic::add_image_size(ctx, "beatstore_ui_banner_image", 1400, 450, true);
    Ok(())
}

fn enqueue_scripts<C: ThemeContext + 'static>(ctx: &mut C) -> Result<(), ThemeError> {
    let base = wprs_theme::patterns::template_directory_uri(ctx)?;

    let front_css = format!("{base}/assets/css/front.css");
    head::wp_enqueue_style(
        ctx,
        "beatstore-ui-front",
        Some(front_css.as_bytes()),
        &[],
        Some(VERSION),
        "all",
    )?;

    let wprs_css = format!("{base}/assets/css/wprs-theme.css");
    head::wp_enqueue_style(
        ctx,
        "beatstore-ui-wprs",
        Some(wprs_css.as_bytes()),
        &["beatstore-ui-front"],
        Some(VERSION),
        "all",
    )?;

    let config = catalog::load_store_config(ctx);
    let accent = &config.accent_color;
    let buy_text = contrast_ink(accent);
    let dynamic_css = format!(
        ":root {{\
          --primary: {accent};\
          --link-color: {accent};\
          --ui-buy-bg: {accent};\
          --ui-buy-text: {buy_text};\
          --ui-site-title-color: #232220;\
          --ui-desktop-nav-color: #6b6b6b;\
          --ui-desktop-nav-hover: #232220;\
        }}\
        .pricing-tables__column:nth-child({pop})::after {{\
          content: 'Popular';\
          font-size: 12px;\
          letter-spacing: 2.5px;\
          text-transform: uppercase;\
          transform: rotate(45deg);\
          position: absolute;\
          width: 148px;\
          min-height: 20px;\
          right: -36px;\
          top: 27px;\
          padding: 3px;\
          background-color: {accent};\
          color: {buy_text};\
          text-align: center;\
          font-weight: 700;\
        }}",
        pop = config.popular_tier.clamp(1, 4),
    );
    head::wp_add_inline_style(ctx, "beatstore-ui-wprs", &dynamic_css);

    let player_js = format!("{base}/assets/js/player.js");
    head::wp_enqueue_script(
        ctx,
        Some(Script {
            handle: "beatstore-ui-player".into(),
            src: Some(player_js.into_bytes()),
            deps: Vec::new(),
            ver: Some(VERSION.into()),
            in_footer: true,
            strategy: Some("defer"),
        }),
        "beatstore-ui-player",
    )?;

    Ok(())
}

fn filter_body_class<C: ThemeContext>(
    _ctx: &mut C,
    args: &[Value],
) -> Result<Value, ThemeError> {
    let Some(Value::Array(mut classes)) = args.first().cloned() else {
        return Ok(args.first().cloned().unwrap_or(Value::Null));
    };
    let next_idx = classes
        .iter()
        .filter_map(|(k, _)| match k {
            wprs_php::Key::Int(i) => Some(*i),
            _ => None,
        })
        .max()
        .map_or(0, |m| m + 1);
    classes.insert(
        wprs_php::Key::Int(next_idx),
        Value::String(b"beatstore-wprs-theme".to_vec()),
    );
    Ok(Value::Array(classes))
}

fn contrast_ink(hex: &str) -> &'static str {
    let clean = hex.trim().trim_start_matches('#');
    let bytes: Vec<u8> = if clean.len() == 3 {
        clean
            .chars()
            .filter_map(|c| c.to_digit(16))
            .map(|d| (d * 17) as u8)
            .collect()
    } else if clean.len() == 6 {
        (0..3)
            .filter_map(|i| u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16).ok())
            .collect()
    } else {
        vec![16, 221, 187]
    };
    if bytes.len() != 3 {
        return "#141414";
    }
    let lum = 0.2126 * f64::from(bytes[0])
        + 0.7152 * f64::from(bytes[1])
        + 0.0722 * f64::from(bytes[2]);
    if lum > 150.0 { "#141414" } else { "#ffffff" }
}
