use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use md5::{Digest, Md5};
use regex::Regex;
use reqwest::dns::{Name, Resolve, Resolving};
use reqwest::header::{
    HeaderMap, HeaderValue, ACCEPT, ACCEPT_LANGUAGE, CACHE_CONTROL, HOST, REFERER,
    UPGRADE_INSECURE_REQUESTS, USER_AGENT,
};
use reqwest::{Client, Proxy, StatusCode};
use scraper::{Html, Selector};
use tokio::net::TcpStream;
use tokio::sync::{RwLock, Semaphore};
use tokio::task::JoinSet;
use url::Url;

use crate::models::{ChannelArchive, DownloadConfig, MediaItem, MediaKind, PostItem};
use crate::storage::{channel_dir, load_archive, save_archive};

#[derive(Clone, Copy)]
pub(crate) struct BrowserProfile {
    pub(crate) ua: &'static str,
    pub(crate) sec_ch_ua: &'static str,
    pub(crate) sec_ch_ua_mobile: &'static str,
    pub(crate) sec_ch_ua_platform: &'static str,
}

pub(crate) const BROWSER_PROFILES: &[BrowserProfile] = &[
    BrowserProfile {
        ua: "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
        sec_ch_ua: r#""Google Chrome";v="131", "Chromium";v="131", "Not_A Brand";v="24""#,
        sec_ch_ua_mobile: "?1",
        sec_ch_ua_platform: r#""Android""#,
    },
    BrowserProfile {
        ua: "Mozilla/5.0 (Linux; Android 14; SM-S918B) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Mobile Safari/537.36",
        sec_ch_ua: r#""Chromium";v="130", "Google Chrome";v="130", "Not?A_Brand";v="99""#,
        sec_ch_ua_mobile: "?1",
        sec_ch_ua_platform: r#""Android""#,
    },
    BrowserProfile {
        ua: "Mozilla/5.0 (Linux; Android 13; 22101316G) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
        sec_ch_ua: r#""Google Chrome";v="131", "Chromium";v="131", "Not_A Brand";v="24""#,
        sec_ch_ua_mobile: "?1",
        sec_ch_ua_platform: r#""Android""#,
    },
    BrowserProfile {
        ua: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        sec_ch_ua: r#""Google Chrome";v="131", "Chromium";v="131", "Not_A Brand";v="24""#,
        sec_ch_ua_mobile: "?0",
        sec_ch_ua_platform: r#""Windows""#,
    },
];

/// Verified Anycast Google Frontend (GFE) edge VIPs used as initial/fallback seed pool.
pub(crate) const FALLBACK_GOOGLE_IPS: &[&str] = &[
    "216.239.38.120",
    "216.239.36.120",
    "216.239.34.120",
    "216.239.32.120",
];

pub(crate) fn translate_goog_host(orig_host: &str) -> String {
    if orig_host.ends_with(".translate.goog") {
        orig_host.to_string()
    } else {
        format!(
            "{}.translate.goog",
            orig_host.replace('-', "--").replace('.', "-")
        )
    }
}

/// Direct IP-literal DoH resolvers so DNS bootstrap never depends on ISP DNS.
const DOH_ENDPOINTS: &[&str] = &[
    "https://1.1.1.1/dns-query",
    "https://1.0.0.1/dns-query",
    "https://8.8.8.8/resolve",
    "https://8.8.4.4/resolve",
    "https://9.9.9.9/dns-query",
    "https://149.112.112.112/dns-query",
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
static BR_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<br\s*/?>").unwrap());
static TAG_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());
static BEFORE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bbefore=(\d+)").unwrap());

static MAIN_SEL: LazyLock<Selector> = LazyLock::new(|| Selector::parse("main").unwrap());
static HEADER_TITLE_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(".tgme_channel_info_header_title span, .tgme_channel_info_header_title, .tgme_page_title span, .tgme_page_title").unwrap()
});
static TITLE_SEL: LazyLock<Selector> = LazyLock::new(|| Selector::parse("title").unwrap());
static DESC_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".tgme_channel_info_description").unwrap());
static SUBS_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(".tgme_channel_info_counter .counter_value, .tgme_header_counter").unwrap()
});
static AVATAR_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(".tgme_channel_info_header .tgme_page_photo_image img[src], .tgme_page_photo_image img[src], .tgme_widget_message_user_photo img[src]").unwrap()
});
static USER_PHOTO_IMG_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".tgme_widget_message_user_photo img[src]").unwrap());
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
static REPLY_AUTHOR_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(".tgme_widget_message_author_name, .tgme_widget_message_author").unwrap()
});
static REPLY_TEXT_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(".tgme_widget_message_metatext, .tgme_widget_message_text").unwrap()
});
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
pub(crate) struct EdgeDnsResolver {
    overrides: Arc<RwLock<HashMap<String, Vec<SocketAddr>>>>,
    use_doh: bool,
    proxy_url: String,
    insecure: bool,
}

impl EdgeDnsResolver {
    pub(crate) fn new(
        initial_map: HashMap<String, Vec<SocketAddr>>,
        use_doh: bool,
        proxy_url: String,
        insecure: bool,
    ) -> Self {
        Self {
            overrides: Arc::new(RwLock::new(initial_map)),
            use_doh,
            proxy_url,
            insecure,
        }
    }
}

impl Resolve for EdgeDnsResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let overrides = self.overrides.clone();
        let use_doh = self.use_doh;
        let proxy_url = self.proxy_url.clone();
        let insecure = self.insecure;

        Box::pin(async move {
            let host = name.as_str().to_ascii_lowercase();
            if let Ok(ip) = host.parse::<IpAddr>() {
                return Ok(Box::new(vec![SocketAddr::new(ip, 0)].into_iter()) as reqwest::dns::Addrs);
            }

            {
                let guard = overrides.read().await;
                if let Some(addrs) = guard.get(&host)
                    && !addrs.is_empty()
                {
                    return Ok(Box::new(addrs.clone().into_iter()) as reqwest::dns::Addrs);
                }
            }

            // Dynamic on-demand DoH for CDN / media / sub-hosts so no domain leaks to ISP DNS
            if use_doh {
                let doh_ips = doh_resolve_ipv4(&host, &proxy_url, insecure).await;
                if !doh_ips.is_empty() {
                    let addrs: Vec<SocketAddr> =
                        doh_ips.into_iter().map(|ip| SocketAddr::new(ip, 0)).collect();
                    let mut guard = overrides.write().await;
                    guard.insert(host.clone(), addrs.clone());
                    return Ok(Box::new(addrs.into_iter()) as reqwest::dns::Addrs);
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
    slowdown_x100: AtomicU64,
    rng_state: AtomicU64,
}

impl PacingState {
    fn new(stealth: bool) -> Self {
        let seed = now_ms() ^ 0x9E37_79B9_7F4A_7C15;
        Self {
            stealth,
            cooldown_until_ms: AtomicU64::new(0),
            slowdown_x100: AtomicU64::new(100),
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
            tokio::time::sleep(Duration::from_millis((until - now).min(10_000))).await;
        }
        if self.stealth && max_jitter_ms > min_jitter_ms {
            let mult = self.slowdown_x100.load(Ordering::Relaxed).clamp(100, 400);
            let span = max_jitter_ms - min_jitter_ms;
            let base = min_jitter_ms + (self.next_u64() % span);
            let scaled = (base.saturating_mul(mult)) / 100;
            tokio::time::sleep(Duration::from_millis(scaled.min(3500))).await;
        }
    }

    fn trigger_cooldown(&self, duration_ms: u64, severe: bool) {
        let target = now_ms().saturating_add(duration_ms);
        self.cooldown_until_ms.fetch_max(target, Ordering::Relaxed);
        if severe {
            let cur = self.slowdown_x100.load(Ordering::Relaxed);
            let bumped = (cur.saturating_add(65)).min(400);
            self.slowdown_x100.store(bumped, Ordering::Relaxed);
        }
    }

    fn record_success(&self) {
        let cur = self.slowdown_x100.load(Ordering::Relaxed);
        if cur > 100 {
            let decayed = cur.saturating_sub(15).max(100);
            self.slowdown_x100.store(decayed, Ordering::Relaxed);
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(1)
}

/// Rejects ISP filtering sinkholes (10.10.34.x), private/loopback/CGNAT/link-local/reserved IPs,
/// and IPv4-mapped IPv6 addresses (`::ffff:...`) to prevent DNS rebinding and SSRF.
fn is_clean_public_ipv4(v4: Ipv4Addr) -> bool {
    let oct = v4.octets();
    !v4.is_private()
        && !v4.is_loopback()
        && !v4.is_link_local()
        && !v4.is_multicast()
        && !v4.is_unspecified()
        && !v4.is_broadcast()
        && oct[0] != 0
        && oct[0] != 10
        && !(oct[0] == 100 && (oct[1] & 0xC0) == 64)
        && !(oct[0] == 192 && oct[1] == 0 && oct[2] == 0)
        && !(oct[0] == 192 && oct[1] == 0 && oct[2] == 2)
        && !(oct[0] == 198 && (oct[1] == 18 || oct[1] == 19))
        && !(oct[0] == 198 && oct[1] == 51 && oct[2] == 100)
        && !(oct[0] == 203 && oct[1] == 0 && oct[2] == 113)
        && oct[0] < 224
}

fn is_clean_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_clean_public_ipv4(v4),
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_clean_public_ipv4(mapped);
            }
            let seg = v6.segments();
            let is_ula = (seg[0] & 0xfe00) == 0xfc00;
            let is_unicast_ll = (seg[0] & 0xffc0) == 0xfe80;
            let is_doc = seg[0] == 0x2001 && seg[1] == 0x0db8;
            !v6.is_loopback()
                && !v6.is_unspecified()
                && !v6.is_multicast()
                && !is_ula
                && !is_unicast_ll
                && !is_doc
        }
    }
}

pub(crate) fn is_safe_remote_url(u: &Url) -> bool {
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() {
        return false;
    }
    let Some(host) = u.host_str() else {
        return false;
    };
    let clean_host = host.trim_matches(|c| c == '[' || c == ']');
    if clean_host.eq_ignore_ascii_case("localhost") {
        return false;
    }
    if let Ok(ip) = clean_host.parse::<IpAddr>() {
        return is_clean_public_ip(ip);
    }
    true
}

pub(crate) fn normalize_proxy_url(raw: &str) -> String {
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
            if rec_type == 1
                && let Some(data) = ans.get("data").and_then(|d| d.as_str())
                && let Ok(ip) = data.parse::<Ipv4Addr>()
            {
                let ip_addr = IpAddr::V4(ip);
                if is_clean_public_ip(ip_addr) && !out.contains(&ip_addr) {
                    out.push(ip_addr);
                }
            }
        }
    }
    out
}

/// Races 6 DoH providers simultaneously and returns early as soon as 2 healthy providers respond,
/// avoiding long stalls when one DNS IP is blackholed by an ISP.
pub(crate) async fn doh_resolve_ipv4(host: &str, proxy_url: &str, insecure: bool) -> Vec<IpAddr> {
    let mut builder = Client::builder()
        .connect_timeout(Duration::from_millis(2800))
        .timeout(Duration::from_millis(3600))
        .tcp_nodelay(true)
        .redirect(reqwest::redirect::Policy::none())
        .danger_accept_invalid_certs(insecure);

    if !proxy_url.trim().is_empty()
        && let Ok(p) = Proxy::all(&normalize_proxy_url(proxy_url))
    {
        builder = builder.proxy(p);
    }

    let Ok(client) = builder.build() else {
        return Vec::new();
    };

    let mut set = JoinSet::new();
    for base in DOH_ENDPOINTS {
        let c = client.clone();
        let url = format!("{base}?name={host}&type=A");
        set.spawn(async move { query_doh_endpoint(&c, &url).await });
    }

    let mut merged = Vec::new();
    let mut healthy_providers = 0usize;
    let deadline = Instant::now() + Duration::from_millis(3600);

    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        match tokio::time::timeout(remaining, set.join_next()).await {
            Ok(Some(Ok(ips))) => {
                if !ips.is_empty() {
                    healthy_providers += 1;
                    for ip in ips {
                        if !merged.contains(&ip) {
                            merged.push(ip);
                        }
                    }
                    if healthy_providers >= 2 {
                        break;
                    }
                }
            }
            Ok(Some(Err(_))) => continue,
            Ok(None) | Err(_) => break,
        }
    }
    merged
}

/// Probes candidate edge IPs on TCP:443 in parallel and sorts fastest-reachable IPs first.
pub(crate) async fn probe_and_rank_edge_ips(candidates: Vec<IpAddr>, has_proxy: bool) -> Vec<IpAddr> {
    if has_proxy || candidates.len() <= 1 {
        return candidates;
    }

    let mut set = JoinSet::new();
    for ip in &candidates {
        let ip_copy = *ip;
        set.spawn(async move {
            let start = Instant::now();
            let res = tokio::time::timeout(
                Duration::from_millis(1600),
                TcpStream::connect(SocketAddr::new(ip_copy, 443)),
            )
            .await;
            match res {
                Ok(Ok(_stream)) => Some((ip_copy, start.elapsed())),
                _ => None,
            }
        });
    }

    let mut reachable: Vec<(IpAddr, Duration)> = Vec::new();
    while let Some(res) = set.join_next().await {
        if let Ok(Some(pair)) = res {
            reachable.push(pair);
        }
    }

    if reachable.is_empty() {
        return candidates;
    }

    reachable.sort_by_key(|&(_, rtt)| rtt);
    let mut ordered: Vec<IpAddr> = reachable.into_iter().map(|(ip, _)| ip).collect();
    for ip in candidates {
        if !ordered.contains(&ip) {
            ordered.push(ip);
        }
    }
    ordered
}

fn sanitize_href(raw: &str) -> Option<String> {
    let decoded = html_escape::decode_html_entities(raw);
    let cleaned: String = decoded
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let normalized = if cleaned.starts_with('/') && !cleaned.starts_with("//") {
        format!("https://t.me{cleaned}")
    } else {
        cleaned
    };
    let Ok(parsed) = Url::parse(&normalized) else {
        return None;
    };
    match parsed.scheme() {
        "https" | "http" => {
            if !parsed.username().is_empty() || parsed.password().is_some() {
                return None;
            }
            Some(normalized)
        }
        "tg" => Some(normalized),
        _ => None,
    }
}

fn sanitize_dom_element<'a>(
    el_ref: scraper::ElementRef<'a>,
    out: &mut String,
) {
    use scraper::Node;
    for child in el_ref.children() {
        match child.value() {
            Node::Text(t) => {
                let s: &str = t;
                out.push_str(&html_escape::encode_text(s));
            }
            Node::Element(el) => {
                let tag = el.name().to_ascii_lowercase();
                // Drop active/dangerous subtrees entirely (DOM XSS prevention)
                if matches!(
                    tag.as_str(),
                    "script"
                        | "style"
                        | "iframe"
                        | "frame"
                        | "frameset"
                        | "object"
                        | "embed"
                        | "applet"
                        | "svg"
                        | "math"
                        | "form"
                        | "input"
                        | "button"
                        | "textarea"
                        | "select"
                        | "option"
                        | "meta"
                        | "link"
                        | "base"
                        | "noscript"
                        | "template"
                        | "title"
                        | "img"
                        | "video"
                        | "audio"
                ) {
                    continue;
                }

                let Some(child_ref) = scraper::ElementRef::wrap(child) else {
                    continue;
                };

                if tag == "br" {
                    out.push_str("<br>");
                    continue;
                }

                if tag == "a" {
                    if let Some(safe_url) = el.attr("href").and_then(sanitize_href) {
                        let escaped_url = html_escape::encode_double_quoted_attribute(&safe_url);
                        out.push_str(&format!(
                            r#"<a href="{escaped_url}" target="_blank" rel="noopener noreferrer nofollow">"#
                        ));
                        sanitize_dom_element(child_ref, out);
                        out.push_str("</a>");
                    } else {
                        sanitize_dom_element(child_ref, out);
                    }
                    continue;
                }

                // Allowlist of safe Telegram rich-text formatting elements
                if matches!(
                    tag.as_str(),
                    "b" | "strong"
                        | "i"
                        | "em"
                        | "u"
                        | "ins"
                        | "s"
                        | "del"
                        | "strike"
                        | "code"
                        | "pre"
                        | "blockquote"
                        | "p"
                        | "div"
                        | "span"
                        | "tg-spoiler"
                        | "tg-emoji"
                ) {
                    let is_spoiler = tag == "tg-spoiler"
                        || el
                            .attr("class")
                            .map(|c| c.split_whitespace().any(|cls| cls == "tg-spoiler"))
                            .unwrap_or(false);
                    if is_spoiler {
                        out.push_str(r#"<span class="tg-spoiler" tabindex="0">"#);
                        sanitize_dom_element(child_ref, out);
                        out.push_str("</span>");
                    } else {
                        out.push('<');
                        out.push_str(&tag);
                        out.push('>');
                        sanitize_dom_element(child_ref, out);
                        out.push_str("</");
                        out.push_str(&tag);
                        out.push('>');
                    }
                } else {
                    // Unwrap unknown benign tags to their sanitized inner content
                    sanitize_dom_element(child_ref, out);
                }
            }
            _ => {}
        }
    }
}

/// DOM-based HTML allowlist sanitizer replacing regex blacklists (prevents XSS & script injection).
fn sanitize_post_html(raw: &str) -> String {
    let fragment = Html::parse_fragment(raw);
    let mut out = String::with_capacity(raw.len());
    sanitize_dom_element(fragment.root_element(), &mut out);
    out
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

pub(crate) fn hardened_redirect_policy() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() > 5 {
            return attempt.stop();
        }
        if !is_safe_remote_url(attempt.url()) {
            return attempt.error("Blocked unsafe or non-HTTPS redirect");
        }
        attempt.follow()
    })
}

pub(crate) fn build_client_with_timeouts(
    proxy_raw: &str,
    insecure: bool,
    resolver: Arc<EdgeDnsResolver>,
    http1_only: bool,
    connect_secs: u64,
    total_secs: u64,
) -> Result<Client, String> {
    let mut builder = Client::builder()
        .connect_timeout(Duration::from_secs(connect_secs))
        .timeout(Duration::from_secs(total_secs))
        .tcp_nodelay(true)
        .tcp_keepalive(Some(Duration::from_secs(30)))
        .pool_max_idle_per_host(6)
        .cookie_store(true)
        .redirect(hardened_redirect_policy())
        .dns_resolver(resolver)
        .danger_accept_invalid_certs(insecure);

    builder = if http1_only {
        builder.http1_only()
    } else {
        builder.http2_adaptive_window(true)
    };

    if !proxy_raw.trim().is_empty() {
        let norm_proxy = normalize_proxy_url(proxy_raw);
        let proxy = Proxy::all(&norm_proxy)
            .map_err(|e| format!("آدرس پراکسی نامعتبر است '{norm_proxy}': {e}"))?;
        builder = builder.proxy(proxy);
    }

    builder
        .build()
        .map_err(|e| format!("خطا در ساخت کلاینت شبکه: {e}"))
}

fn build_client(
    cfg: &DownloadConfig,
    resolver: Arc<EdgeDnsResolver>,
    http1_only: bool,
) -> Result<Client, String> {
    build_client_with_timeouts(&cfg.proxy, cfg.insecure, resolver, http1_only, 12, 55)
}

struct ActiveTransport {
    client: Client,
    profile_idx: usize,
    edge_idx: usize,
}

struct TransportManager {
    cfg: DownloadConfig,
    edge_pool: Vec<IpAddr>,
    seed_cache: HashMap<String, Vec<SocketAddr>>,
    active: RwLock<ActiveTransport>,
    rotation_count: AtomicUsize,
    prefer_http1: AtomicBool,
}

impl TransportManager {
    fn new(
        cfg: DownloadConfig,
        edge_pool: Vec<IpAddr>,
        seed_cache: HashMap<String, Vec<SocketAddr>>,
        initial_client: Client,
        initial_profile_idx: usize,
        initial_edge_idx: usize,
    ) -> Self {
        Self {
            cfg,
            edge_pool,
            seed_cache,
            active: RwLock::new(ActiveTransport {
                client: initial_client,
                profile_idx: initial_profile_idx,
                edge_idx: initial_edge_idx,
            }),
            rotation_count: AtomicUsize::new(0),
            prefer_http1: AtomicBool::new(false),
        }
    }

    async fn current(&self) -> (Client, BrowserProfile) {
        let guard = self.active.read().await;
        let profile = BROWSER_PROFILES[guard.profile_idx % BROWSER_PROFILES.len()];
        (guard.client.clone(), profile)
    }

    /// Creates a brand-new `Client` pinned to the next Google Edge IP so HTTP/2 sockets are
    /// genuinely replaced rather than reusing an already-throttled/blocked connection.
    async fn rotate_session(&self, force_http1: bool) -> Option<(Client, BrowserProfile, IpAddr)> {
        if self.edge_pool.is_empty() {
            return None;
        }
        if force_http1 {
            self.prefer_http1.store(true, Ordering::Relaxed);
        }

        let rot = self.rotation_count.fetch_add(1, Ordering::Relaxed) + 1;
        let mut guard = self.active.write().await;
        let next_edge_idx = (guard.edge_idx + rot) % self.edge_pool.len();
        let next_profile_idx = (guard.profile_idx + 1) % BROWSER_PROFILES.len();
        let ip = self.edge_pool[next_edge_idx];

        let mut map = self.seed_cache.clone();
        map.insert("www.google.com".to_string(), vec![SocketAddr::new(ip, 0)]);

        let resolver = Arc::new(EdgeDnsResolver::new(
            map,
            self.cfg.use_doh,
            normalize_proxy_url(&self.cfg.proxy),
            self.cfg.insecure,
        ));
        let use_http1 = force_http1 || self.prefer_http1.load(Ordering::Relaxed);

        if let Ok(new_client) = build_client(&self.cfg, resolver, use_http1) {
            guard.client = new_client.clone();
            guard.edge_idx = next_edge_idx;
            guard.profile_idx = next_profile_idx;
            let profile = BROWSER_PROFILES[next_profile_idx];
            Some((new_client, profile, ip))
        } else {
            None
        }
    }

    async fn build_direct_doh_client(&self) -> Option<Client> {
        let resolver = Arc::new(EdgeDnsResolver::new(
            self.seed_cache.clone(),
            self.cfg.use_doh,
            normalize_proxy_url(&self.cfg.proxy),
            self.cfg.insecure,
        ));
        build_client(&self.cfg, resolver, self.prefer_http1.load(Ordering::Relaxed)).ok()
    }
}

fn build_browser_headers(
    profile: BrowserProfile,
    host_header: Option<&str>,
    referer: Option<&str>,
    fetch_site: &'static str,
) -> HeaderMap {
    let mut headers = HeaderMap::new();
    if let Ok(v) = HeaderValue::from_str(profile.ua) {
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
    headers.insert("sec-ch-ua", HeaderValue::from_static(profile.sec_ch_ua));
    headers.insert(
        "sec-ch-ua-mobile",
        HeaderValue::from_static(profile.sec_ch_ua_mobile),
    );
    headers.insert(
        "sec-ch-ua-platform",
        HeaderValue::from_static(profile.sec_ch_ua_platform),
    );
    headers.insert("sec-fetch-site", HeaderValue::from_static(fetch_site));
    headers.insert("sec-fetch-mode", HeaderValue::from_static("navigate"));
    headers.insert("sec-fetch-dest", HeaderValue::from_static("document"));

    if let Some(ref_val) = referer
        && let Ok(v) = HeaderValue::from_str(ref_val)
    {
        headers.insert(REFERER, v);
    }
    if let Some(h) = host_header
        && let Ok(hv) = HeaderValue::from_str(h)
    {
        headers.insert(HOST, hv);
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
    profile: BrowserProfile,
    host_header: Option<&str>,
    referer: Option<&str>,
    fetch_site: &'static str,
    pacing: &PacingState,
) -> Result<String, HtmlFetchError> {
    let delays = [550u64, 1500];
    let mut last_err = String::new();

    for attempt in 0..=delays.len() {
        pacing.wait_turn(140, 360).await;
        let headers = build_browser_headers(profile, host_header, referer, fetch_site);

        match client.get(url).headers(headers).send().await {
            Ok(resp) => {
                let status = resp.status();
                if status.is_success() {
                    if resp.content_length().map(|l| l > 12 * 1024 * 1024).unwrap_or(false) {
                        return Err(HtmlFetchError::HttpFatal(
                            "حجم صفحه بیش از حد مجاز امنیتی است.".to_string(),
                        ));
                    }
                    match resp.text().await {
                        Ok(txt) => {
                            if txt.len() > 12 * 1024 * 1024 {
                                return Err(HtmlFetchError::HttpFatal(
                                    "حجم صفحه بیش از حد مجاز امنیتی است.".to_string(),
                                ));
                            }
                            if detect_google_challenge(&txt) {
                                pacing.trigger_cooldown(3200, true);
                                return Err(HtmlFetchError::RateLimitedOrChallenge(
                                    "چالش امنیتی/محدودیت گوگل (CAPTCHA)".to_string(),
                                ));
                            }
                            pacing.record_success();
                            return Ok(txt);
                        }
                        Err(e) => last_err = format!("خطا در خواندن پاسخ: {e}"),
                    }
                } else if status == StatusCode::TOO_MANY_REQUESTS {
                    pacing.trigger_cooldown(3800, true);
                    return Err(HtmlFetchError::RateLimitedOrChallenge("HTTP 429".to_string()));
                } else {
                    last_err = format!("HTTP {status}");
                    if !is_retryable_status(status) {
                        return Err(HtmlFetchError::HttpFatal(last_err));
                    }
                    pacing.trigger_cooldown(1600, false);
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
    fn build_page_url(self, channel_id: &str, cursor: Option<i64>, variant: usize) -> String {
        match self {
            Self::GoogleMasked => {
                let qs = match variant % 4 {
                    0 => "_x_tr_sl=el&_x_tr_tl=en&_x_tr_hl=en&_x_tr_pto=wapp",
                    1 => "_x_tr_sl=auto&_x_tr_tl=en&_x_tr_hl=en-US&_x_tr_pto=wapp",
                    2 => "_x_tr_sl=de&_x_tr_tl=en&_x_tr_hl=en&_x_tr_pto=wapp",
                    _ => "_x_tr_sl=fr&_x_tr_tl=en&_x_tr_hl=en&_x_tr_pto=tc",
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

    fn initial_referer(self) -> (Option<&'static str>, &'static str) {
        match self {
            Self::GoogleMasked | Self::TranslateDirect => {
                (Some("https://translate.google.com/"), "cross-site")
            }
            Self::TelegramDirect => (None, "none"),
        }
    }
}

struct ParsedPage {
    title: Option<String>,
    description: String,
    subscribers: String,
    avatar_url: Option<String>,
    posts: Vec<PostItem>,
    next_before: Option<i64>,
}

fn parse_reply_target_id(href: &str) -> Option<i64> {
    let clean = href.split(['?', '#']).next()?;
    clean.trim_end_matches('/').rsplit('/').next()?.parse::<i64>().ok()
}

fn is_non_post_media_element(el: scraper::ElementRef<'_>) -> bool {
    const EXCLUDED_CLASSES: &[&str] = &[
        "tgme_widget_message_user",
        "tgme_widget_message_user_photo",
        "tgme_widget_message_author",
        "tgme_widget_message_forwarded_from",
        "tgme_widget_message_reply",
        "tgme_widget_message_link_preview",
        "tgme_widget_message_reactions",
        "tgme_widget_message_service_date",
        "tgme_channel_info",
        "emoji",
    ];
    let has_excluded = |node: scraper::ElementRef<'_>| -> bool {
        node.value()
            .attr("class")
            .map(|cls| {
                cls.split_whitespace()
                    .any(|c| EXCLUDED_CLASSES.contains(&c))
            })
            .unwrap_or(false)
    };
    if has_excluded(el) {
        return true;
    }
    el.ancestors()
        .filter_map(scraper::ElementRef::wrap)
        .any(has_excluded)
}

fn clean_html_title(raw: &str) -> String {
    let trimmed = WS_RE.replace_all(raw.trim(), " ").to_string();
    trimmed
        .trim_end_matches("– Telegram")
        .trim_end_matches("- Telegram")
        .trim_start_matches("Telegram: Contact ")
        .trim_start_matches("Telegram: View ")
        .trim()
        .to_string()
}

fn parse_page_posts(html: &str, channel_id: &str, include_media: bool) -> Result<ParsedPage, String> {
    let doc = Html::parse_document(html);

    if doc.select(&MAIN_SEL).next().is_none() {
        return Err(
            "محتوای کانال یافت نشد؛ ممکن است کانال خصوصی، نامعتبر یا مسدود باشد.".to_string(),
        );
    }

    let title = doc
        .select(&HEADER_TITLE_SEL)
        .next()
        .map(|el| {
            let raw = el.text().collect::<String>();
            WS_RE.replace_all(raw.trim(), " ").to_string()
        })
        .filter(|s| !s.is_empty())
        .or_else(|| {
            doc.select(&TITLE_SEL)
                .next()
                .map(|el| clean_html_title(&el.text().collect::<String>()))
                .filter(|s| !s.is_empty())
        });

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

    let avatar_url = doc
        .select(&AVATAR_SEL)
        .next()
        .and_then(|el| el.value().attr("src"))
        .map(|s| html_escape::decode_html_entities(s).to_string())
        .filter(|s| Url::parse(s).is_ok_and(|u| is_safe_remote_url(&u)));

    let mut excluded_avatar_keys: HashSet<String> = HashSet::new();
    if let Some(ref av) = avatar_url {
        excluded_avatar_keys.insert(normalize_cache_key(av));
    }
    for el in doc.select(&USER_PHOTO_IMG_SEL) {
        if let Some(src) = el.value().attr("src") {
            let dec = html_escape::decode_html_entities(src).to_string();
            excluded_avatar_keys.insert(normalize_cache_key(&dec));
        }
    }

    let mut next_before = doc
        .select(&MORE_SEL)
        .next()
        .and_then(|el| el.value().attr("data-before"))
        .and_then(|s| s.parse::<i64>().ok());

    if next_before.is_none()
        && let Some(href) = doc
            .select(&MORE_SEL)
            .next()
            .and_then(|el| el.value().attr("href"))
    {
        next_before = BEFORE_RE
            .captures(href)
            .and_then(|c| c.get(1))
            .and_then(|m| m.as_str().parse::<i64>().ok());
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

        let (reply_to_id, reply_author, reply_preview) = if let Some(rel) = wrap.select(&REPLY_SEL).next() {
            let target_id = rel.value().attr("href").and_then(parse_reply_target_id);
            let r_author = rel
                .select(&REPLY_AUTHOR_SEL)
                .next()
                .map(|el| {
                    let raw = el.text().collect::<String>();
                    WS_RE.replace_all(raw.trim(), " ").to_string()
                })
                .unwrap_or_default();
            let r_text = rel
                .select(&REPLY_TEXT_SEL)
                .next()
                .map(|el| {
                    let raw = el.text().collect::<String>();
                    WS_RE.replace_all(raw.trim(), " ").to_string()
                })
                .unwrap_or_else(|| {
                    let raw = rel.text().collect::<String>();
                    let full = WS_RE.replace_all(raw.trim(), " ").to_string();
                    if !r_author.is_empty() && full.starts_with(&r_author) {
                        full[r_author.len()..].trim().to_string()
                    } else {
                        full
                    }
                });
            (target_id, r_author, r_text)
        } else {
            (None, String::new(), String::new())
        };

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
            let Ok(u) = Url::parse(&decoded) else {
                return;
            };
            let key = normalize_cache_key(&decoded);
            if !is_safe_remote_url(&u)
                || seen_urls.contains(&decoded)
                || excluded_avatar_keys.contains(&key)
            {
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
            if is_non_post_media_element(el) {
                continue;
            }
            if let Some(style) = el.value().attr("style") {
                for caps in BG_RE.captures_iter(style) {
                    if let Some(m) = caps.get(1) {
                        push_media(MediaKind::Image, m.as_str());
                    }
                }
            }
        }

        for el in wrap.select(&IMG_SEL) {
            if is_non_post_media_element(el) {
                continue;
            }
            if let Some(src) = el.value().attr("src") {
                push_media(MediaKind::Image, src);
            }
        }

        for el in wrap.select(&VIDEO_SEL) {
            if is_non_post_media_element(el) {
                continue;
            }
            if let Some(poster) = el.value().attr("poster") {
                push_media(MediaKind::Image, poster);
            }
            if include_media && let Some(src) = el.value().attr("src") {
                push_media(MediaKind::Video, src);
            }
        }

        if include_media {
            for el in wrap.select(&SOURCE_SEL) {
                if !is_non_post_media_element(el)
                    && let Some(src) = el.value().attr("src")
                {
                    push_media(MediaKind::Video, src);
                }
            }
            for el in wrap.select(&AUDIO_SEL) {
                if !is_non_post_media_element(el)
                    && let Some(src) = el.value().attr("src")
                {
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
            reply_to_id,
            reply_author,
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
        avatar_url,
        posts,
        next_before,
    })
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

/// Restores original `cdn*.telegram-cdn.org` or `cdn*.telesco.pe` URL if `orig_url` was wrapped
/// through `*.translate.goog` so direct DoH fallback can reach Telegram CDNs cleanly.
fn unwrap_translate_cdn_url(raw_url: &str) -> String {
    let Ok(mut u) = Url::parse(raw_url) else {
        return raw_url.to_string();
    };
    if let Some(host) = u.host_str().map(|h| h.to_string())
        && let Some(prefix) = host.strip_suffix(".translate.goog")
    {
        let restored = prefix.replace("--", "\x00").replace('.', "").replace('-', ".").replace('\x00', "-");
        let _ = u.set_host(Some(&restored));
    }
    let clean = normalize_cache_key(u.as_str());
    clean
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

    match kind {
        MediaKind::Image => "jpg",
        MediaKind::Video => "mp4",
        MediaKind::Audio => "ogg",
    }
}

fn is_html_error(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)])
        .trim_start()
        .to_ascii_lowercase();
    head.starts_with("<!doctype")
        || head.starts_with("<html")
        || head.starts_with("<head")
        || head.starts_with("<body")
        || head.starts_with("<svg")
        || head.starts_with("<script")
        || (head.starts_with("<?xml") && head.contains("<svg"))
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
    transport: Arc<TransportManager>,
    pacing: Arc<PacingState>,
    orig_url: String,
    kind: MediaKind,
    dest_dir: std::path::PathBuf,
    route: ActiveRoute,
    max_media_mb: u64,
) -> (String, Option<String>) {
    let canon_key = normalize_cache_key(&orig_url);
    let hash = md5_hex(&canon_key);
    if let Some(existing) = find_cached_asset(&dest_dir, &hash) {
        return (orig_url, Some(existing));
    }
    let legacy_hash = md5_hex(&orig_url);
    if legacy_hash != hash
        && let Some(existing) = find_cached_asset(&dest_dir, &legacy_hash)
    {
        return (orig_url, Some(existing));
    }

    let Ok(mut parsed) = Url::parse(&orig_url) else {
        return (orig_url, None);
    };
    if !is_safe_remote_url(&parsed) {
        return (orig_url, None);
    }

    let (masked_url, masked_host) = match route {
        ActiveRoute::TelegramDirect | ActiveRoute::TranslateDirect => (orig_url.clone(), None),
        ActiveRoute::GoogleMasked => {
            let orig_host = parsed.host_str().unwrap_or("").to_string();
            let translated_host = translate_goog_host(&orig_host);
            let _ = parsed.set_host(Some("www.google.com"));
            let _ = parsed.set_port(None);
            (parsed.to_string(), Some(translated_host))
        }
    };

    let is_heavy = matches!(kind, MediaKind::Video | MediaKind::Audio);
    let max_bytes = max_media_mb.saturating_mul(1024 * 1024);
    let delays = [500u64, 1500, 2800];

    for attempt in 0..=delays.len() {
        pacing.wait_turn(90, 240).await;

        let is_final_fallback = attempt == delays.len()
            && route == ActiveRoute::GoogleMasked
            && (transport.cfg.use_doh || !transport.cfg.proxy.trim().is_empty());

        let (client, profile) = transport.current().await;
        let (target_url, host_override, active_client) = if is_final_fallback {
            // Try direct Telegram CDN via DoH if Google masked route repeatedly failed
            if let Some(dc) = transport.build_direct_doh_client().await {
                (unwrap_translate_cdn_url(&orig_url), None, dc)
            } else {
                (masked_url.clone(), masked_host.clone(), client)
            }
        } else {
            (masked_url.clone(), masked_host.clone(), client)
        };

        let mut headers = HeaderMap::new();
        if let Ok(v) = HeaderValue::from_str(profile.ua) {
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
        headers.insert("sec-ch-ua", HeaderValue::from_static(profile.sec_ch_ua));
        headers.insert(
            "sec-ch-ua-mobile",
            HeaderValue::from_static(profile.sec_ch_ua_mobile),
        );
        headers.insert(
            "sec-ch-ua-platform",
            HeaderValue::from_static(profile.sec_ch_ua_platform),
        );
        headers.insert("sec-fetch-site", HeaderValue::from_static("same-origin"));
        headers.insert("sec-fetch-mode", HeaderValue::from_static("no-cors"));
        if let Some(ref th) = host_override
            && let Ok(hv) = HeaderValue::from_str(th)
        {
            headers.insert(HOST, hv);
        }

        let resp = match active_client.get(&target_url).headers(headers).send().await {
            Ok(r) => r,
            Err(_) => {
                if transport.cfg.auto_rotate_ip && route == ActiveRoute::GoogleMasked {
                    let _ = transport.rotate_session(attempt >= 1).await;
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
                    pacing.trigger_cooldown(3000, true);
                    if transport.cfg.auto_rotate_ip && route == ActiveRoute::GoogleMasked {
                        let _ = transport.rotate_session(false).await;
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
                if transport.cfg.auto_rotate_ip && route == ActiveRoute::GoogleMasked {
                    let _ = transport.rotate_session(true).await;
                }
                if attempt < delays.len() {
                    tokio::time::sleep(Duration::from_millis(delays[attempt])).await;
                    continue;
                }
                return (orig_url, None);
            }
        };

        if bytes.is_empty() || is_html_error(&bytes) {
            if is_html_error(&bytes) && attempt < delays.len() {
                pacing.trigger_cooldown(2400, true);
                if transport.cfg.auto_rotate_ip && route == ActiveRoute::GoogleMasked {
                    let _ = transport.rotate_session(false).await;
                }
                tokio::time::sleep(Duration::from_millis(delays[attempt])).await;
                continue;
            }
            return (orig_url, None);
        }
        if is_heavy && max_media_mb > 0 && (bytes.len() as u64) > max_bytes {
            return (orig_url, None);
        }

        pacing.record_success();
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
) -> (Vec<IpAddr>, HashMap<String, Vec<SocketAddr>>, Vec<IpAddr>) {
    let mut raw_google_ips: Vec<IpAddr> = Vec::new();
    if let Ok(user_ip) = cfg.google_ip.trim().parse::<IpAddr>()
        && is_clean_public_ip(user_ip)
    {
        raw_google_ips.push(user_ip);
    }

    let mut tme_ips: Vec<IpAddr> = Vec::new();
    let mut translate_ips: Vec<IpAddr> = Vec::new();

    if cfg.use_doh {
        on_progress("کشف آی‌پی‌های تمیز از ۶ سرور DNS-over-HTTPS...".to_string());
        let (doh_gg, doh_tr, doh_tme) = tokio::join!(
            doh_resolve_ipv4("www.google.com", &cfg.proxy, cfg.insecure),
            doh_resolve_ipv4("t-me.translate.goog", &cfg.proxy, cfg.insecure),
            doh_resolve_ipv4("t.me", &cfg.proxy, cfg.insecure),
        );
        for ip in doh_gg {
            if !raw_google_ips.contains(&ip) {
                raw_google_ips.push(ip);
            }
        }
        for ip in &doh_tr {
            if !raw_google_ips.contains(ip) {
                raw_google_ips.push(*ip);
            }
        }
        translate_ips = doh_tr;
        tme_ips = doh_tme;
    }

    for &s in FALLBACK_GOOGLE_IPS {
        if let Ok(ip) = s.parse::<IpAddr>()
            && !raw_google_ips.contains(&ip)
        {
            raw_google_ips.push(ip);
        }
    }

    let has_proxy = !cfg.proxy.trim().is_empty();
    if !has_proxy && raw_google_ips.len() > 1 {
        on_progress("تست پینگ و حذف آی‌پی‌های مسدود شده...".to_string());
    }
    let google_ips = probe_and_rank_edge_ips(raw_google_ips, has_proxy).await;

    let mut seed_cache = HashMap::new();
    if let Some(&first_gg) = google_ips.first() {
        seed_cache.insert(
            "www.google.com".to_string(),
            vec![SocketAddr::new(first_gg, 0)],
        );
    }
    if !translate_ips.is_empty() {
        seed_cache.insert(
            "t-me.translate.goog".to_string(),
            translate_ips
                .iter()
                .map(|&ip| SocketAddr::new(ip, 0))
                .collect(),
        );
    }
    if !tme_ips.is_empty() {
        seed_cache.insert(
            "t.me".to_string(),
            tme_ips.iter().map(|&ip| SocketAddr::new(ip, 0)).collect(),
        );
    }

    (google_ips, seed_cache, translate_ips)
}

async fn connect_and_fetch_first_page(
    cfg: &DownloadConfig,
    channel_id: &str,
    pacing: &PacingState,
    edge_pool: &[IpAddr],
    seed_cache: &HashMap<String, Vec<SocketAddr>>,
    translate_ips: &[IpAddr],
    on_progress: &mut impl FnMut(String),
) -> Result<(Arc<TransportManager>, ActiveRoute, String), String> {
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

    let start_profile = (now_ms() as usize) % BROWSER_PROFILES.len();
    let mut saw_challenge = false;
    let mut last_err = String::new();
    let norm_proxy = normalize_proxy_url(&cfg.proxy);

    for route in routes {
        if route == ActiveRoute::GoogleMasked {
            let max_ips = if cfg.auto_rotate_ip {
                edge_pool.len().min(6)
            } else {
                1
            };

            for idx in 0..max_ips {
                let ip = edge_pool[idx];
                let mut map = seed_cache.clone();
                map.insert("www.google.com".to_string(), vec![SocketAddr::new(ip, 0)]);

                if idx > 0 {
                    on_progress(format!("چرخش به آی‌پی لبه {ip} با سشن تازه..."));
                }

                let profile_idx = (start_profile + idx) % BROWSER_PROFILES.len();
                let profile = BROWSER_PROFILES[profile_idx];
                let url = route.build_page_url(channel_id, None, idx);
                let (referer, fetch_site) = route.initial_referer();

                // First try HTTP/2, then fall back to HTTP/1.1 if DPI stalls/resets the stream
                for &use_http1 in &[false, true] {
                    let resolver = Arc::new(EdgeDnsResolver::new(
                        map.clone(),
                        cfg.use_doh,
                        norm_proxy.clone(),
                        cfg.insecure,
                    ));
                    let client = build_client(cfg, resolver, use_http1)?;
                    match fetch_html_attempt(
                        &client,
                        &url,
                        profile,
                        route.host_header(),
                        referer,
                        fetch_site,
                        pacing,
                    )
                    .await
                    {
                        Ok(html) => {
                            let manager = Arc::new(TransportManager::new(
                                cfg.clone(),
                                edge_pool.to_vec(),
                                seed_cache.clone(),
                                client,
                                profile_idx,
                                idx,
                            ));
                            if use_http1 {
                                manager.prefer_http1.store(true, Ordering::Relaxed);
                            }
                            return Ok((manager, route, html));
                        }
                        Err(HtmlFetchError::RateLimitedOrChallenge(msg)) => {
                            saw_challenge = true;
                            last_err = msg;
                            break;
                        }
                        Err(HtmlFetchError::Network(msg)) => {
                            last_err = msg;
                            if !use_http1 {
                                continue;
                            }
                        }
                        Err(HtmlFetchError::HttpFatal(msg)) => {
                            last_err = msg;
                            break;
                        }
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

            let profile = BROWSER_PROFILES[start_profile];
            let url = route.build_page_url(channel_id, None, 0);
            let (referer, fetch_site) = route.initial_referer();
            let resolver = Arc::new(EdgeDnsResolver::new(
                seed_cache.clone(),
                cfg.use_doh,
                norm_proxy.clone(),
                cfg.insecure,
            ));
            let client = build_client(cfg, resolver, false)?;
            match fetch_html_attempt(
                &client,
                &url,
                profile,
                route.host_header(),
                referer,
                fetch_site,
                pacing,
            )
            .await
            {
                Ok(html) => {
                    let manager = Arc::new(TransportManager::new(
                        cfg.clone(),
                        edge_pool.to_vec(),
                        seed_cache.clone(),
                        client,
                        start_profile,
                        0,
                    ));
                    return Ok((manager, route, html));
                }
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
    let pacing = Arc::new(PacingState::new(cfg.stealth_pacing));

    let mut existing_avatar: Option<String> = None;
    let mut existing_map: BTreeMap<i64, PostItem> = BTreeMap::new();
    let mut purged_urls: HashSet<String> = HashSet::new();
    if cfg.sync_existing
        && let Ok(prev) = load_archive(archives_root, &channel_id)
    {
        existing_avatar = prev.avatar_file;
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

    let (edge_pool, seed_cache, translate_ips) = build_edge_pools(cfg, &mut on_progress).await;

    on_progress(format!("دریافت صفحه‌ی 1 از {pages_target} برای @{channel_id}..."));
    let (transport, mut active_route, first_html) = connect_and_fetch_first_page(
        cfg,
        &channel_id,
        &pacing,
        &edge_pool,
        &seed_cache,
        &translate_ips,
        &mut on_progress,
    )
    .await?;

    let first_parsed = parse_page_posts(&first_html, &channel_id, cfg.include_media)?;
    let mut channel_title = first_parsed.title;
    let mut channel_desc = first_parsed.description;
    let mut channel_subs = first_parsed.subscribers;
    let avatar_url = first_parsed.avatar_url;
    let mut cursor = first_parsed.next_before;
    let mut prev_page_url = active_route.build_page_url(&channel_id, None, 0);

    let mut fetched_pages: Vec<Vec<PostItem>> = vec![first_parsed.posts];

    for p in 2..=pages_target {
        let Some(c) = cursor else {
            break;
        };
        on_progress(format!("دریافت صفحه‌ی {p} از {pages_target} برای @{channel_id}..."));
        if cfg.stealth_pacing {
            pacing.wait_turn(280, 720).await;
        }

        let mut page_html: Option<String> = None;
        let page_url = active_route.build_page_url(&channel_id, Some(c), p);
        let (client, profile) = transport.current().await;

        match fetch_html_attempt(
            &client,
            &page_url,
            profile,
            active_route.host_header(),
            Some(&prev_page_url),
            "same-origin",
            &pacing,
        )
        .await
        {
            Ok(h) => page_html = Some(h),
            Err(err) => {
                let need_http1 = matches!(err, HtmlFetchError::Network(_));
                if cfg.auto_rotate_ip {
                    // 1) Try fresh Client + next Google Edge IP + rotated browser fingerprint
                    if let Some((new_client, new_profile, new_ip)) =
                        transport.rotate_session(need_http1).await
                    {
                        on_progress(format!("بازیابی صفحه {p} با آی‌پی لبه {new_ip}..."));
                        if let Ok(h2) = fetch_html_attempt(
                            &new_client,
                            &page_url,
                            new_profile,
                            active_route.host_header(),
                            Some(&prev_page_url),
                            "same-origin",
                            &pacing,
                        )
                        .await
                        {
                            page_html = Some(h2);
                        }
                    }

                    // 2) Mid-pagination route switch if current route was hard-throttled
                    if page_html.is_none() && active_route == ActiveRoute::GoogleMasked {
                        let fallback_routes: Vec<ActiveRoute> = {
                            let mut v = Vec::new();
                            if !translate_ips.is_empty() {
                                v.push(ActiveRoute::TranslateDirect);
                            }
                            if cfg.use_doh || !cfg.proxy.trim().is_empty() {
                                v.push(ActiveRoute::TelegramDirect);
                            }
                            v
                        };
                        for fb_route in fallback_routes {
                            let fb_url = fb_route.build_page_url(&channel_id, Some(c), p);
                            if let Some(dc) = transport.build_direct_doh_client().await
                                && let Ok(h_fb) = fetch_html_attempt(
                                    &dc,
                                    &fb_url,
                                    profile,
                                    fb_route.host_header(),
                                    fb_route.initial_referer().0,
                                    "cross-site",
                                    &pacing,
                                )
                                .await
                            {
                                active_route = fb_route;
                                page_html = Some(h_fb);
                                break;
                            }
                        }
                    }
                }
            }
        }

        let Some(html) = page_html else {
            break;
        };
        let Ok(parsed) = parse_page_posts(&html, &channel_id, cfg.include_media) else {
            break;
        };

        prev_page_url = page_url;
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

    crate::storage::ensure_nomedia_marker(&crate::storage::app_workspace_root());
    let dest_dir = channel_dir(archives_root, &channel_id);
    std::fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Failed to create archive folder: {e}"))?;
    crate::storage::harden_dir_perms(archives_root);
    crate::storage::harden_dir_perms(&dest_dir);

    let mut unique_media: HashMap<String, MediaKind> = HashMap::new();
    if let Some(ref av_url) = avatar_url {
        let need_avatar = existing_avatar
            .as_ref()
            .map(|f| !dest_dir.join(f).is_file())
            .unwrap_or(true);
        if need_avatar {
            unique_media.insert(av_url.clone(), MediaKind::Image);
        }
    }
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
            cfg.max_parallel.clamp(1, 3)
        } else {
            cfg.max_parallel.max(1)
        };
        let sem = Arc::new(Semaphore::new(concurrency));
        let mut join_set = JoinSet::new();

        for (orig_url, kind) in unique_media {
            let permit = sem.clone().acquire_owned().await.unwrap();
            let tm = transport.clone();
            let pacing_clone = pacing.clone();
            let dir = dest_dir.clone();
            let max_mb = cfg.max_media_mb;

            join_set.spawn(async move {
                let _p = permit;
                download_one_asset(tm, pacing_clone, orig_url, kind, dir, active_route, max_mb)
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
        if let Some(ref av_url) = avatar_url
            && let Some(fname) = downloaded_map.get(av_url)
        {
            existing_avatar = Some(fname.clone());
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
        avatar_file: existing_avatar,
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
