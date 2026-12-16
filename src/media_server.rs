use std::path::{Path, PathBuf};

use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub fn start_media_server(root: PathBuf) -> Option<u16> {
    let std_listener = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
    std_listener.set_nonblocking(true).ok()?;
    let port = std_listener.local_addr().ok()?.port();
    let listener = TcpListener::from_std(std_listener).ok()?;

    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let root_clone = root.clone();
            tokio::spawn(async move {
                let _ = handle_client(stream, root_clone).await;
            });
        }
    });

    Some(port)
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

async fn handle_client(mut stream: TcpStream, root: PathBuf) -> std::io::Result<()> {
    let req = read_http_head(&mut stream).await?;
    if req.is_empty() {
        return Ok(());
    }

    let first_line = req.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_path = parts.next().unwrap_or("/");

    if method != "GET" && method != "HEAD" {
        stream
            .write_all(b"HTTP/1.1 405 Method Not Allowed\r\nConnection: close\r\n\r\n")
            .await?;
        return Ok(());
    }

    let clean_rel = raw_path
        .split('?')
        .next()
        .unwrap_or("/")
        .trim_start_matches('/');
    let segments: Vec<&str> = clean_rel.split('/').collect();
    if segments.len() != 2
        || segments.iter().any(|s| {
            s.is_empty() || *s == "." || *s == ".." || s.contains('\\') || s.contains('\0')
        })
    {
        stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n")
            .await?;
        return Ok(());
    }

    let file_path = root.join(segments[0]).join(segments[1]);
    let Ok(mut file) = tokio::fs::File::open(&file_path).await else {
        stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n")
            .await?;
        return Ok(());
    };

    let meta = file.metadata().await?;
    let total_len = meta.len();
    let mime = guess_mime(&file_path);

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
                "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total_len}\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(resp.as_bytes()).await?;
            return Ok(());
        }

        let len = end - start + 1;
        let header = format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Type: {mime}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{end}/{total_len}\r\nContent-Length: {len}\r\nCache-Control: public, max-age=3600\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(header.as_bytes()).await?;

        if method == "GET" {
            file.seek(std::io::SeekFrom::Start(start)).await?;
            let mut limited = file.take(len);
            let _ = tokio::io::copy(&mut limited, &mut stream).await;
        }
    } else {
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nAccept-Ranges: bytes\r\nContent-Length: {total_len}\r\nCache-Control: public, max-age=3600\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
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
        Some("svg") => "image/svg+xml",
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
