use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Clone, PartialEq, Eq)]
pub struct MediaServerInfo {
    pub port: u16,
    pub token: String,
}

fn generate_session_token() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5A17_9C3D);
    let pid = std::process::id() as u64;

    let mut h1 = RandomState::new().build_hasher();
    h1.write_u64(now);
    h1.write_u64(pid);
    let part1 = h1.finish();

    let mut h2 = RandomState::new().build_hasher();
    h2.write_u64(part1 ^ 0xA5A5_5A5A_1234_5678);
    h2.write_u64(now.rotate_left(17));
    let part2 = h2.finish();

    format!("{part1:016x}{part2:016x}")
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn is_safe_segment(seg: &str) -> bool {
    !seg.is_empty()
        && seg != "."
        && seg != ".."
        && !seg.contains("..")
        && !seg.contains('/')
        && !seg.contains('\\')
        && !seg.contains('\0')
        && !seg.starts_with('.')
}

fn is_allowed_host(req: &str, port: u16) -> bool {
    let Some(host_val) = req
        .lines()
        .find(|l| l.to_ascii_lowercase().starts_with("host:"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, v)| v.trim().to_ascii_lowercase())
    else {
        return true;
    };

    host_val == format!("127.0.0.1:{port}")
        || host_val == format!("localhost:{port}")
        || host_val == "127.0.0.1"
        || host_val == "localhost"
}

pub fn start_media_server(root: PathBuf) -> Option<MediaServerInfo> {
    let std_listener = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
    std_listener.set_nonblocking(true).ok()?;
    let port = std_listener.local_addr().ok()?.port();
    let listener = TcpListener::from_std(std_listener).ok()?;
    let token = generate_session_token();

    let token_bg = token.clone();
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let root_clone = root.clone();
            let token_clone = token_bg.clone();
            tokio::spawn(async move {
                let _ = handle_client(stream, root_clone, port, token_clone).await;
            });
        }
    });

    Some(MediaServerInfo { port, token })
}

async fn read_http_head(stream: &mut TcpStream) -> std::io::Result<String> {
    let mut buf = Vec::with_capacity(2048);
    let mut chunk = [0u8; 1024];
    loop {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") || buf.len() >= 16_384 {
            break;
        }
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

async fn send_status(stream: &mut TcpStream, status_line: &str) -> std::io::Result<()> {
    let msg = format!(
        "HTTP/1.1 {status_line}\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(msg.as_bytes()).await
}

async fn handle_client(
    mut stream: TcpStream,
    root_path: PathBuf,
    expected_port: u16,
    token: String,
) -> std::io::Result<()> {
    let Ok(Ok(req)) = tokio::time::timeout(Duration::from_secs(4), read_http_head(&mut stream)).await
    else {
        return Ok(());
    };
    if req.is_empty() {
        return Ok(());
    }

    if !is_allowed_host(&req, expected_port) {
        return send_status(&mut stream, "403 Forbidden").await;
    }

    let first_line = req.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_path = parts.next().unwrap_or("/");

    if method != "GET" && method != "HEAD" {
        return send_status(&mut stream, "405 Method Not Allowed").await;
    }

    let clean_rel = raw_path
        .split('?')
        .next()
        .unwrap_or("/")
        .trim_start_matches('/');
    let segments: Vec<&str> = clean_rel.split('/').collect();
    if segments.len() != 3 || !constant_time_eq(segments[0].as_bytes(), token.as_bytes()) {
        return send_status(&mut stream, "403 Forbidden").await;
    }

    let channel_seg = segments[1];
    let file_seg = segments[2];
    if !is_safe_segment(channel_seg)
        || !is_safe_segment(file_seg)
        || file_seg == "posts.json"
        || file_seg.ends_with(".tmp")
        || file_seg.to_ascii_lowercase().ends_with(".svg")
    {
        return send_status(&mut stream, "404 Not Found").await;
    }

    let Ok(root_canon) = tokio::fs::canonicalize(&root_path).await else {
        return send_status(&mut stream, "404 Not Found").await;
    };
    let candidate = root_canon.join(channel_seg).join(file_seg);
    let Ok(canon_file) = tokio::fs::canonicalize(&candidate).await else {
        return send_status(&mut stream, "404 Not Found").await;
    };
    if !canon_file.starts_with(&root_canon) {
        return send_status(&mut stream, "403 Forbidden").await;
    }

    let Ok(mut file) = tokio::fs::File::open(&canon_file).await else {
        return send_status(&mut stream, "404 Not Found").await;
    };

    let meta = file.metadata().await?;
    if !meta.is_file() {
        return send_status(&mut stream, "404 Not Found").await;
    }
    let total_len = meta.len();
    let mime = guess_mime(&canon_file);

    let security_headers = "X-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'none'; sandbox\r\nReferrer-Policy: no-referrer\r\nCache-Control: private, max-age=3600\r\nConnection: close";

    let range_header = req
        .lines()
        .find(|l| l.to_ascii_lowercase().starts_with("range:"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, v)| v.trim().to_string());

    if let Some(range_val) = range_header.filter(|v| v.starts_with("bytes=")) {
        let spec = range_val.trim_start_matches("bytes=");
        let (start_s, end_s) = spec.split_once('-').unwrap_or(("0", ""));
        let start = start_s.parse::<u64>().unwrap_or(0);
        let end = if end_s.is_empty() {
            total_len.saturating_sub(1)
        } else {
            end_s
                .parse::<u64>()
                .unwrap_or(total_len.saturating_sub(1))
                .min(total_len.saturating_sub(1))
        };

        if start > end || start >= total_len {
            let resp = format!(
                "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total_len}\r\n{security_headers}\r\n\r\n"
            );
            stream.write_all(resp.as_bytes()).await?;
            return Ok(());
        }

        let len = end - start + 1;
        let header = format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Type: {mime}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{end}/{total_len}\r\nContent-Length: {len}\r\n{security_headers}\r\n\r\n"
        );
        stream.write_all(header.as_bytes()).await?;

        if method == "GET" {
            file.seek(std::io::SeekFrom::Start(start)).await?;
            let mut limited = file.take(len);
            let _ = tokio::io::copy(&mut limited, &mut stream).await;
        }
    } else {
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nAccept-Ranges: bytes\r\nContent-Length: {total_len}\r\n{security_headers}\r\n\r\n"
        );
        stream.write_all(header.as_bytes()).await?;

        if method == "GET" {
            let _ = tokio::io::copy(&mut file, &mut stream).await;
        }
    }

    Ok(())
}

fn guess_mime(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mov") => "video/quicktime",
        Some("ogg") => "audio/ogg",
        Some("mp3") => "audio/mpeg",
        Some("m4a") => "audio/mp4",
        Some("wav") => "audio/wav",
        _ => "application/octet-stream",
    }
}
