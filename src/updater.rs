use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use reqwest::header::{ACCEPT, ACCEPT_LANGUAGE, HeaderMap, HeaderValue, HOST, REFERER, USER_AGENT};
use reqwest::{Client, Proxy};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use url::Url;

use crate::downloader::{
    BROWSER_PROFILES, BrowserProfile, EdgeDnsResolver, FALLBACK_GOOGLE_IPS,
    build_client_with_timeouts, doh_resolve_ipv4, is_safe_remote_url, normalize_proxy_url,
    probe_and_rank_edge_ips, translate_goog_host,
};
use crate::storage::{
    app_workspace_root, ensure_nomedia_marker, harden_dir_perms, harden_file_perms, updates_root,
};

const DIRECT_CONNECT_DEADLINE_SECS: u64 = 12;
const CORE_CONNECT_DEADLINE_SECS: u64 = 14;
const STREAM_CHUNK_STALL_SECS: u64 = 18;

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
    connect_secs: u64,
    timeout_secs: u64,
) -> Result<Client, String> {
    let norm_proxy = normalize_proxy_url(proxy);
    let seed: HashMap<String, Vec<SocketAddr>> = HashMap::new();
    let resolver = Arc::new(EdgeDnsResolver::new(seed, use_doh, norm_proxy, insecure));
    build_client_with_timeouts(proxy, insecure, resolver, false, connect_secs, timeout_secs)
}

fn build_no_redirect_pinned_client(
    proxy: &str,
    insecure: bool,
    use_doh: bool,
    seed: HashMap<String, Vec<SocketAddr>>,
    http1_only: bool,
    timeout_secs: u64,
) -> Result<Client, String> {
    let norm_proxy = normalize_proxy_url(proxy);
    let resolver = Arc::new(EdgeDnsResolver::new(seed, use_doh, norm_proxy.clone(), insecure));
    let mut builder = Client::builder()
        .connect_timeout(Duration::from_secs(CORE_CONNECT_DEADLINE_SECS))
        .timeout(Duration::from_secs(timeout_secs))
        .tcp_nodelay(true)
        .tcp_keepalive(Some(Duration::from_secs(30)))
        .redirect(reqwest::redirect::Policy::none())
        .dns_resolver(resolver)
        .danger_accept_invalid_certs(insecure);
    builder = if http1_only {
        builder.http1_only()
    } else {
        builder.http2_adaptive_window(true)
    };
    if !norm_proxy.is_empty() {
        let p = Proxy::all(&norm_proxy)
            .map_err(|e| format!("آدرس پراکسی نامعتبر است '{norm_proxy}': {e}"))?;
        builder = builder.proxy(p);
    }
    builder
        .build()
        .map_err(|e| format!("خطا در ساخت کلاینت هسته: {e}"))
}

fn apply_browser_profile_headers(
    headers: &mut HeaderMap,
    profile: BrowserProfile,
    host_override: Option<&str>,
    accept_val: &'static str,
) {
    if let Ok(ua) = HeaderValue::from_str(profile.ua) {
        headers.insert(USER_AGENT, ua);
    }
    headers.insert(ACCEPT, HeaderValue::from_static(accept_val));
    headers.insert(
        ACCEPT_LANGUAGE,
        HeaderValue::from_static("en-US,en;q=0.9,fa;q=0.8"),
    );
    headers.insert("sec-ch-ua", HeaderValue::from_static(profile.sec_ch_ua));
    headers.insert(
        "sec-ch-ua-mobile",
        HeaderValue::from_static(profile.sec_ch_ua_mobile),
    );
    headers.insert(
        "sec-ch-ua-platform",
        HeaderValue::from_static(profile.sec_ch_ua_platform),
    );
    if let Some(h) = host_override
        && let Ok(hv) = HeaderValue::from_str(h)
    {
        headers.insert(HOST, hv);
        headers.insert(REFERER, HeaderValue::from_static("https://translate.google.com/"));
    }
}

async fn discover_updater_edge_pools(
    proxy: &str,
    insecure: bool,
) -> (Vec<IpAddr>, Vec<IpAddr>, Vec<IpAddr>, Vec<IpAddr>) {
    let (gg_doh, api_tr_doh, gh_tr_doh, api_gh_doh, gh_doh) = tokio::join!(
        doh_resolve_ipv4("www.google.com", proxy, insecure),
        doh_resolve_ipv4("api-github-com.translate.goog", proxy, insecure),
        doh_resolve_ipv4("github-com.translate.goog", proxy, insecure),
        doh_resolve_ipv4("api.github.com", proxy, insecure),
        doh_resolve_ipv4("github.com", proxy, insecure),
    );

    let mut google_candidates = Vec::new();
    for ip in gg_doh.into_iter().chain(api_tr_doh.iter().copied()).chain(gh_tr_doh.iter().copied()) {
        if !google_candidates.contains(&ip) {
            google_candidates.push(ip);
        }
    }
    for &s in FALLBACK_GOOGLE_IPS {
        if let Ok(ip) = s.parse::<IpAddr>()
            && !google_candidates.contains(&ip)
        {
            google_candidates.push(ip);
        }
    }

    let has_proxy = !proxy.trim().is_empty();
    let ranked_google = probe_and_rank_edge_ips(google_candidates, has_proxy).await;
    let mut translate_ips = api_tr_doh;
    for ip in gh_tr_doh {
        if !translate_ips.contains(&ip) {
            translate_ips.push(ip);
        }
    }
    (ranked_google, translate_ips, api_gh_doh, gh_doh)
}

fn parse_release_json(raw_text: &str) -> Result<Option<ReleaseInfo>, String> {
    let json: serde_json::Value = serde_json::from_str(raw_text)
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

    let asset =
        chosen.ok_or_else(|| "فایل APK سازگار با دستگاه شما در ریلیز یافت نشد.".to_string())?;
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

async fn check_release_html_via_google_edge(
    client: &Client,
    profile: BrowserProfile,
) -> Result<Option<ReleaseInfo>, String> {
    let latest_url = format!(
        "https://www.google.com/{GITHUB_REPO}/releases/latest?_x_tr_sl=auto&_x_tr_tl=en&_x_tr_pto=wapp"
    );
    let mut h1 = HeaderMap::new();
    apply_browser_profile_headers(
        &mut h1,
        profile,
        Some("github-com.translate.goog"),
        "text/html,application/xhtml+xml,*/*;q=0.8",
    );
    let resp = client
        .get(&latest_url)
        .headers(h1)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let loc = resp
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let tag_part = loc
        .split("/releases/tag/")
        .nth(1)
        .unwrap_or("")
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if tag_part.is_empty() {
        return Err("تگ آخرین نسخه در پاسخ HTML یافت نشد.".to_string());
    }
    if !is_newer_version(&tag_part, APP_VERSION) {
        return Ok(None);
    }

    let assets_url = format!(
        "https://www.google.com/{GITHUB_REPO}/releases/expanded_assets/{tag_part}?_x_tr_sl=auto&_x_tr_tl=en&_x_tr_pto=wapp"
    );
    let mut h2 = HeaderMap::new();
    apply_browser_profile_headers(
        &mut h2,
        profile,
        Some("github-com.translate.goog"),
        "text/html,*/*;q=0.8",
    );
    let body = client
        .get(&assets_url)
        .headers(h2)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .text()
        .await
        .map_err(|e| e.to_string())?;

    let mut chosen_name: Option<String> = None;
    for candidate in preferred_apk_names() {
        if body.contains(candidate) {
            chosen_name = Some((*candidate).to_string());
            break;
        }
    }
    let asset_name = chosen_name.ok_or_else(|| "فایل APK سازگار در صفحه نسخه یافت نشد.".to_string())?;

    let mut sha256_expected = None;
    if let Some(pos) = body.find(&format!("digest for {asset_name}")) {
        let slice = &body[pos..body.len().min(pos + 240)];
        if let Some(sidx) = slice.find("sha256:") {
            let hex: String = slice[sidx + 7..]
                .chars()
                .take(64)
                .collect::<String>()
                .to_ascii_lowercase();
            if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                sha256_expected = Some(hex);
            }
        }
    }

    Ok(Some(ReleaseInfo {
        version: tag_part.clone(),
        title: format!("TG Downloader {tag_part}"),
        notes: "دریافت اطلاعات نسخه از طریق تونل ضدفیلتر هسته انجام شد.".to_string(),
        published_at: String::new(),
        asset_name: asset_name.clone(),
        download_url: format!(
            "https://github.com/{GITHUB_REPO}/releases/download/{tag_part}/{asset_name}"
        ),
        size_bytes: 0,
        sha256_expected,
        html_url: format!("https://github.com/{GITHUB_REPO}/releases/tag/{tag_part}"),
    }))
}

pub async fn check_for_update(
    use_doh: bool,
    proxy: &str,
    insecure: bool,
) -> Result<Option<ReleaseInfo>, String> {
    let api_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let mut direct_err = String::new();

    // Stage 1: Direct GitHub with fast 12s deadline so blocked ISPs trigger core fallback promptly
    if let Ok(direct_client) = build_updater_client(
        use_doh,
        proxy,
        insecure,
        DIRECT_CONNECT_DEADLINE_SECS,
        DIRECT_CONNECT_DEADLINE_SECS,
    ) {
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, HeaderValue::from_static("application/vnd.github+json"));
        if let Ok(ua) = HeaderValue::from_str(&format!("TG-Downloader/{APP_VERSION}")) {
            headers.insert(USER_AGENT, ua);
        }

        match direct_client.get(&api_url).headers(headers).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(raw_text) = resp.text().await
                    && let Ok(parsed) = parse_release_json(&raw_text)
                {
                    return Ok(parsed);
                }
            }
            Ok(resp) => {
                direct_err = format!("HTTP {}", resp.status());
            }
            Err(e) => {
                direct_err = e.to_string();
            }
        }
    }

    // Stage 2: Core Anti-Filtering Engine (6-DoH discovery + Anycast Google Edge VIP domain fronting + rotation)
    let (google_ips, translate_ips, api_gh_ips, _) = discover_updater_edge_pools(proxy, insecure).await;
    let norm_proxy = normalize_proxy_url(proxy);
    let mut last_err = direct_err;

    // 2A) Google Edge VIP Domain Fronting (www.google.com + Host: api-github-com.translate.goog)
    let masked_api_url = format!(
        "https://www.google.com/repos/{GITHUB_REPO}/releases/latest?_x_tr_sl=auto&_x_tr_tl=en&_x_tr_pto=wapp"
    );
    for (idx, &edge_ip) in google_ips.iter().take(4).enumerate() {
        let mut seed = HashMap::new();
        seed.insert("www.google.com".to_string(), vec![SocketAddr::new(edge_ip, 0)]);
        let resolver = Arc::new(EdgeDnsResolver::new(seed, use_doh, norm_proxy.clone(), insecure));
        let http1 = idx >= 2;
        if let Ok(c) = build_client_with_timeouts(
            proxy,
            insecure,
            resolver,
            http1,
            CORE_CONNECT_DEADLINE_SECS,
            18,
        ) {
            let profile = BROWSER_PROFILES[idx % BROWSER_PROFILES.len()];
            let mut headers = HeaderMap::new();
            apply_browser_profile_headers(
                &mut headers,
                profile,
                Some("api-github-com.translate.goog"),
                "application/json, text/plain, */*",
            );
            match c.get(&masked_api_url).headers(headers).send().await {
                Ok(resp) if resp.status().is_success() => {
                    if let Ok(raw) = resp.text().await
                        && let Ok(parsed) = parse_release_json(&raw)
                    {
                        return Ok(parsed);
                    }
                }
                Ok(resp) => last_err = format!("Edge HTTP {}", resp.status()),
                Err(e) => last_err = e.to_string(),
            }
        }
    }

    // 2B) Translate Direct via DoH
    if !translate_ips.is_empty() {
        let mut seed = HashMap::new();
        seed.insert(
            "api-github-com.translate.goog".to_string(),
            translate_ips.iter().map(|&ip| SocketAddr::new(ip, 0)).collect(),
        );
        let resolver = Arc::new(EdgeDnsResolver::new(seed, true, norm_proxy.clone(), insecure));
        if let Ok(c) = build_client_with_timeouts(
            proxy,
            insecure,
            resolver,
            true,
            CORE_CONNECT_DEADLINE_SECS,
            18,
        ) {
            let mut headers = HeaderMap::new();
            apply_browser_profile_headers(
                &mut headers,
                BROWSER_PROFILES[0],
                None,
                "application/json, */*",
            );
            let tr_url = format!(
                "https://api-github-com.translate.goog/repos/{GITHUB_REPO}/releases/latest?_x_tr_sl=auto&_x_tr_tl=en&_x_tr_pto=wapp"
            );
            if let Ok(resp) = c.get(&tr_url).headers(headers).send().await
                && resp.status().is_success()
                && let Ok(raw) = resp.text().await
                && let Ok(parsed) = parse_release_json(&raw)
            {
                return Ok(parsed);
            }
        }
    }

    // 2C) Direct api.github.com via DoH-resolved IPs + HTTP/1.1 DPI fallback
    for (idx, &ip) in api_gh_ips.iter().take(3).enumerate() {
        let mut seed = HashMap::new();
        seed.insert("api.github.com".to_string(), vec![SocketAddr::new(ip, 0)]);
        let resolver = Arc::new(EdgeDnsResolver::new(seed, true, norm_proxy.clone(), insecure));
        if let Ok(c) = build_client_with_timeouts(
            proxy,
            insecure,
            resolver,
            true,
            CORE_CONNECT_DEADLINE_SECS,
            18,
        ) {
            let mut headers = HeaderMap::new();
            apply_browser_profile_headers(
                &mut headers,
                BROWSER_PROFILES[idx % BROWSER_PROFILES.len()],
                None,
                "application/vnd.github+json",
            );
            if let Ok(resp) = c.get(&api_url).headers(headers).send().await
                && resp.status().is_success()
                && let Ok(raw) = resp.text().await
                && let Ok(parsed) = parse_release_json(&raw)
            {
                return Ok(parsed);
            }
        }
    }

    // 2D) Web Releases HTML fallback via Google Edge Domain Fronting (bypasses GitHub API rate limits)
    for (idx, &edge_ip) in google_ips.iter().take(2).enumerate() {
        let mut seed = HashMap::new();
        seed.insert("www.google.com".to_string(), vec![SocketAddr::new(edge_ip, 0)]);
        if let Ok(no_redir) =
            build_no_redirect_pinned_client(proxy, insecure, true, seed, idx > 0, 18)
            && let Ok(res) =
                check_release_html_via_google_edge(&no_redir, BROWSER_PROFILES[idx % BROWSER_PROFILES.len()]).await
        {
            return Ok(res);
        }
    }

    Err(format!(
        "بررسی نسخه جدید هم از مسیر مستقیم و هم از موتور ضدفیلتر هسته ناموفق بود: {last_err}"
    ))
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

/// Extracts any pending Java exception description cleanly and clears the JVM exception state.
#[cfg(target_os = "android")]
fn take_jni_exception(env: &mut jni::JNIEnv<'_>) -> Option<String> {
    if !env.exception_check().unwrap_or(false) {
        return None;
    }
    let exc = env.exception_occurred().ok();
    let _ = env.exception_clear();
    let exc_obj = exc?;
    let desc = env
        .call_method(&exc_obj, "toString", "()Ljava/lang/String;", &[])
        .and_then(|v| v.l())
        .ok()
        .and_then(|jobj| {
            let jstr = jni::objects::JString::from(jobj);
            env.get_string(&jstr).ok().map(String::from)
        });
    let _ = env.exception_clear();
    desc
}

#[cfg(target_os = "android")]
fn android_cache_updates_dir(
    env: &mut jni::JNIEnv<'_>,
    context_obj: &jni::objects::JObject<'_>,
) -> Option<PathBuf> {
    let dir_obj = env
        .call_method(context_obj, "getCacheDir", "()Ljava/io/File;", &[])
        .and_then(|v| v.l())
        .ok()?;
    let path_obj = env
        .call_method(&dir_obj, "getAbsolutePath", "()Ljava/lang/String;", &[])
        .and_then(|v| v.l())
        .ok()?;
    let jstr = jni::objects::JString::from(path_obj);
    let cache_root: String = env.get_string(&jstr).ok().map(String::from)?;
    Some(PathBuf::from(cache_root).join("apk_update"))
}

/// Deletes temporary/corrupt installer files and any APK whose version is already installed (`<= APP_VERSION`).
pub fn cleanup_stale_apks() {
    let dir = updates_root();
    if let Ok(entries) = std::fs::read_dir(&dir) {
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

    #[cfg(target_os = "android")]
    {
        let android_ctx = ndk_context::android_context();
        if let Ok(vm) = unsafe { jni::JavaVM::from_raw(android_ctx.vm().cast()) }
            && let Ok(mut env) = vm.attach_current_thread()
        {
            let context_obj = unsafe { jni::objects::JObject::from_raw(android_ctx.context().cast()) };
            if let Some(cache_dir) = android_cache_updates_dir(&mut env, &context_obj)
                && let Ok(entries) = std::fs::read_dir(&cache_dir)
            {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_file() {
                        continue;
                    }
                    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    let file_ver = fname.split("-tg-downloader").next().unwrap_or("");
                    if fname.ends_with(".tmp")
                        || !fname.ends_with(".apk")
                        || file_ver.is_empty()
                        || !is_newer_version(file_ver, APP_VERSION)
                    {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }
            let _ = env.exception_clear();
        }
    }
}

async fn stream_apk_response(
    mut resp: reqwest::Response,
    tmp_path: &Path,
    info: &ReleaseInfo,
    on_progress: &mut impl FnMut(u64, u64),
) -> Result<(), String> {
    if !resp.status().is_success() {
        return Err(format!("دانلود آپدیت ناموفق بود: HTTP {}", resp.status()));
    }

    let total_bytes = resp
        .content_length()
        .filter(|&n| n > 0)
        .unwrap_or(info.size_bytes);
    on_progress(0, total_bytes);

    let mut file = tokio::fs::File::create(tmp_path)
        .await
        .map_err(|e| format!("خطا در ایجاد فایل موقت آپدیت: {e}"))?;

    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut header_magic = [0u8; 4];
    let mut magic_filled = 0usize;
    let mut last_reported: u64 = 0;

    loop {
        let next_res = tokio::time::timeout(
            Duration::from_secs(STREAM_CHUNK_STALL_SECS),
            resp.chunk(),
        )
        .await;
        let chunk_opt = match next_res {
            Ok(Ok(c)) => c,
            Ok(Err(e)) => {
                let _ = tokio::fs::remove_file(tmp_path).await;
                return Err(format!("خطا حین دریافت فایل آپدیت: {e}"));
            }
            Err(_) => {
                let _ = tokio::fs::remove_file(tmp_path).await;
                return Err("توقف بیش از حد حین دریافت فایل آپدیت (Timeout)".to_string());
            }
        };
        let Some(chunk) = chunk_opt else {
            break;
        };
        if chunk.is_empty() {
            continue;
        }
        if magic_filled < 4 {
            let take = (4 - magic_filled).min(chunk.len());
            header_magic[magic_filled..magic_filled + take].copy_from_slice(&chunk[..take]);
            magic_filled += take;
            if magic_filled == 4 && header_magic != [0x50, 0x4B, 0x03, 0x04] {
                let _ = tokio::fs::remove_file(tmp_path).await;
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
        let _ = tokio::fs::remove_file(tmp_path).await;
        return Err("حجم فایل آپدیت دانلودشده با نسخه اصلی مطابقت ندارد.".to_string());
    }

    if let Some(ref expected_hex) = info.sha256_expected {
        let actual_hex: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if actual_hex != *expected_hex {
            let _ = tokio::fs::remove_file(tmp_path).await;
            return Err("بررسی امنیتی SHA-256 فایل آپدیت ناموفق بود؛ فایل حذف شد.".to_string());
        }
    }

    Ok(())
}

/// Resolves github.com/releases/download -> signed CDN URL using Google Edge VIP domain fronting
/// when direct github.com is blocked or stalled.
async fn resolve_signed_cdn_url_via_edge(
    download_url: &str,
    google_ips: &[IpAddr],
    proxy: &str,
    insecure: bool,
) -> Option<String> {
    let parsed = Url::parse(download_url).ok()?;
    let orig_host = parsed.host_str()?.to_string();
    let translated_host = translate_goog_host(&orig_host);

    let mut hop_url = parsed.clone();
    let _ = hop_url.set_host(Some("www.google.com"));
    let _ = hop_url.set_port(None);
    let mut query = hop_url.query().unwrap_or("").to_string();
    if !query.is_empty() {
        query.push('&');
    }
    query.push_str("_x_tr_sl=auto&_x_tr_tl=en&_x_tr_pto=wapp");
    hop_url.set_query(Some(&query));

    let norm_proxy = normalize_proxy_url(proxy);
    let mut current_url = hop_url.to_string();
    let mut current_host = translated_host;

    for (step, &edge_ip) in google_ips.iter().take(3).enumerate() {
        let mut seed = HashMap::new();
        seed.insert("www.google.com".to_string(), vec![SocketAddr::new(edge_ip, 0)]);
        let Ok(c) = build_no_redirect_pinned_client(proxy, insecure, true, seed, step > 0, 14) else {
            continue;
        };
        let mut headers = HeaderMap::new();
        apply_browser_profile_headers(
            &mut headers,
            BROWSER_PROFILES[step % BROWSER_PROFILES.len()],
            Some(&current_host),
            "*/*",
        );
        let Ok(resp) = c.get(&current_url).headers(headers).send().await else {
            continue;
        };
        let Some(loc) = resp.headers().get("location").and_then(|v| v.to_str().ok()) else {
            continue;
        };
        let Ok(loc_url) = Url::parse(loc) else {
            continue;
        };
        if !is_safe_remote_url(&loc_url) {
            return None;
        }
        let loc_host = loc_url.host_str().unwrap_or("").to_ascii_lowercase();
        if loc_host.ends_with(".translate.goog") {
            let mut next_u = loc_url.clone();
            let _ = next_u.set_host(Some("www.google.com"));
            let _ = next_u.set_port(None);
            current_url = next_u.to_string();
            current_host = loc_host;
            // Follow next hop once to get direct release-assets.githubusercontent.com signed URL
            let mut seed2 = HashMap::new();
            seed2.insert("www.google.com".to_string(), vec![SocketAddr::new(edge_ip, 0)]);
            let _ = norm_proxy;
            if let Ok(c2) = build_no_redirect_pinned_client(proxy, insecure, true, seed2, false, 14) {
                let mut h2 = HeaderMap::new();
                apply_browser_profile_headers(&mut h2, BROWSER_PROFILES[0], Some(&current_host), "*/*");
                if let Ok(r2) = c2.get(&current_url).headers(h2).send().await
                    && let Some(loc2) = r2.headers().get("location").and_then(|v| v.to_str().ok())
                    && let Ok(u2) = Url::parse(loc2)
                    && is_trusted_github_url(&u2)
                {
                    return Some(loc2.to_string());
                }
            }
        } else if is_trusted_github_url(&loc_url) {
            return Some(loc.to_string());
        }
    }
    None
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

    let mut direct_err = String::new();

    // Stage 1: Direct download with 14s connect/header deadline
    if let Ok(client) = build_updater_client(use_doh, proxy, insecure, 12, 240) {
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, HeaderValue::from_static("application/octet-stream"));
        if let Ok(ua) = HeaderValue::from_str(&format!("TG-Downloader/{APP_VERSION}")) {
            headers.insert(USER_AGENT, ua);
        }

        match tokio::time::timeout(
            Duration::from_secs(14),
            client.get(&info.download_url).headers(headers).send(),
        )
        .await
        {
            Ok(Ok(resp)) => {
                match stream_apk_response(resp, &tmp_path, info, &mut on_progress).await {
                    Ok(()) => {
                        tokio::fs::rename(&tmp_path, &final_path)
                            .await
                            .map_err(|e| format!("خطا در ذخیره‌سازی فایل نهایی آپدیت: {e}"))?;
                        harden_file_perms(&final_path);
                        return Ok(final_path);
                    }
                    Err(e) => direct_err = e,
                }
            }
            Ok(Err(e)) => direct_err = e.to_string(),
            Err(_) => {
                direct_err = "اتصال مستقیم به گیت‌هاب بیش از ۱۴ ثانیه طول کشید.".to_string();
            }
        }
    }

    // Stage 2: Core Anti-Filtering Engine fallback (6-DoH discovery + Google Edge redirect unwrap + CDN IP rotation + HTTP/1.1)
    let _ = tokio::fs::remove_file(&tmp_path).await;
    let (google_ips, _, _, gh_ips) = discover_updater_edge_pools(proxy, insecure).await;
    let norm_proxy = normalize_proxy_url(proxy);

    // Resolve the actual signed Azure/CDN download URL via Google Edge VIP if possible
    let resolved_cdn_url = resolve_signed_cdn_url_via_edge(&info.download_url, &google_ips, proxy, insecure)
        .await
        .unwrap_or_else(|| info.download_url.clone());

    let cdn_host = Url::parse(&resolved_cdn_url)
        .ok()
        .and_then(|u| u.host_str().map(|s| s.to_string()))
        .unwrap_or_else(|| "github.com".to_string());

    let cdn_ips = if cdn_host == "github.com" {
        gh_ips.clone()
    } else {
        doh_resolve_ipv4(&cdn_host, proxy, insecure).await
    };

    let mut attempts: Vec<(String, Option<String>, Option<(String, IpAddr)>, bool)> = Vec::new();
    // Attempt 1: Signed CDN URL across every DoH-resolved IP (HTTP/2 then HTTP/1.1)
    for &ip in cdn_ips.iter().take(4) {
        attempts.push((
            resolved_cdn_url.clone(),
            None,
            Some((cdn_host.clone(), ip)),
            false,
        ));
        attempts.push((
            resolved_cdn_url.clone(),
            None,
            Some((cdn_host.clone(), ip)),
            true,
        ));
    }
    // Attempt 2: Direct info.download_url across DoH-resolved github.com IPs with HTTP/1.1
    for &ip in gh_ips.iter().take(2) {
        attempts.push((
            info.download_url.clone(),
            None,
            Some(("github.com".to_string(), ip)),
            true,
        ));
    }
    // Attempt 3: Edge VIP Google Masked fallback on the target URL
    if let Ok(mut u) = Url::parse(&resolved_cdn_url)
        && let Some(h) = u.host_str().map(|s| s.to_string())
        && let Some(&edge_ip) = google_ips.first()
    {
        let th = translate_goog_host(&h);
        let _ = u.set_host(Some("www.google.com"));
        let _ = u.set_port(None);
        attempts.push((
            u.to_string(),
            Some(th),
            Some(("www.google.com".to_string(), edge_ip)),
            false,
        ));
    }

    let mut last_err = direct_err;
    for (idx, (url, host_override, pin_pair, http1)) in attempts.into_iter().enumerate() {
        let mut seed = HashMap::new();
        if let Some((pin_host, pin_ip)) = pin_pair {
            seed.insert(pin_host, vec![SocketAddr::new(pin_ip, 0)]);
        }
        let resolver = Arc::new(EdgeDnsResolver::new(seed, true, norm_proxy.clone(), insecure));
        let Ok(c) = build_client_with_timeouts(proxy, insecure, resolver, http1, 14, 240) else {
            continue;
        };

        let profile = BROWSER_PROFILES[idx % BROWSER_PROFILES.len()];
        let mut headers = HeaderMap::new();
        apply_browser_profile_headers(
            &mut headers,
            profile,
            host_override.as_deref(),
            "application/octet-stream,application/vnd.android.package-archive,*/*;q=0.8",
        );

        let send_res = tokio::time::timeout(
            Duration::from_secs(15),
            c.get(&url).headers(headers).send(),
        )
        .await;
        match send_res {
            Ok(Ok(resp)) => {
                match stream_apk_response(resp, &tmp_path, info, &mut on_progress).await {
                    Ok(()) => {
                        tokio::fs::rename(&tmp_path, &final_path)
                            .await
                            .map_err(|e| format!("خطا در ذخیره‌سازی فایل نهایی آپدیت: {e}"))?;
                        harden_file_perms(&final_path);
                        return Ok(final_path);
                    }
                    Err(e) => last_err = e,
                }
            }
            Ok(Err(e)) => last_err = e.to_string(),
            Err(_) => last_err = "توقف اتصال در مسیر پشتیبان هسته (Timeout)".to_string(),
        }
        let _ = tokio::fs::remove_file(&tmp_path).await;
    }

    Err(format!(
        "دانلود آپدیت هم از مسیر مستقیم و هم از موتور ضدفیلتر هسته ناموفق بود: {last_err}"
    ))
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

    // Stage the verified APK directly inside Android's context.getCacheDir()/apk_update
    // so FileProvider's <cache-path path="." /> always resolves it cleanly on every ROM.
    let install_apk_path = if let Some(cache_dir) = android_cache_updates_dir(&mut env, &context_obj) {
        if std::fs::create_dir_all(&cache_dir).is_ok() {
            harden_dir_perms(&cache_dir);
            if let Ok(entries) = std::fs::read_dir(&cache_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file() {
                        let _ = std::fs::remove_file(p);
                    }
                }
            }
            let fname = apk_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("update.apk");
            let staged = cache_dir.join(fname);
            match std::fs::copy(apk_path, &staged) {
                Ok(_) => {
                    harden_file_perms(&staged);
                    staged
                }
                Err(_) => apk_path.to_path_buf(),
            }
        } else {
            apk_path.to_path_buf()
        }
    } else {
        apk_path.to_path_buf()
    };

    let path_str = env
        .new_string(install_apk_path.to_string_lossy().as_ref())
        .map_err(|e| e.to_string())?;
    let path_obj: JObject = path_str.into();
    let file_obj = env
        .new_object(
            "java/io/File",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&path_obj)],
        )
        .map_err(|e| {
            let detail = take_jni_exception(&mut env).unwrap_or_else(|| e.to_string());
            format!("خطا در باز کردن فایل APK: {detail}")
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
            let detail = take_jni_exception(&mut env).unwrap_or_else(|| e.to_string());
            format!("خطا در ایجاد FileProvider URI: {detail}")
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
