use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use md5::{Digest, Md5};
use regex::Regex;
use reqwest::header::{HeaderMap, HeaderValue, HOST, USER_AGENT};
use reqwest::{Client, Proxy, StatusCode};
use scraper::{Html, Selector};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use url::Url;

use crate::models::{ChannelArchive, DownloadConfig, MediaItem, MediaKind, PostItem};
use crate::storage::{channel_dir, load_archive, save_archive};

const BROWSER_UA: &str = "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";
const FALLBACK_GOOGLE_IPS: &[&str] = &[
    "216.239.38.120",
    "216.239.36.120",
    "216.239.34.120",
    "216.239.32.120",
];

static URL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:https?://)?(?:t\.me|telegram\.me)/(?:s/)?([a-zA-Z0-9_]{3,})(?:/\d+)?(?:\?.*)?$",
    )
    .unwrap()
});
static PLAIN_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_]{3,}$").unwrap());
static WS_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static BG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)background-image:\s*url\(\s*['"]?(https://[^'")\s]+)['"]?\s*\)"#).unwrap()
});
static SCRIPT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<script\b[^>]*>.*?</script>").unwrap());
static EVENT_ATTR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\s+on[a-z]+\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)"#).unwrap());
static JS_HREF_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)href\s*=\s*(['"])\s*javascript:[^'"]*\1"#).unwrap());
static REL_HREF_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\bhref\s*=\s*(['"])(/[^'"]*)\1"#).unwrap());
static ANCHOR_OPEN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<a\b([^>]*)>").unwrap());
static BR_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<br\s*/?>").unwrap());
static TAG_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());
static BEFORE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bbefore=(\d+)").unwrap());

static MAIN_SEL: LazyLock<Selector> = LazyLock::new(|| Selector::parse("main").unwrap());
static TITLE_SEL: LazyLock<Selector> = LazyLock::new(|| Selector::parse("title").unwrap());
static DESC_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".tgme_channel_info_description").unwrap());
static SUBS_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(".tgme_channel_info_counter .counter_value, .tgme_header_counter").unwrap()
});
static MORE_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("a.tme_messages_more").unwrap());
static WRAP_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("div.tgme_widget_message_wrap").unwrap());
static MSG_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("div.tgme_widget_message").unwrap());
static AUTHOR_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".tgme_widget_message_author").unwrap());
static FWD_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".tgme_widget_message_forwarded_from").unwrap());
static REPLY_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".tgme_widget_message_reply").unwrap());
static TIME_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("time[datetime]").unwrap());
static VIEWS_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".tgme_widget_message_views").unwrap());
static TEXT_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".tgme_widget_message_text").unwrap());
static STYLE_SEL: LazyLock<Selector> = LazyLock::new(|| Selector::parse("[style]").unwrap());
static IMG_SEL: LazyLock<Selector> = LazyLock::new(|| Selector::parse("img[src]").unwrap());
static VIDEO_SEL: LazyLock<Selector> = LazyLock::new(|| Selector::parse("video").unwrap());
static SOURCE_SEL: LazyLock<Selector> = LazyLock::new(|| Selector::parse("source[src]").unwrap());
static AUDIO_SEL: LazyLock<Selector> = LazyLock::new(|| Selector::parse("audio[src]").unwrap());

fn sanitize_post_html(raw: &str) -> String {
    let no_script = SCRIPT_RE.replace_all(raw, "");
    let no_events = EVENT_ATTR_RE.replace_all(&no_script, "");
    let no_js = JS_HREF_RE.replace_all(&no_events, r#"href=$1#$1"#);
    let abs_links = REL_HREF_RE.replace_all(&no_js, r#"href=$1https://t.me$2$1"#);
    ANCHOR_OPEN_RE
        .replace_all(&abs_links, |caps: &regex::Captures| {
            let attrs = &caps[1];
            if attrs.to_ascii_lowercase().contains("target=") {
                format!("<a{attrs}>")
            } else {
                format!(r#"<a{attrs} target="_blank" rel="noopener noreferrer">"#)
            }
        })
        .into_owned()
}

pub fn resolve_channel_id(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(caps) = URL_RE.captures(trimmed) {
        return caps.get(1).map(|m| m.as_str().to_string());
    }

    let plain = trimmed.trim_start_matches('@').trim_matches('/');
    if PLAIN_RE.is_match(plain) {
        Some(plain.to_string())
    } else {
        None
    }
}

fn build_client(
    cfg: &DownloadConfig,
    override_ip: Option<&str>,
    force_insecure: bool,
) -> Result<Client, String> {
    let mut builder = Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .pool_max_idle_per_host(8)
        .danger_accept_invalid_certs(cfg.insecure || force_insecure);

    if !cfg.proxy.trim().is_empty() {
        let proxy = Proxy::all(cfg.proxy.trim())
            .map_err(|e| format!("Invalid proxy URL '{}': {e}", cfg.proxy.trim()))?;
        builder = builder.proxy(proxy);
    }

    if !cfg.direct {
        let ip_str = override_ip.unwrap_or(cfg.google_ip.trim());
        let ip: IpAddr = ip_str
            .parse()
            .map_err(|e| format!("Invalid Google IP '{ip_str}': {e}"))?;
        builder = builder.resolve("www.google.com", SocketAddr::new(ip, 443));
    }

    builder
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))
}

fn is_retryable_status(status: StatusCode) -> bool {
    status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
}

async fn fetch_html_with_retry(
    client: &Client,
    url: &str,
    host_header: Option<&str>,
) -> Result<String, String> {
    let delays = [400u64, 1000];
    let mut last_err = String::new();

    for attempt in 0..=delays.len() {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(BROWSER_UA));
        if let Some(h) = host_header {
            if let Ok(hv) = HeaderValue::from_str(h) {
                headers.insert(HOST, hv);
            }
        }

        match client.get(url).headers(headers).send().await {
            Ok(resp) => {
                let status = resp.status();
                if status.is_success() {
                    match resp.text().await {
                        Ok(txt) => return Ok(txt),
                        Err(e) => last_err = format!("Failed reading body: {e}"),
                    }
                } else {
                    last_err = format!("HTTP {status}");
                    if !is_retryable_status(status) {
                        return Err(last_err);
                    }
                }
            }
            Err(e) => {
                last_err = e.to_string();
            }
        }

        if attempt < delays.len() {
            tokio::time::sleep(Duration::from_millis(delays[attempt])).await;
        }
    }

    Err(last_err)
}

struct ParsedPage {
    title: Option<String>,
    description: String,
    subscribers: String,
    posts: Vec<PostItem>,
    next_before: Option<i64>,
}

fn parse_page_posts(html: &str, channel_id: &str, include_media: bool) -> Result<ParsedPage, String> {
    let doc = Html::parse_document(html);

    if doc.select(&MAIN_SEL).next().is_none() {
        return Err(
            "محتوای کانال یافت نشد؛ ممکن است کانال خصوصی، نامعتبر یا مسدود باشد.".to_string(),
        );
    }

    let title = doc
        .select(&TITLE_SEL)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty());

    let description = doc
        .select(&DESC_SEL)
        .next()
        .map(|el| {
            let raw = el.text().collect::<String>();
            WS_RE.replace_all(raw.trim(), " ").to_string()
        })
        .unwrap_or_default();

    let subscribers = doc
        .select(&SUBS_SEL)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .unwrap_or_default();

    let mut next_before = doc
        .select(&MORE_SEL)
        .next()
        .and_then(|el| el.value().attr("data-before"))
        .and_then(|s| s.parse::<i64>().ok());

    if next_before.is_none() {
        if let Some(href) = doc
            .select(&MORE_SEL)
            .next()
            .and_then(|el| el.value().attr("href"))
        {
            next_before = BEFORE_RE
                .captures(href)
                .and_then(|c| c.get(1))
                .and_then(|m| m.as_str().parse::<i64>().ok());
        }
    }

    let mut posts = Vec::new();
    let mut min_id: Option<i64> = None;

    for wrap in doc.select(&WRAP_SEL) {
        let Some(msg_el) = wrap.select(&MSG_SEL).next() else {
            continue;
        };
        let Some(post_attr) = msg_el.value().attr("data-post") else {
            continue;
        };
        let Some(id) = post_attr
            .rsplit('/')
            .next()
            .and_then(|s| s.parse::<i64>().ok())
        else {
            continue;
        };

        min_id = Some(match min_id {
            Some(prev) => prev.min(id),
            None => id,
        });

        let author = wrap
            .select(&AUTHOR_SEL)
            .next()
            .map(|el| {
                let raw = el.text().collect::<String>();
                WS_RE.replace_all(raw.trim(), " ").to_string()
            })
            .unwrap_or_default();

        let forwarded_from = wrap
            .select(&FWD_SEL)
            .next()
            .map(|el| {
                let raw = el.text().collect::<String>();
                WS_RE.replace_all(raw.trim(), " ").to_string()
            })
            .unwrap_or_default();

        let reply_preview = wrap
            .select(&REPLY_SEL)
            .next()
            .map(|el| {
                let raw = el.text().collect::<String>();
                WS_RE.replace_all(raw.trim(), " ").to_string()
            })
            .unwrap_or_default();

        let datetime = wrap
            .select(&TIME_SEL)
            .next()
            .and_then(|el| el.value().attr("datetime"))
            .unwrap_or("")
            .to_string();

        let views = wrap
            .select(&VIEWS_SEL)
            .next()
            .map(|el| el.text().collect::<String>().trim().to_string())
            .unwrap_or_default();

        let (html_text, plain_text) = if let Some(tx_el) = wrap.select(&TEXT_SEL).next() {
            let safe_html = sanitize_post_html(&tx_el.inner_html());
            let with_nl = BR_RE.replace_all(&safe_html, "\n");
            let stripped = TAG_RE.replace_all(&with_nl, "");
            let decoded = html_escape::decode_html_entities(&stripped)
                .trim()
                .to_string();
            (safe_html, decoded)
        } else {
            (String::new(), String::new())
        };

        let mut seen_urls = Vec::<String>::new();
        let mut media = Vec::<MediaItem>::new();

        let mut push_media = |kind: MediaKind, raw_url: &str| {
            let decoded = html_escape::decode_html_entities(raw_url).to_string();
            if !decoded.starts_with("https://") || seen_urls.contains(&decoded) {
                return;
            }
            seen_urls.push(decoded.clone());
            media.push(MediaItem {
                kind,
                original_url: decoded,
                local_file: None,
            });
        };

        for el in wrap.select(&STYLE_SEL) {
            if let Some(style) = el.value().attr("style") {
                for caps in BG_RE.captures_iter(style) {
                    if let Some(m) = caps.get(1) {
                        push_media(MediaKind::Image, m.as_str());
                    }
                }
            }
        }

        for el in wrap.select(&IMG_SEL) {
            let is_emoji = el
                .value()
                .attr("class")
                .map(|c| c.split_whitespace().any(|cls| cls == "emoji"))
                .unwrap_or(false);
            if !is_emoji {
                if let Some(src) = el.value().attr("src") {
                    push_media(MediaKind::Image, src);
                }
            }
        }

        for el in wrap.select(&VIDEO_SEL) {
            if let Some(poster) = el.value().attr("poster") {
                push_media(MediaKind::Image, poster);
            }
            if include_media {
                if let Some(src) = el.value().attr("src") {
                    push_media(MediaKind::Video, src);
                }
            }
        }

        if include_media {
            for el in wrap.select(&SOURCE_SEL) {
                if let Some(src) = el.value().attr("src") {
                    push_media(MediaKind::Video, src);
                }
            }
            for el in wrap.select(&AUDIO_SEL) {
                if let Some(src) = el.value().attr("src") {
                    push_media(MediaKind::Audio, src);
                }
            }
        }

        posts.push(PostItem {
            id,
            post: post_attr.to_string(),
            url: format!("https://t.me/{channel_id}/{id}"),
            datetime,
            author,
            forwarded_from,
            reply_preview,
            views,
            text: plain_text,
            html_text,
            media,
        });
    }

    if next_before.is_none() {
        next_before = min_id;
    }

    Ok(ParsedPage {
        title,
        description,
        subscribers,
        posts,
        next_before,
    })
}

fn md5_hex(input: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(input.as_bytes());
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn detect_extension(bytes: &[u8], orig_url: &str, kind: MediaKind) -> &'static str {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(256)])
        .trim_start()
        .to_ascii_lowercase();

    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return "jpg";
    }
    if bytes.len() >= 4
        && bytes[0] == 0x89
        && bytes[1] == 0x50
        && bytes[2] == 0x4E
        && bytes[3] == 0x47
    {
        return "png";
    }
    if bytes.len() >= 4
        && bytes[0] == 0x47
        && bytes[1] == 0x49
        && bytes[2] == 0x46
        && bytes[3] == 0x38
    {
        return "gif";
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return "webp";
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        return "wav";
    }
    if bytes.len() >= 8 && &bytes[4..8] == b"ftyp" {
        if orig_url.to_ascii_lowercase().contains(".m4a") {
            return "m4a";
        }
        return "mp4";
    }
    if bytes.len() >= 4 && bytes[0..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        return "webm";
    }
    if bytes.len() >= 4 && &bytes[0..4] == b"OggS" {
        return "ogg";
    }
    if (bytes.len() >= 3 && &bytes[0..3] == b"ID3")
        || (bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0)
    {
        return "mp3";
    }
    if head.starts_with("<svg") || (head.starts_with("<?xml") && head.contains("<svg")) {
        return "svg";
    }

    match kind {
        MediaKind::Image => "jpg",
        MediaKind::Video => "mp4",
        MediaKind::Audio => "ogg",
    }
}

fn is_html_error(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(256)])
        .trim_start()
        .to_ascii_lowercase();
    head.starts_with("<!doctype")
        || head.starts_with("<html")
        || head.starts_with("<head")
        || head.starts_with("<body")
}

fn find_cached_asset(dir: &Path, hash: &str) -> Option<String> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if stem == hash
            && ext != "tmp"
            && path.metadata().map(|m| m.len() > 0).unwrap_or(false)
        {
            return path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_string());
        }
    }
    None
}

async fn download_one_asset(
    client: Client,
    orig_url: String,
    kind: MediaKind,
    dest_dir: std::path::PathBuf,
    direct: bool,
    max_media_mb: u64,
) -> (String, Option<String>) {
    let hash = md5_hex(&orig_url);
    if let Some(existing) = find_cached_asset(&dest_dir, &hash) {
        return (orig_url, Some(existing));
    }

    let Ok(mut parsed) = Url::parse(&orig_url) else {
        return (orig_url, None);
    };

    let (target_url, host_override) = if direct {
        (orig_url.clone(), None)
    } else {
        let orig_host = parsed.host_str().unwrap_or("").to_string();
        let translated_host = if orig_host.ends_with(".translate.goog") {
            orig_host
        } else {
            format!("{}.translate.goog", orig_host.replace('.', "-"))
        };
        let _ = parsed.set_host(Some("www.google.com"));
        let _ = parsed.set_port(None);
        (parsed.to_string(), Some(translated_host))
    };

    let is_heavy = matches!(kind, MediaKind::Video | MediaKind::Audio);
    let max_bytes = max_media_mb.saturating_mul(1024 * 1024);
    let delays = [400u64, 1000];

    for attempt in 0..=delays.len() {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(BROWSER_UA));
        if let Some(ref th) = host_override {
            if let Ok(hv) = HeaderValue::from_str(th) {
                headers.insert(HOST, hv);
            }
        }

        let resp = match client.get(&target_url).headers(headers).send().await {
            Ok(r) => r,
            Err(_) => {
                if attempt < delays.len() {
                    tokio::time::sleep(Duration::from_millis(delays[attempt])).await;
                    continue;
                }
                return (orig_url, None);
            }
        };

        let status = resp.status();
        if !status.is_success() {
            if is_retryable_status(status) && attempt < delays.len() {
                tokio::time::sleep(Duration::from_millis(delays[attempt])).await;
                continue;
            }
            return (orig_url, None);
        }

        if is_heavy && max_media_mb > 0 {
            if let Some(len) = resp.content_length() {
                if len > max_bytes {
                    return (orig_url, None);
                }
            }
        }

        let bytes = match resp.bytes().await {
            Ok(b) => b,
            Err(_) => {
                if attempt < delays.len() {
                    tokio::time::sleep(Duration::from_millis(delays[attempt])).await;
                    continue;
                }
                return (orig_url, None);
            }
        };

        if bytes.is_empty() || is_html_error(&bytes) {
            return (orig_url, None);
        }
        if is_heavy && max_media_mb > 0 && (bytes.len() as u64) > max_bytes {
            return (orig_url, None);
        }

        let ext = detect_extension(&bytes, &orig_url, kind);
        let filename = format!("{hash}.{ext}");
        let tmp_path = dest_dir.join(format!("{hash}.tmp"));
        let out_path = dest_dir.join(&filename);
        if tokio::fs::write(&tmp_path, &bytes).await.is_ok()
            && tokio::fs::rename(&tmp_path, &out_path).await.is_ok()
        {
            return (orig_url, Some(filename));
        }
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return (orig_url, None);
    }

    (orig_url, None)
}

async fn fetch_first_page_with_fallback(
    cfg: &DownloadConfig,
    page_url: &str,
    host_hdr: Option<&str>,
    on_progress: &mut impl FnMut(String),
) -> Result<(Client, String), String> {
    let mut candidate_ips: Vec<Option<String>> = vec![None];
    if !cfg.direct {
        for &ip in FALLBACK_GOOGLE_IPS {
            if ip != cfg.google_ip.trim() {
                candidate_ips.push(Some(ip.to_string()));
            }
        }
    }

    let mut last_err = String::new();
    for (idx, ip_opt) in candidate_ips.iter().enumerate() {
        if let Some(ip) = ip_opt {
            on_progress(format!("تلاش با آی‌پی جایگزین {ip}..."));
        }
        let client = build_client(cfg, ip_opt.as_deref(), false)?;
        match fetch_html_with_retry(&client, page_url, host_hdr).await {
            Ok(html) => return Ok((client, html)),
            Err(err) => {
                last_err = err;
                if idx == 0 && !cfg.insecure {
                    if let Ok(relaxed_client) = build_client(cfg, ip_opt.as_deref(), true) {
                        if let Ok(html) =
                            fetch_html_with_retry(&relaxed_client, page_url, host_hdr).await
                        {
                            return Ok((relaxed_client, html));
                        }
                    }
                }
            }
        }
    }

    Err(format!("خطای شبکه: {last_err}"))
}

pub async fn download_channel(
    cfg: &DownloadConfig,
    archives_root: &Path,
    mut on_progress: impl FnMut(String),
) -> Result<ChannelArchive, String> {
    let channel_id = resolve_channel_id(&cfg.channel_input)
        .ok_or_else(|| "آیدی یا لینک کانال تلگرام معتبر نیست.".to_string())?;

    let pages_target = cfg.pages.max(1);

    let mut existing_map: BTreeMap<i64, PostItem> = BTreeMap::new();
    let mut purged_urls: HashSet<String> = HashSet::new();
    if cfg.sync_existing {
        if let Ok(prev) = load_archive(archives_root, &channel_id) {
            on_progress(format!(
                "بارگذاری {} پست قبلی برای همگام‌سازی...",
                prev.posts.len()
            ));
            for p in prev.posts {
                for m in &p.media {
                    if m.local_file.is_none() {
                        purged_urls.insert(m.original_url.clone());
                    }
                }
                existing_map.insert(p.id, p);
            }
        }
    }

    let mut fetched_pages: Vec<Vec<PostItem>> = Vec::new();
    let mut channel_title: Option<String> = None;
    let mut channel_desc = String::new();
    let mut channel_subs = String::new();
    let mut cursor: Option<i64> = None;
    let mut active_client: Option<Client> = None;

    for p in 1..=pages_target {
        on_progress(format!("دریافت صفحه‌ی {p} از {pages_target} برای @{channel_id}..."));

        let page_url = if cfg.direct {
            match cursor {
                Some(c) => format!("https://t.me/s/{channel_id}?before={c}"),
                None => format!("https://t.me/s/{channel_id}"),
            }
        } else {
            match cursor {
                Some(c) => format!(
                    "https://www.google.com/s/{channel_id}?before={c}&_x_tr_sl=el&_x_tr_tl=en&_x_tr_hl=en&_x_tr_pto=wapp"
                ),
                None => format!(
                    "https://www.google.com/s/{channel_id}?_x_tr_sl=el&_x_tr_tl=en&_x_tr_hl=en&_x_tr_pto=wapp"
                ),
            }
        };

        let host_hdr = if cfg.direct {
            None
        } else {
            Some("t-me.translate.goog")
        };

        let html = if p == 1 {
            let (client, first_html) =
                fetch_first_page_with_fallback(cfg, &page_url, host_hdr, &mut on_progress).await?;
            active_client = Some(client);
            first_html
        } else {
            let Some(ref client) = active_client else {
                break;
            };
            match fetch_html_with_retry(client, &page_url, host_hdr).await {
                Ok(h) => h,
                Err(_) => break,
            }
        };

        let parsed = match parse_page_posts(&html, &channel_id, cfg.include_media) {
            Ok(res) => res,
            Err(err) => {
                if p == 1 {
                    return Err(err);
                }
                break;
            }
        };

        if channel_title.is_none() {
            channel_title = parsed.title;
        }
        if channel_desc.is_empty() && !parsed.description.is_empty() {
            channel_desc = parsed.description;
        }
        if channel_subs.is_empty() && !parsed.subscribers.is_empty() {
            channel_subs = parsed.subscribers;
        }

        fetched_pages.push(parsed.posts);

        if p < pages_target {
            match parsed.next_before {
                Some(next_c) if cursor.map_or(true, |prev_c| next_c < prev_c) => {
                    cursor = Some(next_c);
                }
                _ => break,
            }
        }
    }

    let client = active_client.ok_or_else(|| "خطای داخلی در اتصال شبکه.".to_string())?;

    for page_posts in fetched_pages.into_iter().rev() {
        for mut post in page_posts {
            if let Some(prev_post) = existing_map.get(&post.id) {
                for m in &mut post.media {
                    if let Some(prev_m) = prev_post
                        .media
                        .iter()
                        .find(|pm| pm.original_url == m.original_url && pm.local_file.is_some())
                    {
                        m.local_file = prev_m.local_file.clone();
                    }
                }
            }
            existing_map.insert(post.id, post);
        }
    }

    let dest_dir = channel_dir(archives_root, &channel_id);
    std::fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Failed to create archive folder: {e}"))?;

    let mut unique_media: HashMap<String, MediaKind> = HashMap::new();
    for post in existing_map.values() {
        for m in &post.media {
            if let Some(ref fname) = m.local_file
                && dest_dir.join(fname).is_file()
            {
                continue;
            }
            if m.local_file.is_none() && purged_urls.contains(&m.original_url) {
                continue;
            }
            unique_media.entry(m.original_url.clone()).or_insert(m.kind);
        }
    }

    let total_media = unique_media.len();
    if total_media > 0 {
        on_progress(format!("آماده‌سازی {total_media} فایل رسانه..."));

        let sem = Arc::new(Semaphore::new(cfg.max_parallel.max(1)));
        let mut join_set = JoinSet::new();

        for (orig_url, kind) in unique_media {
            let permit = sem.clone().acquire_owned().await.unwrap();
            let c = client.clone();
            let dir = dest_dir.clone();
            let direct = cfg.direct;
            let max_mb = cfg.max_media_mb;

            join_set.spawn(async move {
                let _p = permit;
                download_one_asset(c, orig_url, kind, dir, direct, max_mb).await
            });
        }

        let mut downloaded_map: HashMap<String, String> = HashMap::new();
        let mut done_count = 0usize;
        while let Some(res) = join_set.join_next().await {
            done_count += 1;
            if let Ok((url, Some(filename))) = res {
                downloaded_map.insert(url, filename);
            }
            if done_count % 3 == 0 || done_count == total_media {
                on_progress(format!(
                    "دریافت مدیا: {done_count} / {total_media} (ذخیره‌شده: {})",
                    downloaded_map.len()
                ));
            }
        }

        for post in existing_map.values_mut() {
            for m in &mut post.media {
                if let Some(fname) = downloaded_map.get(&m.original_url) {
                    m.local_file = Some(fname.clone());
                }
            }
        }
    }

    let posts: Vec<PostItem> = existing_map.into_values().collect();
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let archive = ChannelArchive {
        channel: channel_id.clone(),
        title: channel_title.unwrap_or_else(|| format!("@{channel_id}")),
        description: channel_desc,
        subscribers: channel_subs,
        exported_at_unix: now_unix,
        post_count: posts.len(),
        posts,
    };

    save_archive(archives_root, &archive)?;
    on_progress(format!(
        "{} پست برای @{channel_id} با موفقیت ذخیره شد.",
        archive.post_count
    ));

    Ok(archive)
}
