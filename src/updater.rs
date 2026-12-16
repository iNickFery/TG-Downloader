use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use reqwest::header::{ACCEPT, HeaderMap, HeaderValue, USER_AGENT};
use reqwest::{Client, Proxy};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use url::Url;

use crate::downloader::{
    EdgeDnsResolver, hardened_redirect_policy, is_safe_remote_url, normalize_proxy_url,
};
use crate::storage::{
    app_workspace_root, ensure_nomedia_marker, harden_dir_perms, harden_file_perms, updates_root,
};

pub const APP_VERSION: &str = env!("TG_APP_VERSION");
pub const GITHUB_REPO: &str = "iNickFery/TG-Downloader";

#[derive(Clone, Debug, PartialEq)]
pub struct ReleaseInfo {
    pub version: String,
    pub title: String,
    pub notes: String,
    pub published_at: String,
    pub asset_name: String,
    pub download_url: String,
    pub size_bytes: u64,
    pub sha256_expected: Option<String>,
    pub html_url: String,
}

pub fn preferred_arch_label() -> &'static str {
    #[cfg(target_arch = "aarch64")]
    {
        "arm64-v8a"
    }
    #[cfg(target_arch = "x86_64")]
    {
        "x86_64"
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        "universal-64bit"
    }
}

fn preferred_apk_names() -> &'static [&'static str] {
    #[cfg(target_arch = "aarch64")]
    {
        &["tg-downloader-arm64-v8a.apk", "tg-downloader-universal-64bit.apk"]
    }
    #[cfg(target_arch = "x86_64")]
    {
        &["tg-downloader-x86_64.apk", "tg-downloader-universal-64bit.apk"]
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        &["tg-downloader-universal-64bit.apk", "tg-downloader-arm64-v8a.apk"]
    }
}

fn parse_version_parts(raw: &str) -> Vec<u64> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    clean
        .split(['.', '-', '+'])
        .filter_map(|seg| {
            let digits: String = seg.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.is_empty() {
                None
            } else {
                digits.parse::<u64>().ok()
            }
        })
        .collect()
}

pub fn is_newer_version(remote: &str, current: &str) -> bool {
    let r = parse_version_parts(remote);
    let c = parse_version_parts(current);
    if r.is_empty() || c.is_empty() {
        return remote.trim() != current.trim() && !remote.trim().is_empty();
    }
    let max_len = r.len().max(c.len());
    for i in 0..max_len {
        let rv = r.get(i).copied().unwrap_or(0);
        let cv = c.get(i).copied().unwrap_or(0);
        if rv != cv {
            return rv > cv;
        }
    }
    false
}

fn is_trusted_github_url(u: &Url) -> bool {
    if !is_safe_remote_url(u) {
        return false;
    }
    let Some(host) = u.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    host == "github.com"
        || host.ends_with(".github.com")
        || host == "githubusercontent.com"
        || host.ends_with(".githubusercontent.com")
}

fn build_updater_client(
    use_doh: bool,
    proxy: &str,
    insecure: bool,
    timeout_secs: u64,
) -> Result<Client, String> {
    let norm_proxy = normalize_proxy_url(proxy);
    let seed: HashMap<String, Vec<SocketAddr>> = HashMap::new();
    let resolver = Arc::new(EdgeDnsResolver::new(seed, use_doh, norm_proxy.clone(), insecure));

    let mut builder = Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(timeout_secs))
        .tcp_nodelay(true)
        .tcp_keepalive(Some(Duration::from_secs(30)))
        .redirect(hardened_redirect_policy())
        .dns_resolver(resolver)
        .danger_accept_invalid_certs(insecure);

    if !norm_proxy.is_empty() {
        let p = Proxy::all(&norm_proxy)
            .map_err(|e| format!("آدرس پراکسی نامعتبر است '{norm_proxy}': {e}"))?;
        builder = builder.proxy(p);
    }

    builder
        .build()
        .map_err(|e| format!("خطا در ساخت کلاینت بروزرسانی: {e}"))
}

pub async fn check_for_update(
    use_doh: bool,
    proxy: &str,
    insecure: bool,
) -> Result<Option<ReleaseInfo>, String> {
    let client = build_updater_client(use_doh, proxy, insecure, 25)?;
    let api_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");

    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("application/vnd.github+json"));
    if let Ok(ua) = HeaderValue::from_str(&format!("TG-Downloader/{APP_VERSION}")) {
        headers.insert(USER_AGENT, ua);
    }

    let resp = client
        .get(&api_url)
        .headers(headers)
        .send()
        .await
        .map_err(|e| format!("خطا در بررسی نسخه جدید: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("پاسخ نامعتبر از سرور گیت‌هاب: HTTP {}", resp.status()));
    }

    let raw_text = resp
        .text()
        .await
        .map_err(|e| format!("خطا در خواندن پاسخ گیت‌هاب: {e}"))?;
    let json: serde_json::Value = serde_json::from_str(&raw_text)
        .map_err(|e| format!("خطا در خواندن اطلاعات انتشار: {e}"))?;

    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    if tag.is_empty() || !is_newer_version(&tag, APP_VERSION) {
        return Ok(None);
    }

    let title = json
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(&tag)
        .trim()
        .to_string();
    let notes = json
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let published_at = json
        .get("published_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .chars()
        .take(10)
        .collect::<String>();
    let html_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|s| Url::parse(s).is_ok_and(|u| is_trusted_github_url(&u)))
        .unwrap_or("https://github.com/iNickFery/TG-Downloader/releases/latest")
        .to_string();

    let assets = json
        .get("assets")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "فایل APK در این نسخه یافت نشد.".to_string())?;

    let prefs = preferred_apk_names();
    let mut chosen: Option<&serde_json::Value> = None;
    for target_name in prefs {
        if let Some(found) = assets.iter().find(|a| {
            a.get("name")
                .and_then(|n| n.as_str())
                .is_some_and(|n| n == *target_name)
        }) {
            chosen = Some(found);
            break;
        }
    }
    if chosen.is_none() {
        chosen = assets.iter().find(|a| {
            a.get("name")
                .and_then(|n| n.as_str())
                .is_some_and(|n| n.ends_with(".apk"))
        });
    }

    let asset = chosen.ok_or_else(|| "فایل APK سازگار با دستگاه شما در ریلیز یافت نشد.".to_string())?;
    let asset_name = asset
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("tg-downloader-update.apk")
        .to_string();
    let download_url = asset
        .get("browser_download_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let Ok(parsed_dl) = Url::parse(&download_url) else {
        return Err("آدرس دانلود APK نامعتبر است.".to_string());
    };
    if !is_trusted_github_url(&parsed_dl) {
        return Err("آدرس دانلود APK از دامنه غیرمعتبر مسدود شد.".to_string());
    }

    let size_bytes = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
    let sha256_expected = asset
        .get("digest")
        .and_then(|v| v.as_str())
        .and_then(|s| s.strip_prefix("sha256:"))
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()));

    Ok(Some(ReleaseInfo {
        version: tag,
        title,
        notes,
        published_at,
        asset_name,
        download_url,
        size_bytes,
        sha256_expected,
        html_url,
    }))
}

fn sanitize_apk_filename(version: &str, asset_name: &str) -> String {
    let ver_clean: String = version
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect();
    let name_clean: String = asset_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect();
    format!("{ver_clean}-{name_clean}")
}

/// Deletes temporary/corrupt installer files and any APK whose version is already installed (`<= APP_VERSION`).
pub fn cleanup_stale_apks() {
    let dir = updates_root();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if fname.ends_with(".tmp") || !fname.ends_with(".apk") {
            let _ = std::fs::remove_file(&path);
            continue;
        }
        let file_ver = fname.split("-tg-downloader").next().unwrap_or("");
        if file_ver.is_empty() || !is_newer_version(file_ver, APP_VERSION) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

pub async fn download_apk_update(
    info: &ReleaseInfo,
    use_doh: bool,
    proxy: &str,
    insecure: bool,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<PathBuf, String> {
    let parsed = Url::parse(&info.download_url).map_err(|_| "آدرس دانلود نامعتبر است.".to_string())?;
    if !is_trusted_github_url(&parsed) {
        return Err("آدرس دانلود فایل آپدیت تایید نشد.".to_string());
    }

    ensure_nomedia_marker(&app_workspace_root());
    let dir = updates_root();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("امکان ساخت پوشه آپدیت وجود ندارد: {e}"))?;
    harden_dir_perms(&dir);

    // Clean older cached APK files before downloading the new update
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                let _ = std::fs::remove_file(p);
            }
        }
    }

    let safe_name = sanitize_apk_filename(&info.version, &info.asset_name);
    let tmp_path = dir.join(format!("{safe_name}.tmp"));
    let final_path = dir.join(&safe_name);

    let client = build_updater_client(use_doh, proxy, insecure, 300)?;
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("application/octet-stream"));
    if let Ok(ua) = HeaderValue::from_str(&format!("TG-Downloader/{APP_VERSION}")) {
        headers.insert(USER_AGENT, ua);
    }

    let mut resp = client
        .get(&info.download_url)
        .headers(headers)
        .send()
        .await
        .map_err(|e| format!("خطا در اتصال برای دانلود آپدیت: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("دانلود آپدیت ناموفق بود: HTTP {}", resp.status()));
    }

    let total_bytes = resp
        .content_length()
        .filter(|&n| n > 0)
        .unwrap_or(info.size_bytes);
    on_progress(0, total_bytes);

    let mut file = tokio::fs::File::create(&tmp_path)
        .await
        .map_err(|e| format!("خطا در ایجاد فایل موقت آپدیت: {e}"))?;

    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut header_magic = [0u8; 4];
    let mut magic_filled = 0usize;
    let mut last_reported: u64 = 0;

    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("خطا حین دریافت فایل آپدیت: {e}"))?
    {
        if chunk.is_empty() {
            continue;
        }
        if magic_filled < 4 {
            let take = (4 - magic_filled).min(chunk.len());
            header_magic[magic_filled..magic_filled + take].copy_from_slice(&chunk[..take]);
            magic_filled += take;
            if magic_filled == 4 && header_magic != [0x50, 0x4B, 0x03, 0x04] {
                let _ = tokio::fs::remove_file(&tmp_path).await;
                return Err("فایل دریافت‌شده یک بسته APK معتبر نیست (ممکن است صفحه فیلترینگ باشد).".to_string());
            }
        }

        hasher.update(&chunk);
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("خطا در نوشتن فایل آپدیت: {e}"))?;
        downloaded = downloaded.saturating_add(chunk.len() as u64);

        if downloaded.saturating_sub(last_reported) >= 128 * 1024 || downloaded == total_bytes {
            last_reported = downloaded;
            on_progress(downloaded, total_bytes);
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("خطا در نهایی‌سازی فایل آپدیت: {e}"))?;
    drop(file);
    on_progress(downloaded, total_bytes.max(downloaded));

    if downloaded < 100_000 || (info.size_bytes > 0 && downloaded != info.size_bytes) {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err("حجم فایل آپدیت دانلودشده با نسخه اصلی مطابقت ندارد.".to_string());
    }

    if let Some(ref expected_hex) = info.sha256_expected {
        let actual_hex: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if actual_hex != *expected_hex {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err("بررسی امنیتی SHA-256 فایل آپدیت ناموفق بود؛ فایل حذف شد.".to_string());
        }
    }

    tokio::fs::rename(&tmp_path, &final_path)
        .await
        .map_err(|e| format!("خطا در ذخیره‌سازی فایل نهایی آپدیت: {e}"))?;
    harden_file_perms(&final_path);

    Ok(final_path)
}

#[cfg(target_os = "android")]
pub fn trigger_apk_install(apk_path: &Path) -> Result<String, String> {
    use jni::objects::{JObject, JString, JValue};

    let android_ctx = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(android_ctx.vm().cast()) }
        .map_err(|e| format!("خطا در دسترسی به JVM اندروید: {e}"))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| format!("خطا در اتصال به ترد اندروید: {e}"))?;

    let context_obj = unsafe { JObject::from_raw(android_ctx.context().cast()) };

    let pkg_jobj = env
        .call_method(&context_obj, "getPackageName", "()Ljava/lang/String;", &[])
        .and_then(|v| v.l())
        .map_err(|e| {
            let _ = env.exception_clear();
            format!("خطا در دریافت نام پکیج برنامه: {e}")
        })?;
    let pkg_jstr = JString::from(pkg_jobj);
    let pkg_name: String = env
        .get_string(&pkg_jstr)
        .map_err(|e| format!("خطا در خواندن نام پکیج: {e}"))?
        .into();

    // Android 8.0+ (API 26) unknown-app-sources permission check
    let sdk_int = env
        .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")
        .and_then(|v| v.i())
        .unwrap_or(0);

    if sdk_int >= 26
        && let Ok(pm_val) = env.call_method(
            &context_obj,
            "getPackageManager",
            "()Landroid/content/pm/PackageManager;",
            &[],
        )
        && let Ok(pm_obj) = pm_val.l()
    {
        let can_install = env
            .call_method(&pm_obj, "canRequestPackageInstalls", "()Z", &[])
            .and_then(|v| v.z())
            .unwrap_or(true);

        if !can_install {
            let _ = env.exception_clear();
            let action_str = env
                .new_string("android.settings.MANAGE_UNKNOWN_APP_SOURCES")
                .map_err(|e| e.to_string())?;
            let action_obj: JObject = action_str.into();
            let intent_obj = env
                .new_object(
                    "android/content/Intent",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&action_obj)],
                )
                .map_err(|e| format!("خطا در ساخت Intent تنظیمات: {e}"))?;

            let uri_str = env
                .new_string(format!("package:{pkg_name}"))
                .map_err(|e| e.to_string())?;
            let uri_arg: JObject = uri_str.into();
            if let Ok(uri_val) = env.call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&uri_arg)],
            ) && let Ok(uri_obj) = uri_val.l()
            {
                let _ = env.call_method(
                    &intent_obj,
                    "setData",
                    "(Landroid/net/Uri;)Landroid/content/Intent;",
                    &[JValue::Object(&uri_obj)],
                );
            }
            let _ = env.call_method(
                &intent_obj,
                "addFlags",
                "(I)Landroid/content/Intent;",
                &[JValue::Int(0x1000_0000_i32)],
            );
            let _ = env.call_method(
                &context_obj,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&intent_obj)],
            );
            let _ = env.exception_clear();
            return Err("لطفاً مجوز «نصب از منابع ناشناس» را برای TG Downloader فعال کنید و سپس دوباره دکمه «نصب آپدیت» را بزنید.".to_string());
        }
    }

    let path_str = env
        .new_string(apk_path.to_string_lossy().as_ref())
        .map_err(|e| e.to_string())?;
    let path_obj: JObject = path_str.into();
    let file_obj = env
        .new_object(
            "java/io/File",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&path_obj)],
        )
        .map_err(|e| {
            let _ = env.exception_clear();
            format!("خطا در باز کردن فایل APK: {e}")
        })?;

    let authority_str = env
        .new_string(format!("{pkg_name}.fileprovider"))
        .map_err(|e| e.to_string())?;
    let authority_obj: JObject = authority_str.into();
    let uri_obj = env
        .call_static_method(
            "androidx/core/content/FileProvider",
            "getUriForFile",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/io/File;)Landroid/net/Uri;",
            &[
                JValue::Object(&context_obj),
                JValue::Object(&authority_obj),
                JValue::Object(&file_obj),
            ],
        )
        .and_then(|v| v.l())
        .map_err(|e| {
            let _ = env.exception_clear();
            format!("خطا در ایجاد FileProvider URI: {e}")
        })?;

    let action_view = env
        .new_string("android.intent.action.VIEW")
        .map_err(|e| e.to_string())?;
    let action_view_obj: JObject = action_view.into();
    let intent_obj = env
        .new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&action_view_obj)],
        )
        .map_err(|e| {
            let _ = env.exception_clear();
            format!("خطا در ساخت Intent نصب: {e}")
        })?;

    let mime_str = env
        .new_string("application/vnd.android.package-archive")
        .map_err(|e| e.to_string())?;
    let mime_obj: JObject = mime_str.into();
    env.call_method(
        &intent_obj,
        "setDataAndType",
        "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(&uri_obj), JValue::Object(&mime_obj)],
    )
    .map_err(|e| {
        let _ = env.exception_clear();
        format!("خطا در تنظیم نوع بسته APK: {e}")
    })?;

    // FLAG_GRANT_READ_URI_PERMISSION (0x1) | FLAG_ACTIVITY_NEW_TASK (0x10000000)
    env.call_method(
        &intent_obj,
        "addFlags",
        "(I)Landroid/content/Intent;",
        &[JValue::Int(0x1000_0001_i32)],
    )
    .map_err(|e| {
        let _ = env.exception_clear();
        format!("خطا در تنظیم پرچم‌های دسترسی نصب: {e}")
    })?;

    env.call_method(
        &context_obj,
        "startActivity",
        "(Landroid/content/Intent;)V",
        &[JValue::Object(&intent_obj)],
    )
    .map_err(|e| {
        let _ = env.exception_clear();
        format!("امکان اجرای نصب‌کننده اندروید وجود ندارد: {e}")
    })?;

    Ok("پنجره نصب نسخه جدید اندروید باز شد.".to_string())
}

#[cfg(not(target_os = "android"))]
pub fn trigger_apk_install(apk_path: &Path) -> Result<String, String> {
    Ok(format!(
        "فایل APK دانلود و تایید شد: {}",
        apk_path.display()
    ))
}
