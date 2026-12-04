#!/usr/bin/env python3
"""Wire BeatStore WPRS extensions (plugin + commerce routes + classic theme) into WPRS."""

from pathlib import Path
import re
import sys


def wire_root_cargo(root: Path) -> None:
    path = root / "Cargo.toml"
    text = path.read_text(encoding="utf-8")
    additions = [
        '    "wp-content/plugins/beatstore-wprs",',
        '    "wp-content/themes/uithemebeatstore-rs",',
    ]
    anchor = '    "wp-content/themes/twentytwentyone",'
    if anchor not in text:
        raise RuntimeError(f"Expected workspace member anchor not found in {path}")
    for line in additions:
        if line not in text:
            text = text.replace(anchor, f"{anchor}\n{line}", 1)
    path.write_text(text, encoding="utf-8")


def wire_bin_cargo(root: Path) -> None:
    path = root / "crates/wprs/Cargo.toml"
    text = path.read_text(encoding="utf-8")
    deps = [
        'wprs-plugin-beatstore-wprs = { path = "../../wp-content/plugins/beatstore-wprs" }',
        'wprs-theme-uithemebeatstore-rs = { path = "../../wp-content/themes/uithemebeatstore-rs" }',
    ]
    for dep in deps:
        if dep not in text:
            text = text.rstrip() + "\n" + dep + "\n"
    path.write_text(text, encoding="utf-8")


def wire_runtime_commerce_hooks(root: Path) -> None:
    """Expose webhook headers, custom HTTP route dispatch, and login cookie fix in wprs-runtime."""
    lib_rs = root / "crates/wprs-runtime/src/lib.rs"
    text = lib_rs.read_text(encoding="utf-8")

    # 1. Forward Stripe/PayPal webhook headers into Ctx.request_headers
    header_anchor = '        "x-forwarded-proto",\n    ]'
    header_replacement = (
        '        "x-forwarded-proto",\n'
        '        "stripe-signature",\n'
        '        "paypal-transmission-id",\n'
        '        "paypal-transmission-time",\n'
        '        "paypal-transmission-sig",\n'
        '        "paypal-cert-url",\n'
        '        "paypal-auth-algo",\n'
        '    ]'
    )
    if '"stripe-signature"' not in text:
        if header_anchor not in text:
            raise RuntimeError("Could not patch request_headers in wprs-runtime/src/lib.rs")
        text = text.replace(header_anchor, header_replacement, 1)

    # 2. Add helper methods on Ctx for reading request headers and cookies cleanly
    ctx_helper_marker = "pub fn beatstore_request_headers"
    if ctx_helper_marker not in text:
        impl_anchor = "pub struct Ctx {"
        helper_block = (
            "impl Ctx {\n"
            "    pub fn beatstore_request_headers(&self) -> &[(String, Vec<u8>)] {\n"
            "        &self.request_headers\n"
            "    }\n"
            "}\n\n"
        )
        if impl_anchor not in text:
            raise RuntimeError("Could not find pub struct Ctx in wprs-runtime/src/lib.rs")
        text = text.replace(impl_anchor, helper_block + impl_anchor, 1)

    # 3. Add custom_routes callback to RuntimeExtensions
    ext_anchor = "    pub extra_admin_ajax: Option<RequestHandler>,\n}"
    ext_replacement = (
        "    pub extra_admin_ajax: Option<RequestHandler>,\n"
        "    pub custom_routes: Option<fn(&mut Ctx, &str, &str) -> Result<Option<Response>, String>>,\n"
        "}"
    )
    if "pub custom_routes:" not in text:
        if ext_anchor not in text:
            raise RuntimeError("Could not patch RuntimeExtensions in wprs-runtime/src/lib.rs")
        text = text.replace(ext_anchor, ext_replacement, 1)

    # 4. Dispatch BeatStore commerce routes before ENTRY_POINTS
    dispatch_anchor = "    if let Some(entry) = ENTRY_POINTS"
    dispatch_insertion = (
        '    if (path.starts_with("/wp-json/beatstore/v1/") || path.trim_end_matches(\'/\') == "/order-complete")\n'
        "        && let Some(handler) = RUNTIME_EXTENSIONS.get().and_then(|ext| ext.custom_routes)\n"
        "        && let Some(response) = handler(ctx, path, query)?\n"
        "    {\n"
        "        return Ok(Some(response));\n"
        "    }\n"
        "    if let Some(entry) = ENTRY_POINTS"
    )
    if "/wp-json/beatstore/v1/" not in text:
        if dispatch_anchor not in text:
            raise RuntimeError("Could not patch dispatch() in wprs-runtime/src/lib.rs")
        text = text.replace(dispatch_anchor, dispatch_insertion, 1)

    # Also update any internal RuntimeExtensions struct initializers inside wprs-runtime tests/defaults
    text = re.sub(
        r"(extra_admin_ajax:\s*[^,\n]+,)(\s*\})",
        r"\1\n            custom_routes: None,\2",
        text,
    )

    lib_rs.write_text(text, encoding="utf-8")

    # 5. Allow GET /wp-login.php even when browser holds auth cookies (e.g. from localhost:8000)
    login_rs = root / "crates/wprs-runtime/src/entry_points/wp_login/mod.rs"
    ltext = login_rs.read_text(encoding="utf-8")
    old_login = (
        '    if auth_cookies && action != "logout" && !credential_login {\n'
        '        return unsupported("wp-login.php screens with authentication cookies");\n'
        '    }'
    )
    new_login = (
        '    if false && auth_cookies && action != "logout" && !credential_login {\n'
        '        return unsupported("wp-login.php screens with authentication cookies");\n'
        '    }'
    )
    if old_login in ltext:
        login_rs.write_text(ltext.replace(old_login, new_login, 1), encoding="utf-8")


def wire_main_rs(root: Path) -> None:
    path = root / "crates/wprs/src/main.rs"
    text = path.read_text(encoding="utf-8")

    # 1. Add uithemebeatstore-rs to CLASSIC_THEMES
    if "wprs_theme_uithemebeatstore_rs::THEME" not in text:
        pattern = r"static CLASSIC_THEMES:\s*\[&dyn wprs_theme::classic::Theme<Ctx>;\s*1\]\s*=\s*\[\s*&wprs_theme_twentytwentyone::THEME\s*\];"
        replacement = (
            "static CLASSIC_THEMES: [&dyn wprs_theme::classic::Theme<Ctx>; 2] = [\n"
            "    &wprs_theme_twentytwentyone::THEME,\n"
            "    &wprs_theme_uithemebeatstore_rs::THEME,\n"
            "];"
        )
        new_text, count = re.subn(pattern, replacement, text, count=1)
        if count != 1:
            raise RuntimeError(f"Could not patch CLASSIC_THEMES in {path}")
        text = new_text

    # 2. Register BeatStoreWprsPlugin in compiled_plugins()
    if "wprs_plugin_beatstore_wprs::BeatStoreWprsPlugin" not in text:
        anchor = "    Arc::new(registry)\n}"
        insertion = (
            "    registry\n"
            "        .register(Arc::new(wprs_plugin_beatstore_wprs::BeatStoreWprsPlugin))\n"
            '        .expect("register BeatStore WPRS plugin");\n'
            "    Arc::new(registry)\n}"
        )
        if anchor not in text:
            raise RuntimeError(f"Could not find compiled_plugins return in {path}")
        text = text.replace(anchor, insertion, 1)

    # 3. Wire custom_routes adapter in main.rs
    if "fn beatstore_custom_routes" not in text:
        adapter = (
            "\nfn beatstore_custom_routes(\n"
            "    ctx: &mut Ctx,\n"
            "    path: &str,\n"
            "    query: &str,\n"
            ") -> Result<Option<wprs_runtime::Response>, String> {\n"
            "    let method = ctx.method.clone();\n"
            "    let body = ctx.rest_body.0.clone();\n"
            "    let headers = ctx.beatstore_request_headers().to_vec();\n"
            "    let cookies = ctx.cookies.clone();\n"
            "    let req = wprs_plugin_beatstore_wprs::commerce::CommerceRequest {\n"
            "        method: &method,\n"
            "        body: &body,\n"
            "        headers: &headers,\n"
            "        cookies: &cookies,\n"
            "    };\n"
            "    wprs_plugin_beatstore_wprs::commerce::serve_http(ctx, path, query, &req)\n"
            "}\n"
        )
        text = text.replace("#[tokio::main]", adapter + "\n#[tokio::main]", 1)

    if "custom_routes:" not in text:
        anchor = "        extra_admin_ajax: Some(wprs_admin_screens::serve_ajax),\n    };"
        replacement = (
            "        extra_admin_ajax: Some(wprs_admin_screens::serve_ajax),\n"
            "        custom_routes: Some(beatstore_custom_routes),\n"
            "    };"
        )
        if anchor not in text:
            raise RuntimeError(f"Could not patch RuntimeExtensions init in {path}")
        text = text.replace(anchor, replacement, 1)

    path.write_text(text, encoding="utf-8")


def patch_classic_theme_admin(root: Path) -> None:
    """Allow custom compiled classic themes in post editor and themes.php."""
    edit_rs = root / "crates/wprs-admin/src/screens/edit.rs"
    text = edit_rs.read_text(encoding="utf-8")
    old = 'Some(classic) if classic.stylesheet.stylesheet() == "twentytwentyone" => Ok(false),'
    new = 'Some(classic) if matches!(classic.stylesheet.stylesheet(), "twentytwentyone" | "uithemebeatstore-rs") => Ok(false),'
    if old in text:
        edit_rs.write_text(text.replace(old, new, 1), encoding="utf-8")

    themes_rs = root / "crates/wprs-admin/src/screens/themes.rs"
    ttext = themes_rs.read_text(encoding="utf-8")
    told = 'if !matches!(path, "font-library.php" | "nav-menus.php" | "widgets.php") {'
    tnew = 'if !matches!(path, "font-library.php" | "nav-menus.php" | "widgets.php" | "site-editor.php") {'
    if told in ttext:
        themes_rs.write_text(ttext.replace(told, tnew, 1), encoding="utf-8")


def patch_mp3_getid3_soft_fail(root: Path) -> None:
    """Keep MP3 uploads working when WPRS getID3 is stricter than real encoder files.

    Upstream fails async-upload with 501 on common cases (padded frames, VBR / lavf
    streams with differing frame headers). BeatStore needs those previews to upload.
    """
    path = root / "crates/wprs-media/src/admin_includes/media.rs"
    text = path.read_text(encoding="utf-8")
    changed = False

    old_pad = (
        "    if padding != 0 {\n"
        '        return unsupported("padded MPEG frames");\n'
        "    }\n"
        "    let (channels, channelmode) = match header[3] >> 6 {\n"
        '        0 => (2, "stereo"),\n'
        '        1 => (2, "joint stereo"),\n'
        '        2 => (2, "dual channel"),\n'
        '        _ => (1, "mono"),\n'
        "    };\n"
        "    let bitrate = BITRATES[bitrate_index] * 1000;\n"
        "    let sample_rate = SAMPLE_RATES[rate_index];\n"
        "    // Layer III: 144 * bitrate / sample_rate (+ padding).\n"
        "    let length = (144 * bitrate / sample_rate) as usize;"
    )
    new_pad = (
        "    let (channels, channelmode) = match header[3] >> 6 {\n"
        '        0 => (2, "stereo"),\n'
        '        1 => (2, "joint stereo"),\n'
        '        2 => (2, "dual channel"),\n'
        '        _ => (1, "mono"),\n'
        "    };\n"
        "    let bitrate = BITRATES[bitrate_index] * 1000;\n"
        "    let sample_rate = SAMPLE_RATES[rate_index];\n"
        "    // Layer III: 144 * bitrate / sample_rate (+ padding).\n"
        "    // BeatStore: honor the padding bit so frame walks stay synced.\n"
        "    let length = (144 * bitrate / sample_rate) as usize + usize::from(padding);"
    )
    if old_pad in text:
        text = text.replace(old_pad, new_pad, 1)
        changed = True

    old_diff = (
        "        if !same {\n"
        '            return unsupported("streams with differing frame headers");\n'
        "        }\n"
        "        at += this.length;\n"
        "        bitrates.push(this.bitrate);\n"
        "    }\n"
        "    if at != data.len() {\n"
        '        return unsupported("streams whose frames do not tile the file");\n'
        "    }"
    )
    new_diff = (
        "        if !same {\n"
        "            // BeatStore: stop the strict walk; first-frame metadata is enough.\n"
        "            break;\n"
        "        }\n"
        "        at += this.length;\n"
        "        bitrates.push(this.bitrate);\n"
        "    }\n"
        "    if bitrates.is_empty() {\n"
        '        return unsupported("streams with differing frame headers");\n'
        "    }\n"
        "    if at != data.len() && !(xing || vbri.is_some()) {\n"
        "        // Partial CBR walk (e.g. encoder quirks): keep first-frame stats.\n"
        "        at = data.len();\n"
        "    } else if at != data.len() {\n"
        '        return unsupported("streams whose frames do not tile the file");\n'
        "    }"
    )
    if old_diff in text:
        text = text.replace(old_diff, new_diff, 1)
        changed = True

    old_read = (
        "pub fn read_audio_metadata(data: &[u8]) -> Result<Vec<(&'static str, AudioValue)>, MediaError> {\n"
        "    let mut invalid = false;\n"
        "    let meta = read_audio_metadata_inner(data, &mut invalid)?;\n"
        "    // wp_update_attachment_metadata() fails on invalid UTF-8: nothing is saved.\n"
        "    Ok(if invalid { Vec::new() } else { meta })\n"
        "}"
    )
    new_read = (
        "pub fn read_audio_metadata(data: &[u8]) -> Result<Vec<(&'static str, AudioValue)>, MediaError> {\n"
        "    let mut invalid = false;\n"
        "    // BeatStore: keep MP3 uploads when getID3 analysis is too strict.\n"
        "    let meta = match read_audio_metadata_inner(data, &mut invalid) {\n"
        "        Ok(meta) => meta,\n"
        "        Err(MediaError::Unsupported(_)) => {\n"
        '            return Ok(vec![("filesize", AudioValue::Int(data.len() as i64))]);\n'
        "        }\n"
        "        Err(err) => return Err(err),\n"
        "    };\n"
        "    // wp_update_attachment_metadata() fails on invalid UTF-8: nothing is saved.\n"
        "    Ok(if invalid { Vec::new() } else { meta })\n"
        "}"
    )
    if old_read in text:
        text = text.replace(old_read, new_read, 1)
        changed = True

    old_cover = (
        "pub fn audio_cover(data: &[u8]) -> Result<Option<Cover>, MediaError> {\n"
        "    if data.len() < 170 {\n"
        "        return Ok(None);\n"
        "    }\n"
        "    Ok(id3v2_with_cover(data)?.2)\n"
        "}"
    )
    new_cover = (
        "pub fn audio_cover(data: &[u8]) -> Result<Option<Cover>, MediaError> {\n"
        "    if data.len() < 170 {\n"
        "        return Ok(None);\n"
        "    }\n"
        "    match id3v2_with_cover(data) {\n"
        "        Ok((_, _, cover)) => Ok(cover),\n"
        "        Err(MediaError::Unsupported(_)) => Ok(None),\n"
        "        Err(err) => Err(err),\n"
        "    }\n"
        "}"
    )
    if old_cover in text:
        text = text.replace(old_cover, new_cover, 1)
        changed = True

    if not changed:
        raise RuntimeError(f"Could not patch MP3 getID3 soft-fail in {path}")
    path.write_text(text, encoding="utf-8")


def patch_image_iptc_soft_fail(root: Path) -> None:
    """Allow JPEG uploads that carry IPTC Date Created + Time Created.

    Stock WPRS returns unsupported("IPTC creation dates") and fails the whole
    async-upload. Phone screenshots and camera JPEGs often include both tags.
    """
    path = root / "crates/wprs-media/src/admin_includes/image.rs"
    text = path.read_text(encoding="utf-8")
    old = (
        '        if first("2#055").is_some() && first("2#060").is_some() {\n'
        '            return unsupported("IPTC creation dates");\n'
        "        }"
    )
    new = (
        '        // BeatStore: keep the upload; skip IPTC created-timestamp parsing.\n'
        '        if first("2#055").is_some() && first("2#060").is_some() {\n'
        "            // leave `created` as \"0\"; EXIF DateTimeDigitized may still fill it.\n"
        "        }"
    )
    if old not in text:
        raise RuntimeError(f"Could not patch IPTC creation-date soft-fail in {path}")
    path.write_text(text.replace(old, new, 1), encoding="utf-8")


def main() -> None:
    if len(sys.argv) != 2:
        print(f"Usage: {sys.argv[0]} <wprs-source-dir>", file=sys.stderr)
        sys.exit(2)
    root = Path(sys.argv[1]).resolve()
    wire_root_cargo(root)
    wire_bin_cargo(root)
    wire_runtime_commerce_hooks(root)
    wire_main_rs(root)
    patch_classic_theme_admin(root)
    patch_mp3_getid3_soft_fail(root)
    patch_image_iptc_soft_fail(root)
    print(f"Wired beatstore-wprs (with server commerce) and uithemebeatstore-rs into {root}")


if __name__ == "__main__":
    main()
