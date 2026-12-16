use std::env;
use std::fs;
use std::path::Path;

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i] as u32;
        let b1 = if i + 1 < input.len() { input[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if i + 1 < input.len() {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < input.len() {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

fn main() {
    println!("cargo:rerun-if-changed=assets/Vazirmatn.woff2");
    println!("cargo:rerun-if-env-changed=TG_APP_VERSION");

    let pkg_ver = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".to_string());
    let app_ver = env::var("TG_APP_VERSION")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("v{pkg_ver}"));
    println!("cargo:rustc-env=TG_APP_VERSION={app_ver}");

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set");
    let dest_path = Path::new(&out_dir).join("vazirmatn_font_css.txt");
    let font_path = Path::new("assets/Vazirmatn.woff2");

    let css = if let Some(bytes) = fs::read(font_path).ok().filter(|b| !b.is_empty()) {
        let b64 = encode_base64(&bytes);
        format!(
            "@font-face {{\n  font-family: 'Vazirmatn';\n  src: url('data:font/woff2;base64,{b64}') format('woff2-variations');\n  font-weight: 100 900;\n  font-style: normal;\n  font-display: swap;\n}}\n"
        )
    } else {
        "@font-face {\n  font-family: 'Vazirmatn';\n  src: local('Vazirmatn'), url('https://cdn.jsdelivr.net/gh/rastikerdar/vazirmatn@v33.003/fonts/webfonts/Vazirmatn[wght].woff2') format('woff2-variations');\n  font-weight: 100 900;\n  font-style: normal;\n  font-display: swap;\n}\n".to_string()
    };

    fs::write(dest_path, css).expect("Failed to write vazirmatn_font_css.txt");
}
