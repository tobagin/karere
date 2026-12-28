use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    compile_blueprints();
    bundle_js();
    bundle_incognito();

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set by cargo");
    let out_ui = format!("{out_dir}/ui");

    glib_build_tools::compile_resources(
        &[&out_ui, "data/ui", "data"],
        "data/karere.gresource.xml",
        "karere.gresource",
    );

    if let Ok(cef_path) = env::var("CEF_PATH") {
        let p = PathBuf::from(&cef_path);
        println!("cargo:rustc-link-search=native={}", p.display());
        println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN");
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", p.display());
    }

    // App-id + profile come from meson (KARERE_APP_ID/KARERE_PROFILE); fall back
    // to the stable id for a bare `cargo build`. Re-export as compile-time env so
    // application.rs can read them via env!().
    let app_id =
        env::var("KARERE_APP_ID").unwrap_or_else(|_| "io.github.tobagin.karere".to_string());
    let profile = env::var("KARERE_PROFILE").unwrap_or_else(|_| "default".to_string());
    println!("cargo:rustc-env=KARERE_APP_ID={app_id}");
    println!("cargo:rustc-env=KARERE_PROFILE={profile}");
    println!("cargo:rerun-if-env-changed=KARERE_APP_ID");
    println!("cargo:rerun-if-env-changed=KARERE_PROFILE");

    println!("cargo:rerun-if-env-changed=CEF_PATH");
    println!("cargo:rerun-if-changed=data/karere.gresource.xml");
    println!("cargo:rerun-if-changed=data/ui");
}

/// Concatenate `data/js/*.js` (lexical order, so `00-bootstrap.js` runs first) into
/// `$OUT_DIR/injected_bundle.js`, embedded by the renderer via `include_str!`.
fn bundle_js() {
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set by cargo");
    let js_dir = PathBuf::from("data/js");

    // Re-bundle on add/remove ...
    println!("cargo:rerun-if-changed=data/js");

    let mut files: Vec<PathBuf> = std::fs::read_dir(&js_dir)
        .unwrap_or_else(|e| panic!("failed to read data/js: {e}"))
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("js"))
        .collect();
    files.sort();

    let mut bundle = String::new();
    for path in &files {
        // ... and on per-file edits.
        println!("cargo:rerun-if-changed={}", path.display());

        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("js file must have a UTF-8 name");
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if !has_order_prefix(stem) {
            println!(
                "cargo:warning=data/js/{name} is missing the recommended `NN-name.js` \
                 prefix; bundle ordering relative to other scripts is undefined"
            );
        }

        let contents = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        bundle.push_str(&format!("\n// ===== {name} =====\n"));
        bundle.push_str(&contents);
        bundle.push('\n');
    }

    let out_file = PathBuf::from(&out_dir).join("injected_bundle.js");
    std::fs::write(&out_file, bundle)
        .unwrap_or_else(|e| panic!("failed to write {}: {e}", out_file.display()));
}

/// True when `stem` starts with `NN-` (two digits + hyphen).
fn has_order_prefix(stem: &str) -> bool {
    let b = stem.as_bytes();
    b.len() >= 3 && b[0].is_ascii_digit() && b[1].is_ascii_digit() && b[2] == b'-'
}

/// Bundle `third_party/whatsapp-web-incognito` (kept unmodified from upstream)
/// together with `data/incognito/shim.js` into `$OUT_DIR/incognito_bundle.js`.
/// Loaded by the renderer only when the `incognito-mode` GSetting is enabled.
fn bundle_incognito() {
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set by cargo");
    let root = PathBuf::from("third_party/whatsapp-web-incognito");
    let shim_path = PathBuf::from("data/incognito/shim.js");

    println!("cargo:rerun-if-changed={}", shim_path.display());
    println!("cargo:rerun-if-changed={}", root.display());

    let mut bundle = String::new();

    // 1. Inline SVG assets as data URLs for `chrome.runtime.getURL`.
    let asset_names = [
        "images/computer.svg",
        "images/download.svg",
        "images/incognito_gray.svg",
        "images/incognito_gray_24_hollow_9.svg",
        "images/phone.svg",
    ];
    let mut assets_json = String::from("{");
    for (idx, rel) in asset_names.iter().enumerate() {
        let p = root.join(rel);
        println!("cargo:rerun-if-changed={}", p.display());
        let bytes =
            std::fs::read(&p).unwrap_or_else(|e| panic!("failed to read {}: {e}", p.display()));
        let b64 = base64_encode(&bytes);
        if idx > 0 {
            assets_json.push(',');
        }
        assets_json.push_str(&format!("\"{rel}\":\"data:image/svg+xml;base64,{b64}\""));
    }
    assets_json.push('}');
    bundle.push_str(&format!(
        "window.__karereIncognitoAssets = {assets_json};\n"
    ));

    // 2. Karere chrome.* compatibility shim.
    let shim = std::fs::read_to_string(&shim_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", shim_path.display()));
    bundle.push_str("\n// ===== data/incognito/shim.js =====\n");
    bundle.push_str(&shim);
    bundle.push('\n');

    // 3. Upstream page-world scripts in the exact order from `core_injection.js`.
    let early_scripts = [
        "core/ws_hook.js",
        "core/comms_worker_fix.js",
        "lib/pbf.3.0.5.min.js",
        "lib/libsignal-protocol-ee5b8ba.min.js",
        "lib/pako.js",
        "core/parsing/binary_reader.js",
        "core/parsing/binary_writer.js",
        "core/parsing/node_reader_writer.js",
        "core/parsing/protobuf/WhisperTextProtocol.js",
        "core/parsing/protobuf/WAProto.js",
        "core/utils.js",
        "core/options_schema.js",
        "core/i18n.js",
        "core/i18n_strings.js",
        "core/diagnostics.js",
        "core/contact_rules.js",
        "core/edit_tracker.js",
        "core/ephemeral_keeper.js",
        "core/chat_menu_context.js",
        "core/status_bulk.js",
        "core/hidetag.js",
        "core/revoke_window.js",
        "core/ui_class_names.js",
        "core/injected_ui.js",
        "lib/velocity.min.js",
        "core/multi_device.js",
        "core/node_handler.js",
        "core/interception.js",
    ];
    for rel in early_scripts {
        let p = root.join(rel);
        println!("cargo:rerun-if-changed={}", p.display());
        let contents = read_text_file(&p);
        bundle.push_str(&format!("\n// ===== {rel} =====\n"));
        bundle.push_str(&contents);
        bundle.push('\n');
    }

    // 4. Deferred `lib/moduleraid.js` (matches `setTimeout(..., 10)` in `core_injection.js`).
    let moduleraid_path = root.join("lib/moduleraid.js");
    println!("cargo:rerun-if-changed={}", moduleraid_path.display());
    let moduleraid = read_text_file(&moduleraid_path);
    bundle.push_str("\nsetTimeout(function() {\n");
    bundle.push_str(&moduleraid);
    bundle.push_str("\n}, 10);\n");

    // 5. Upstream CSS + content scripts from `manifest.json`, run after DOM is ready.
    let css_path = root.join("styles.css");
    println!("cargo:rerun-if-changed={}", css_path.display());
    let css = read_text_file(&css_path);
    let css_json = escape_js_string(&css);

    bundle.push_str("\n(function() {\nfunction __karereInitIncognitoUI() {\n");
    bundle.push_str(&format!(
        "window.__karereIncognitoInjectStyles(\"{css_json}\");\n"
    ));

    let ui_scripts = [
        "core/extension_guard.js",
        "core/ui_class_names.js",
        "core/response_router.js",
        "core/options_schema.js",
        "core/contact_rules.js",
        "core/i18n.js",
        "core/i18n_strings.js",
        "core/diagnostics.js",
        "core/toast.js",
        "core/modal.js",
        "core/placement.js",
        "core/errors.js",
        "core/privacy_screen.js",
        "core/receipt_scheduler.js",
        "core/send_scheduler.js",
        "core/settings_dialog.js",
        "core/edit_chain.js",
        "core/ui.js",
        "core/status_download.js",
    ];
    for rel in ui_scripts {
        let p = root.join(rel);
        println!("cargo:rerun-if-changed={}", p.display());
        let contents = read_text_file(&p);
        bundle.push_str(&format!("\n// ===== {rel} =====\n"));
        bundle.push_str(&contents);
        bundle.push('\n');
    }

    bundle.push_str(
        "}\n\
         if (document.readyState === \"loading\") {\n\
           document.addEventListener(\"DOMContentLoaded\", __karereInitIncognitoUI, { once: true });\n\
         } else {\n\
           __karereInitIncognitoUI();\n\
         }\n\
         })();\n",
    );

    let out_file = PathBuf::from(&out_dir).join("incognito_bundle.js");
    std::fs::write(&out_file, bundle)
        .unwrap_or_else(|e| panic!("failed to write {}: {e}", out_file.display()));
}

/// Read a text file supporting UTF-8 (with or without BOM) and UTF-16 LE/BE
/// with BOM (upstream's `WAProto.js` and `WhisperTextProtocol.js` are UTF-16 LE).
fn read_text_file(path: &std::path::Path) -> String {
    let bytes =
        std::fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let u16s: Vec<u16> = rest
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16(&u16s)
            .unwrap_or_else(|e| panic!("invalid UTF-16 LE in {}: {e}", path.display()))
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = rest
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16(&u16s)
            .unwrap_or_else(|e| panic!("invalid UTF-16 BE in {}: {e}", path.display()))
    } else {
        let rest = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
        String::from_utf8(rest.to_vec())
            .unwrap_or_else(|e| panic!("invalid UTF-8 in {}: {e}", path.display()))
    }
}

fn escape_js_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 64);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            _ => out.push(ch),
        }
    }
    out
}

/// Minimal RFC 4648 base64 encoder so `build.rs` needs no extra build dependency.
fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn compile_blueprints() {
    let probe = Command::new("blueprint-compiler").arg("--version").output();
    let ok = matches!(&probe, Ok(o) if o.status.success());
    if !ok {
        panic!(
            "blueprint-compiler not found on PATH. Install with one of:\n  \
             dnf install blueprint-compiler\n  \
             apt install blueprint-compiler\n  \
             flatpak run --command=blueprint-compiler org.gnome.Sdk//51\n\
             (the GNOME 51 SDK extension already ships blueprint-compiler for flatpak builds), \
             then rerun cargo build."
        );
    }

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set by cargo");
    let out_ui = PathBuf::from(&out_dir).join("ui");
    std::fs::create_dir_all(&out_ui).expect("failed to create $OUT_DIR/ui");

    let blp_dir = PathBuf::from("data/ui");
    let entries = std::fs::read_dir(&blp_dir).expect("data/ui must exist");
    for entry in entries {
        let entry = entry.expect("failed to read data/ui entry");
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("blp") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("blueprint file must have a UTF-8 stem");
        let out_file = out_ui.join(format!("{stem}.ui"));

        println!("cargo:rerun-if-changed={}", path.display());

        let result = Command::new("blueprint-compiler")
            .arg("compile")
            .arg("--output")
            .arg(&out_file)
            .arg(&path)
            .output()
            .expect("failed to spawn blueprint-compiler");
        if !result.status.success() {
            let stderr = String::from_utf8_lossy(&result.stderr);
            let stdout = String::from_utf8_lossy(&result.stdout);
            panic!(
                "blueprint-compiler failed for {}:\nstdout: {}\nstderr: {}",
                path.display(),
                stdout,
                stderr
            );
        }
    }
}
