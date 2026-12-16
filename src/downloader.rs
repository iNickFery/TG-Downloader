use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use md5::{Digest, Md5};
use regex::Regex;
use reqwest::dns::{Name, Resolve, Resolving};
use reqwest::header::{
    HeaderMap, HeaderValue, ACCEPT, ACCEPT_LANGUAGE, CACHE_CONTROL, HOST, REFERER,
    UPGRADE_INSECURE_REQUESTS, USER_AGENT,
};
use reqwest::{Client, Proxy, StatusCode};
use scraper::{Html, Selector};
use tokio::sync::{RwLock, Semaphore};
use tokio::task::JoinSet;
use url::Url;

use crate::models::{ChannelArchive, DownloadConfig, MediaItem, MediaKind, PostItem};
use crate::storage::{channel_dir, load_archive, save_archive};

const UA_POOL: &[&str] = &[
    "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
    "Mozilla/5.0 (Linux; Android 14; SM-S918B) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Mobile Safari/537.36",
    "Mozilla/5.0 (Linux; Android 13; 22101316G) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
];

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

#[derive(Debug)]
struct EdgeDnsResolver {
    overrides: Arc<RwLock<HashMap<String, Vec<SocketAddr>>>>,
}

impl Resolve for EdgeDnsResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let overrides = self.overrides.clone();
        Box::pin(async move {
            let host = name.as_str().to_ascii_lowercase();
            {
                let guard = overrides.read().await;
                if let Some(addrs) = guard.get(&host)
                    && !addrs.is_empty()
                {
                    return Ok(Box::new(addrs.clone().into_iter()) as reqwest::dns::Addrs);
                }
            }

            let resolved: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .filter(|sa| is_clean_public_ip(sa.ip()))
                .collect();
            Ok(Box::new(resolved.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

struct PacingState {
    stealth: bool,
    cooldown_until_ms: AtomicU64,
    rng_state: AtomicU64,
}

impl PacingState {
    fn new(stealth: bool) -> Self {
        let seed = now_ms() ^ 0x9E37_79B9_7F4A_7C15;
        Self {
            stealth,
            cooldown_until_ms: AtomicU64::new(0),
            rng_state: AtomicU64::new(seed.max(1)),
        }
    }

    fn next_u64(&self) -> u64 {
        let mut prev = self.rng_state.load(Ordering::Relaxed);
        loop {
            let mut x = prev;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            match self.rng_state.compare_exchange_weak(
                prev,
                x.max(1),
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return x,
                Err(actual) => prev = actual,
            }
        }
    }

    async fn wait_turn(&self, min_jitter_ms: u64, max_jitter_ms: u64) {
        let now = now_ms();
        let until = self.cooldown_until_ms.load(Ordering::Relaxed);
        if until > now {
            tokio::time::sleep(Duration::from_millis((until - now).min(8000))).await;
        }
        if self.stealth && max_jitter_ms > min_jitter_ms {
            let span = max_jitter_ms - min_jitter_ms;
            let jitter = min_jitter_ms + (self.next_u64() % span);
            tokio::time::sleep(Duration::from_millis(jitter)).await;
        }
    }

    fn trigger_cooldown(&self, duration_ms: u64) {
        let target = now_ms().saturating_add(duration_ms);
        self.cooldown_until_ms.fetch_max(target, Ordering::Relaxed);
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(1)
}

fn pick_session_ua() -> &'static str {
    let idx = (now_ms() as usize) % UA_POOL.len();
    UA_POOL[idx]
}

/// Filters out ISP filtering sinkholes (e.g. 10.10.34.x) and private/bogon IPs.
fn is_clean_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let oct = v4.octets();
            !v4.is_private()
                && !v4.is_loopback()
                && !v4.is_link_local()
                && !v4.is_multicast()
                && !v4.is_unspecified()
                && oct[0] != 10
                && !(oct[0] == 100 && (oct[1] & 0xC0) == 64)
        }
        IpAddr::V6(v6) => !v6.is_loopback() && !v6.is_unspecified() && !v6.is_multicast(),
    }
}

fn normalize_proxy_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("socks5://") {
        // Ensure remote DNS resolution through SOCKS5 proxy instead of local ISP DNS
        format!("socks5h://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("socks4://") {
        format!("socks4a://{rest}")
    } else {
        trimmed.to_string()
    }
}

async fn query_doh_endpoint(client: &Client, url: &str) -> Vec<IpAddr> {
    let Ok(resp) = client
        .get(url)
        .header(ACCEPT, "application/dns-json")
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(text) = resp.text().await else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    if let Some(answers) = json.get("Answer").and_then(|v| v.as_array()) {
        for ans in answers {
            let rec_type = ans.get("type").and_then(|t| t.as_u64()).unwrap_or(0);
            if rec_type == 1 {
                if let Some(data) = ans.get("data").and_then(|d| d.as_str()) {
                    if let Ok(ip) = data.parse::<Ipv4Addr>() {
                        let ip_addr = IpAddr::V4(ip);
                        if is_clean_public_ip(ip_addr) && !out.contains(&ip_addr) {
                            out.push(ip_addr);
                        }
                    }
                }
            }
        }
    }
    out
}

async fn doh_resolve_ipv4(host: &str, proxy_url: &str, insecure: bool) -> Vec<IpAddr> {
    let mut builder = Client::builder()
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(5))
        .danger_accept_invalid_certs(insecure);

    if !proxy_url.trim().is_empty() {
        if let Ok(p) = Proxy::all(&normalize_proxy_url(proxy_url)) {
            builder = builder.proxy(p);
        }
    }

    let Ok(client) = builder.build() else {
        return Vec::new();
    };

    let cf_url = format!("https://1.1.1.1/dns-query?name={host}&type=A");
    let q9_url = format!("https://9.9.9.9/dns-query?name={host}&type=A");
    let gg_url = format!("https://8.8.8.8/resolve?name={host}&type=A");

    let (r1, r2, r3) = tokio::join!(
        query_doh_endpoint(&client, &cf_url),
        query_doh_endpoint(&client, &q9_url),
        query_doh_endpoint(&client, &gg_url),
    );

    let mut merged = Vec::new();
    for ip in r1.into_iter().chain(r2).chain(r3) {
        if !merged.contains(&ip) {
            merged.push(ip);
        }
    }
    merged
}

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
    resolver: Arc<EdgeDnsResolver>,
    force_insecure: bool,
) -> Result<Client, String> {
    let mut builder = Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .pool_max_idle_per_host(6)
        .cookie_store(true)
        .http2_adaptive_window(true)
        .dns_resolver(resolver)
        .danger_accept_invalid_certs(cfg.insecure || force_insecure);

    if !cfg.proxy.trim().is_empty() {
        let norm_proxy = normalize_proxy_url(&cfg.proxy);
        let proxy = Proxy::all(&norm_proxy)
            .map_err(|e| format!("آدرس پراکسی نامعتبر است '{norm_proxy}': {e}"))?;
        builder = builder.proxy(proxy);
    }

    builder
        .build()
        .map_err(|e| format!("خطا در ساخت کلاینت شبکه: {e}"))
}

fn build_browser_headers(ua: &str, host_header: Option<&str>, referer: Option<&str>) -> HeaderMap {
    let mut headers = HeaderMap::new();
    if let Ok(v) = HeaderValue::from_str(ua) {
        headers.insert(USER_AGENT, v);
    }
    headers.insert(
        ACCEPT,
        HeaderValue::from_static(
            "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8",
        ),
    );
    headers.insert(
        ACCEPT_LANGUAGE,
        HeaderValue::from_static("en-US,en;q=0.9,fa;q=0.8"),
    );
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("max-age=0"));
    headers.insert(UPGRADE_INSECURE_REQUESTS, HeaderValue::from_static("1"));
    headers.insert("sec-fetch-site", HeaderValue::from_static("none"));
    headers.insert("sec-fetch-mode", HeaderValue::from_static("navigate"));
    headers.insert("sec-fetch-dest", HeaderValue::from_static("document"));

    if let Some(ref_val) = referer {
        if let Ok(v) = HeaderValue::from_str(ref_val) {
            headers.insert(REFERER, v);
        }
    }
    if let Some(h) = host_header {
        if let Ok(hv) = HeaderValue::from_str(h) {
            headers.insert(HOST, hv);
        }
    }
    headers
}

fn is_retryable_status(status: StatusCode) -> bool {
    status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
}

fn detect_google_challenge(html: &str) -> bool {
    let low = html.to_ascii_lowercase();
    (low.contains("unusual traffic") && low.contains("google"))
        || low.contains("/sorry/index")
        || (low.contains("g-recaptcha") && !low.contains("tgme_main"))
}

enum HtmlFetchError {
    RateLimitedOrChallenge(String),
    Network(String),
    HttpFatal(String),
}

async fn fetch_html_attempt(
    client: &Client,
    url: &str,
    ua: &str,
    host_header: Option<&str>,
    referer: Option<&str>,
    pacing: &PacingState,
) -> Result<String, HtmlFetchError> {
    let delays = [500u64, 1400];
    let mut last_err = String::new();

    for attempt in 0..=delays.len() {
        pacing.wait_turn(120, 320).await;
        let headers = build_browser_headers(ua, host_header, referer);

        match client.get(url).headers(headers).send().await {
            Ok(resp) => {
                let status = resp.status();
                if status.is_success() {
                    match resp.text().await {
                        Ok(txt) => {
                            if detect_google_challenge(&txt) {
                                pacing.trigger_cooldown(2500);
                                return Err(HtmlFetchError::RateLimitedOrChallenge(
                                    "چالش امنیتی/محدودیت گوگل (CAPTCHA)".to_string(),
                                ));
                            }
                            return Ok(txt);
                        }
                        Err(e) => last_err = format!("خطا در خواندن پاسخ: {e}"),
                    }
                } else if status == StatusCode::TOO_MANY_REQUESTS {
                    pacing.trigger_cooldown(3000);
                    return Err(HtmlFetchError::RateLimitedOrChallenge("HTTP 429".to_string()));
                } else {
                    last_err = format!("HTTP {status}");
                    if !is_retryable_status(status) {
                        return Err(HtmlFetchError::HttpFatal(last_err));
                    }
                    pacing.trigger_cooldown(1500);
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

    Err(HtmlFetchError::Network(last_err))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveRoute {
    GoogleMasked,
    TranslateDirect,
    TelegramDirect,
}

impl ActiveRoute {
    fn build_page_url(self, channel_id: &str, cursor: Option<i64>, lang_variant: usize) -> String {
        match self {
            Self::GoogleMasked => {
                let qs = if lang_variant % 2 == 0 {
                    "_x_tr_sl=el&_x_tr_tl=en&_x_tr_hl=en&_x_tr_pto=wapp"
                } else {
                    "_x_tr_sl=auto&_x_tr_tl=en&_x_tr_pto=wapp"
                };
                match cursor {
                    Some(c) => format!("https://www.google.com/s/{channel_id}?before={c}&{qs}"),
                    None => format!("https://www.google.com/s/{channel_id}?{qs}"),
                }
            }
            Self::TranslateDirect => {
                let qs = "_x_tr_sl=auto&_x_tr_tl=en&_x_tr_pto=wapp";
                match cursor {
                    Some(c) => {
                        format!("https://t-me.translate.goog/s/{channel_id}?before={c}&{qs}")
                    }
                    None => format!("https://t-me.translate.goog/s/{channel_id}?{qs}"),
                }
            }
            Self::TelegramDirect => match cursor {
                Some(c) => format!("https://t.me/s/{channel_id}?before={c}"),
                None => format!("https://t.me/s/{channel_id}"),
            },
        }
    }

    fn host_header(self) -> Option<&'static str> {
        match self {
            Self::GoogleMasked => Some("t-me.translate.goog"),
            Self::TranslateDirect | Self::TelegramDirect => None,
        }
    }

    fn referer(self) -> Option<&'static str> {
        match self {
            Self::GoogleMasked => Some("https://translate.google.com/"),
            Self::TranslateDirect => Some("https://translate.google.com/"),
            Self::TelegramDirect => Some("https://t.me/"),
        }
    }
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

        for el in wrap.select(&video_sel_ref()) {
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

#[inline]
fn video_sel_ref() -> &'static Selector {
    &VIDEO_SEL
}

/// Normalizes cache key across Google Translate & Direct URLs by removing _x_tr_* query args.
fn normalize_cache_key(raw_url: &str) -> String {
    let Ok(mut u) = Url::parse(raw_url) else {
        return raw_url.to_string();
    };
    let pairs: Vec<(String, String)> = u
        .query_pairs()
        .filter(|(k, _)| !k.starts_with("_x_tr_"))
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();

    if pairs.is_empty() {
        u.set_query(None);
    } else {
        let mut qp = u.query_pairs_mut();
        qp.clear();
        for (k, v) in pairs {
            qp.append_pair(&k, &v);
        }
    }
    u.to_string()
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

async fn rotate_google_edge_ip(
    resolver: &EdgeDnsResolver,
    pool: &[IpAddr],
    idx_counter: &AtomicUsize,
) {
    if pool.is_empty() {
        return;
    }
    let next_idx = idx_counter.fetch_add(1, Ordering::Relaxed) % pool.len();
    let rotated = vec![SocketAddr::new(pool[next_idx], 0)];
    let mut guard = resolver.overrides.write().await;
    guard.insert("www.google.com".to_string(), rotated);
}

#[allow(clippy::too_many_arguments)]
async fn download_one_asset(
    client: Client,
    orig_url: String,
    kind: MediaKind,
    dest_dir: std::path::PathBuf,
    route: ActiveRoute,
    max_media_mb: u64,
    ua: String,
    pacing: Arc<PacingState>,
    resolver: Arc<EdgeDnsResolver>,
    edge_pool: Arc<Vec<IpAddr>>,
    edge_idx: Arc<AtomicUsize>,
    auto_rotate: bool,
) -> (String, Option<String>) {
    let canon_key = normalize_cache_key(&orig_url);
    let hash = md5_hex(&canon_key);
    if let Some(existing) = find_cached_asset(&dest_dir, &hash) {
        return (orig_url, Some(existing));
    }
    // Backward compatibility with previous raw-URL MD5 hash
    let legacy_hash = md5_hex(&orig_url);
    if legacy_hash != hash
        && let Some(existing) = find_cached_asset(&dest_dir, &legacy_hash)
    {
        return (orig_url, Some(existing));
    }

    let Ok(mut parsed) = Url::parse(&orig_url) else {
        return (orig_url, None);
    };

    let (target_url, host_override) = match route {
        ActiveRoute::TelegramDirect | ActiveRoute::TranslateDirect => (orig_url.clone(), None),
        ActiveRoute::GoogleMasked => {
            let orig_host = parsed.host_str().unwrap_or("").to_string();
            let translated_host = if orig_host.ends_with(".translate.goog") {
                orig_host
            } else {
                format!("{}.translate.goog", orig_host.replace('.', "-"))
            };
            let _ = parsed.set_host(Some("www.google.com"));
            let _ = parsed.set_port(None);
            (parsed.to_string(), Some(translated_host))
        }
    };

    let is_heavy = matches!(kind, MediaKind::Video | MediaKind::Audio);
    let max_bytes = max_media_mb.saturating_mul(1024 * 1024);
    let delays = [500u64, 1500, 3000];

    for attempt in 0..=delays.len() {
        pacing.wait_turn(90, 250).await;

        let mut headers = HeaderMap::new();
        if let Ok(v) = HeaderValue::from_str(&ua) {
            headers.insert(USER_AGENT, v);
        }
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("image/avif,image/webp,image/apng,video/*,audio/*,*/*;q=0.8"),
        );
        headers.insert(
            ACCEPT_LANGUAGE,
            HeaderValue::from_static("en-US,en;q=0.9,fa;q=0.8"),
        );
        headers.insert("sec-fetch-site", HeaderValue::from_static("cross-site"));
        headers.insert("sec-fetch-mode", HeaderValue::from_static("no-cors"));
        if let Some(ref th) = host_override
            && let Ok(hv) = HeaderValue::from_str(th)
        {
            headers.insert(HOST, hv);
        }

        let resp = match client.get(&target_url).headers(headers).send().await {
            Ok(r) => r,
            Err(_) => {
                if auto_rotate && route == ActiveRoute::GoogleMasked {
                    rotate_google_edge_ip(&resolver, &edge_pool, &edge_idx).await;
                }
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
                if status == StatusCode::TOO_MANY_REQUESTS {
                    pacing.trigger_cooldown(2500);
                    if auto_rotate && route == ActiveRoute::GoogleMasked {
                        rotate_google_edge_ip(&resolver, &edge_pool, &edge_idx).await;
                    }
                }
                tokio::time::sleep(Duration::from_millis(delays[attempt])).await;
                continue;
            }
            return (orig_url, None);
        }

        if is_heavy && max_media_mb > 0
            && let Some(len) = resp.content_length()
            && len > max_bytes
        {
            return (orig_url, None);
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
            if is_html_error(&bytes) && attempt < delays.len() {
                pacing.trigger_cooldown(2000);
                if auto_rotate && route == ActiveRoute::GoogleMasked {
                    rotate_google_edge_ip(&resolver, &edge_pool, &edge_idx).await;
                }
                tokio::time::sleep(Duration::from_millis(delays[attempt])).await;
                continue;
            }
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

async fn build_edge_pools(
    cfg: &DownloadConfig,
    on_progress: &mut impl FnMut(String),
) -> (Arc<EdgeDnsResolver>, Arc<Vec<IpAddr>>, Vec<IpAddr>) {
    let mut google_ips: Vec<IpAddr> = Vec::new();
    if let Ok(user_ip) = cfg.google_ip.trim().parse::<IpAddr>()
        && is_clean_public_ip(user_ip)
    {
        google_ips.push(user_ip);
    }
    for &s in FALLBACK_GOOGLE_IPS {
        if let Ok(ip) = s.parse::<IpAddr>()
            && !google_ips.contains(&ip)
        {
            google_ips.push(ip);
        }
    }

    let mut tme_ips: Vec<IpAddr> = Vec::new();
    let mut translate_ips: Vec<IpAddr> = Vec::new();

    if cfg.use_doh {
        on_progress("کشف آی‌پی‌های سالم از طریق DNS-over-HTTPS...".to_string());
        let (doh_gg, doh_tr, doh_tme) = tokio::join!(
            doh_resolve_ipv4("www.google.com", &cfg.proxy, cfg.insecure),
            doh_resolve_ipv4("t-me.translate.goog", &cfg.proxy, cfg.insecure),
            doh_resolve_ipv4("t.me", &cfg.proxy, cfg.insecure),
        );
        for ip in doh_gg {
            if !google_ips.contains(&ip) {
                google_ips.push(ip);
            }
        }
        translate_ips = doh_tr;
        tme_ips = doh_tme;
    }

    let mut map = HashMap::new();
    if let Some(&first_gg) = google_ips.first() {
        map.insert(
            "www.google.com".to_string(),
            vec![SocketAddr::new(first_gg, 0)],
        );
    }
    if !translate_ips.is_empty() {
        map.insert(
            "t-me.translate.goog".to_string(),
            translate_ips
                .iter()
                .map(|&ip| SocketAddr::new(ip, 0))
                .collect(),
        );
    }
    if !tme_ips.is_empty() {
        map.insert(
            "t.me".to_string(),
            tme_ips.iter().map(|&ip| SocketAddr::new(ip, 0)).collect(),
        );
    }

    let resolver = Arc::new(EdgeDnsResolver {
        overrides: Arc::new(RwLock::new(map)),
    });

    (resolver, Arc::new(google_ips), translate_ips)
}

async fn connect_and_fetch_first_page(
    cfg: &DownloadConfig,
    channel_id: &str,
    ua: &str,
    pacing: &PacingState,
    resolver: Arc<EdgeDnsResolver>,
    edge_pool: Arc<Vec<IpAddr>>,
    translate_ips: &[IpAddr],
    on_progress: &mut impl FnMut(String),
) -> Result<(Client, ActiveRoute, String), String> {
    let mut routes: Vec<ActiveRoute> = if cfg.direct {
        vec![ActiveRoute::TelegramDirect, ActiveRoute::GoogleMasked]
    } else {
        let mut r = vec![ActiveRoute::GoogleMasked];
        if !translate_ips.is_empty() {
            r.push(ActiveRoute::TranslateDirect);
        }
        if cfg.use_doh || !cfg.proxy.trim().is_empty() {
            r.push(ActiveRoute::TelegramDirect);
        }
        r
    };

    if !cfg.auto_rotate_ip && !cfg.direct {
        routes.truncate(1);
    }

    let mut saw_challenge = false;
    let mut last_err = String::new();

    for route in routes {
        if route == ActiveRoute::GoogleMasked {
            let max_ips = if cfg.auto_rotate_ip {
                edge_pool.len().min(6)
            } else {
                1
            };

            for idx in 0..max_ips {
                let ip = edge_pool[idx];
                {
                    let mut guard = resolver.overrides.write().await;
                    guard.insert("www.google.com".to_string(), vec![SocketAddr::new(ip, 0)]);
                }
                if idx > 0 {
                    on_progress(format!("چرخش به آی‌پی لبه {ip}..."));
                }

                let url = route.build_page_url(channel_id, None, idx);
                let client = build_client(cfg, resolver.clone(), false)?;
                match fetch_html_attempt(
                    &client,
                    &url,
                    ua,
                    route.host_header(),
                    route.referer(),
                    pacing,
                )
                .await
                {
                    Ok(html) => return Ok((client, route, html)),
                    Err(HtmlFetchError::RateLimitedOrChallenge(msg)) => {
                        saw_challenge = true;
                        last_err = msg;
                        continue;
                    }
                    Err(HtmlFetchError::Network(msg)) => {
                        last_err = msg;
                        if idx == 0 && !cfg.insecure {
                            if let Ok(relaxed) = build_client(cfg, resolver.clone(), true)
                                && let Ok(html) = fetch_html_attempt(
                                    &relaxed,
                                    &url,
                                    ua,
                                    route.host_header(),
                                    route.referer(),
                                    pacing,
                                )
                                .await
                            {
                                return Ok((relaxed, route, html));
                            }
                        }
                    }
                    Err(HtmlFetchError::HttpFatal(msg)) => {
                        last_err = msg;
                    }
                }
            }
        } else {
            let route_label = match route {
                ActiveRoute::TranslateDirect => "مسیر جایگزین t-me.translate.goog",
                ActiveRoute::TelegramDirect => "مسیر مستقیم t.me (از طریق DoH/پراکسی)",
                ActiveRoute::GoogleMasked => "",
            };
            on_progress(format!("تلاش از {route_label}..."));

            let url = route.build_page_url(channel_id, None, 0);
            let client = build_client(cfg, resolver.clone(), false)?;
            match fetch_html_attempt(
                &client,
                &url,
                ua,
                route.host_header(),
                route.referer(),
                pacing,
            )
            .await
            {
                Ok(html) => return Ok((client, route, html)),
                Err(HtmlFetchError::RateLimitedOrChallenge(msg)) => {
                    saw_challenge = true;
                    last_err = msg;
                }
                Err(HtmlFetchError::Network(msg) | HtmlFetchError::HttpFatal(msg)) => {
                    last_err = msg;
                }
            }
        }
    }

    if saw_challenge {
        Err(format!(
            "محدودیت نرخ یا چالش امنیتی گوگل (429/CAPTCHA) روی آی‌پی فعلی: {last_err}. لطفاً چند دقیقه صبر کنید یا از پراکسی/حالت مستقیم استفاده کنید."
        ))
    } else {
        Err(format!("خطای اتصال شبکه: {last_err}"))
    }
}

pub async fn download_channel(
    cfg: &DownloadConfig,
    archives_root: &Path,
    mut on_progress: impl FnMut(String),
) -> Result<ChannelArchive, String> {
    let channel_id = resolve_channel_id(&cfg.channel_input)
        .ok_or_else(|| "آیدی یا لینک کانال تلگرام معتبر نیست.".to_string())?;

    let pages_target = cfg.pages.max(1);
    let ua = pick_session_ua().to_string();
    let pacing = Arc::new(PacingState::new(cfg.stealth_pacing));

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

    let (resolver, edge_pool, translate_ips) = build_edge_pools(cfg, &mut on_progress).await;

    on_progress(format!("دریافت صفحه‌ی 1 از {pages_target} برای @{channel_id}..."));
    let (client, active_route, first_html) = connect_and_fetch_first_page(
        cfg,
        &channel_id,
        &ua,
        &pacing,
        resolver.clone(),
        edge_pool.clone(),
        &translate_ips,
        &mut on_progress,
    )
    .await?;

    let first_parsed = parse_page_posts(&first_html, &channel_id, cfg.include_media)?;
    let mut channel_title = first_parsed.title;
    let mut channel_desc = first_parsed.description;
    let mut channel_subs = first_parsed.subscribers;
    let mut cursor = first_parsed.next_before;

    let mut fetched_pages: Vec<Vec<PostItem>> = vec![first_parsed.posts];

    for p in 2..=pages_target {
        let Some(c) = cursor else {
            break;
        };
        on_progress(format!("دریافت صفحه‌ی {p} از {pages_target} برای @{channel_id}..."));
        if cfg.stealth_pacing {
            pacing.wait_turn(250, 650).await;
        }

        let page_url = active_route.build_page_url(&channel_id, Some(c), p);
        let html = match fetch_html_attempt(
            &client,
            &page_url,
            &ua,
            active_route.host_header(),
            active_route.referer(),
            &pacing,
        )
        .await
        {
            Ok(h) => h,
            Err(_) => {
                if cfg.auto_rotate_ip && active_route == ActiveRoute::GoogleMasked {
                    let idx_tmp = AtomicUsize::new(p);
                    rotate_google_edge_ip(&resolver, &edge_pool, &idx_tmp).await;
                    match fetch_html_attempt(
                        &client,
                        &page_url,
                        &ua,
                        active_route.host_header(),
                        active_route.referer(),
                        &pacing,
                    )
                    .await
                    {
                        Ok(h2) => h2,
                        Err(_) => break,
                    }
                } else {
                    break;
                }
            }
        };

        let Ok(parsed) = parse_page_posts(&html, &channel_id, cfg.include_media) else {
            break;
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
        match parsed.next_before {
            Some(next_c) if next_c < c => cursor = Some(next_c),
            _ => break,
        }
    }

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

        let concurrency = if cfg.stealth_pacing {
            cfg.max_parallel.clamp(1, 4)
        } else {
            cfg.max_parallel.max(1)
        };
        let sem = Arc::new(Semaphore::new(concurrency));
        let edge_idx = Arc::new(AtomicUsize::new(1));
        let mut join_set = JoinSet::new();

        for (orig_url, kind) in unique_media {
            let permit = sem.clone().acquire_owned().await.unwrap();
            let c = client.clone();
            let dir = dest_dir.clone();
            let max_mb = cfg.max_media_mb;
            let ua_clone = ua.clone();
            let pacing_clone = pacing.clone();
            let resolver_clone = resolver.clone();
            let pool_clone = edge_pool.clone();
            let idx_clone = edge_idx.clone();
            let auto_rotate = cfg.auto_rotate_ip;

            join_set.spawn(async move {
                let _p = permit;
                download_one_asset(
                    c,
                    orig_url,
                    kind,
                    dir,
                    active_route,
                    max_mb,
                    ua_clone,
                    pacing_clone,
                    resolver_clone,
                    pool_clone,
                    idx_clone,
                    auto_rotate,
                )
                .await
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
