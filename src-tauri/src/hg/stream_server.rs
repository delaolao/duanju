// SPDX-License-Identifier: GPL-3.0-only
// Native async Tokio HTTP/1.1 Keep-Alive Range streaming server with TCP_NODELAY.

use super::{EpisodeStream, HgEngine};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const IDLE_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_KEEPALIVE_REQUESTS: usize = 200;
const COALESCE_THRESHOLD: usize = 256 * 1024;
const STREAM_WRITE_CHUNK: usize = 128 * 1024;

struct ServerReadyGuard {
    engine: Arc<HgEngine>,
}

impl Drop for ServerReadyGuard {
    fn drop(&mut self) {
        self.engine.set_server_ready(false);
    }
}

pub async fn start_stream_server(engine: Arc<HgEngine>) -> Result<u16, String> {
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| format!("绑定本地流媒体端口失败: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("读取本地流媒体端口失败: {e}"))?
        .port();

    let accept_engine = engine.clone();
    tokio::spawn(async move {
        accept_engine.set_server_ready(true);
        let _ready_guard = ServerReadyGuard {
            engine: accept_engine.clone(),
        };
        let mut backoff = Duration::from_millis(100);
        loop {
            match listener.accept().await {
                Ok((socket, _)) => {
                    backoff = Duration::from_millis(100);
                    let _ = socket.set_nodelay(true);
                    let conn_engine = accept_engine.clone();
                    tokio::spawn(async move {
                        let _ = handle_connection(socket, conn_engine).await;
                    });
                }
                Err(err) => {
                    // A transient accept failure (e.g. EMFILE) must not silently kill
                    // the loopback stream server while `status().ready` still reports
                    // the bound port as healthy.
                    eprintln!("[stream-server] accept failed: {err}");
                    tokio::time::sleep(backoff).await;
                    backoff = (backoff * 2).min(Duration::from_secs(2));
                }
            }
        }
    });

    Ok(port)
}

fn parse_query(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in raw.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.find('=') {
            Some(at) => (&pair[..at], &pair[at + 1..]),
            None => (pair, ""),
        };
        map.insert(k.to_string(), v.to_string());
    }
    map
}

enum ByteRange {
    Full,
    Partial(usize, usize),
    Invalid,
}

fn parse_range(header: Option<&str>, total: usize) -> ByteRange {
    let Some(raw) = header else {
        return ByteRange::Full;
    };
    let trimmed = raw.trim();
    let Some(spec) = trimmed
        .strip_prefix("bytes=")
        .or_else(|| trimmed.strip_prefix("BYTES="))
    else {
        return ByteRange::Invalid;
    };
    let first = spec.split(',').next().unwrap_or("").trim();
    let Some((start_s, end_s)) = first.split_once('-') else {
        return ByteRange::Invalid;
    };
    if total == 0 {
        return ByteRange::Invalid;
    }
    if start_s.is_empty() && end_s.is_empty() {
        return ByteRange::Invalid;
    }
    if start_s.is_empty() {
        let Ok(suffix) = end_s.parse::<usize>() else {
            return ByteRange::Invalid;
        };
        if suffix == 0 {
            return ByteRange::Invalid;
        }
        let start = total.saturating_sub(suffix);
        return ByteRange::Partial(start, total - 1);
    }
    let Ok(start) = start_s.parse::<usize>() else {
        return ByteRange::Invalid;
    };
    if start >= total {
        return ByteRange::Invalid;
    }
    let end = if end_s.is_empty() {
        total - 1
    } else {
        match end_s.parse::<usize>() {
            Ok(e) => e.min(total - 1),
            Err(_) => return ByteRange::Invalid,
        }
    };
    if end < start {
        return ByteRange::Invalid;
    }
    ByteRange::Partial(start, end)
}

async fn write_response(stream: &mut TcpStream, header: &str, body: &[u8]) -> std::io::Result<()> {
    if body.is_empty() {
        stream.write_all(header.as_bytes()).await
    } else if body.len() <= COALESCE_THRESHOLD {
        let mut combined = Vec::with_capacity(header.len() + body.len());
        combined.extend_from_slice(header.as_bytes());
        combined.extend_from_slice(body);
        stream.write_all(&combined).await
    } else {
        stream.write_all(header.as_bytes()).await?;
        stream.write_all(body).await
    }
}

async fn write_simple(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
    keep_alive: bool,
) -> std::io::Result<()> {
    let conn = if keep_alive { "keep-alive" } else { "close" };
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, HEAD, OPTIONS\r\nAccess-Control-Allow-Headers: Range\r\nAccess-Control-Expose-Headers: Content-Range, Content-Length, Accept-Ranges\r\nConnection: {conn}\r\n\r\n",
        body.len()
    );
    write_response(stream, &header, body).await
}

async fn handle_connection(mut stream: TcpStream, engine: Arc<HgEngine>) -> std::io::Result<()> {
    let mut read_buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 2048];

    for _ in 0..MAX_KEEPALIVE_REQUESTS {
        let header_end = loop {
            if let Some(pos) = read_buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos;
            }
            if read_buf.len() > 16384 {
                return Ok(());
            }
            match tokio::time::timeout(IDLE_TIMEOUT, stream.read(&mut tmp)).await {
                Ok(Ok(0)) => return Ok(()),
                Ok(Ok(n)) => read_buf.extend_from_slice(&tmp[..n]),
                _ => return Ok(()),
            }
        };

        let header_bytes = read_buf[..header_end].to_vec();
        read_buf.drain(..header_end + 4);

        let req_text = String::from_utf8_lossy(&header_bytes);
        let mut lines = req_text.split("\r\n");
        let Some(req_line) = lines.next() else {
            return Ok(());
        };
        let mut parts = req_line.split_whitespace();
        let method = parts.next().unwrap_or("");
        let target = parts.next().unwrap_or("");
        let version = parts.next().unwrap_or("HTTP/1.1");

        let mut range_header: Option<String> = None;
        let mut keep_alive = version.eq_ignore_ascii_case("HTTP/1.1");
        for line in lines {
            if line.is_empty() {
                break;
            }
            if let Some((k, v)) = line.split_once(':') {
                if k.eq_ignore_ascii_case("range") {
                    range_header = Some(v.trim().to_string());
                } else if k.eq_ignore_ascii_case("connection") {
                    let val = v.trim();
                    if val.eq_ignore_ascii_case("close") {
                        keep_alive = false;
                    } else if val.eq_ignore_ascii_case("keep-alive") {
                        keep_alive = true;
                    }
                }
            }
        }

        if method == "OPTIONS" {
            write_simple(&mut stream, "204 No Content", "text/plain", b"", keep_alive).await?;
            if !keep_alive {
                break;
            }
            continue;
        }
        if method != "GET" && method != "HEAD" {
            write_simple(
                &mut stream,
                "405 Method Not Allowed",
                "text/plain",
                b"method not allowed",
                false,
            )
            .await?;
            break;
        }

        let (path, query_str) = match target.split_once('?') {
            Some((p, q)) => (p, q),
            None => (target, ""),
        };

        if path == "/health" {
            write_simple(
                &mut stream,
                "200 OK",
                "application/json",
                br#"{"ok":true}"#,
                keep_alive,
            )
            .await?;
            if !keep_alive {
                break;
            }
            continue;
        }

        if path != "/stream" {
            write_simple(&mut stream, "404 Not Found", "text/plain", b"not found", keep_alive).await?;
            if !keep_alive {
                break;
            }
            continue;
        }

        let params = parse_query(query_str);
        let token = params.get("token").map(String::as_str).unwrap_or("");
        if !engine.verify_token(token) {
            write_simple(&mut stream, "401 Unauthorized", "text/plain", b"unauthorized", false).await?;
            break;
        }

        let series_id = params.get("series_id").map(String::as_str).unwrap_or("");
        let vid = params.get("vid").map(String::as_str).unwrap_or("");
        let quality = params.get("quality").map(String::as_str).unwrap_or("auto");
        if series_id.is_empty() || vid.is_empty() {
            write_simple(&mut stream, "400 Bad Request", "text/plain", b"missing params", false).await?;
            break;
        }

        let ep_stream = match engine.open_episode_stream(series_id, vid, quality).await {
            Ok(s) => s,
            Err(err) => {
                write_simple(
                    &mut stream,
                    "502 Bad Gateway",
                    "text/plain; charset=utf-8",
                    err.as_bytes(),
                    false,
                )
                .await?;
                break;
            }
        };

        let conn_hdr = if keep_alive {
            "Connection: keep-alive\r\nKeep-Alive: timeout=15, max=200"
        } else {
            "Connection: close"
        };
        let total = ep_stream.total_len();
        let stream_ok = match parse_range(range_header.as_deref(), total) {
            ByteRange::Invalid => {
                let header = format!(
                    "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\nAccess-Control-Allow-Origin: *\r\n{conn_hdr}\r\n\r\n"
                );
                stream.write_all(header.as_bytes()).await?;
                true
            }
            ByteRange::Partial(start, end) => {
                let len = end - start + 1;
                let header = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Type: video/mp4\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {len}\r\nCache-Control: private, max-age=300\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Expose-Headers: Content-Range, Content-Length, Accept-Ranges\r\n{conn_hdr}\r\n\r\n"
                );
                if method == "HEAD" {
                    stream.write_all(header.as_bytes()).await?;
                    true
                } else {
                    write_episode_range(&mut stream, &header, &ep_stream, start, end).await?
                }
            }
            ByteRange::Full => {
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nAccept-Ranges: bytes\r\nContent-Length: {total}\r\nCache-Control: private, max-age=300\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Expose-Headers: Content-Range, Content-Length, Accept-Ranges\r\n{conn_hdr}\r\n\r\n"
                );
                if method == "HEAD" || total == 0 {
                    stream.write_all(header.as_bytes()).await?;
                    true
                } else {
                    write_episode_range(&mut stream, &header, &ep_stream, 0, total - 1).await?
                }
            }
        };

        if !keep_alive || !stream_ok {
            break;
        }
    }

    Ok(())
}

/// Streams a `[start..=end]` byte range to the HTTP client.
/// For completed in-memory buffers this is a single coalesced write; for progressive
/// streams it sends headers immediately and streams decrypted chunks as they arrive.
async fn write_episode_range(
    stream: &mut TcpStream,
    header: &str,
    ep_stream: &EpisodeStream,
    start: usize,
    end: usize,
) -> std::io::Result<bool> {
    match ep_stream {
        EpisodeStream::Complete(buf) => {
            write_response(stream, header, &buf[start..=end]).await?;
            Ok(true)
        }
        EpisodeStream::Progressive(_) => {
            let mut pos = start;
            let first = match ep_stream.read_chunk(pos, end, STREAM_WRITE_CHUNK).await {
                Ok(chunk) if !chunk.is_empty() => chunk,
                _ => {
                    stream.write_all(header.as_bytes()).await?;
                    return Ok(false);
                }
            };
            write_response(stream, header, &first).await?;
            pos += first.len();

            while pos <= end {
                match ep_stream.read_chunk(pos, end, STREAM_WRITE_CHUNK).await {
                    Ok(chunk) if !chunk.is_empty() => {
                        stream.write_all(&chunk).await?;
                        pos += chunk.len();
                    }
                    _ => return Ok(false),
                }
            }
            Ok(true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_range_handles_full_partial_suffix_and_invalid_ranges() {
        assert!(matches!(parse_range(None, 100), ByteRange::Full));
        assert!(matches!(
            parse_range(Some("bytes=0-9"), 100),
            ByteRange::Partial(0, 9)
        ));
        assert!(matches!(
            parse_range(Some("bytes=90-"), 100),
            ByteRange::Partial(90, 99)
        ));
        assert!(matches!(
            parse_range(Some("bytes=-10"), 100),
            ByteRange::Partial(90, 99)
        ));
        assert!(matches!(
            parse_range(Some("bytes=-1000"), 100),
            ByteRange::Partial(0, 99)
        ));
        assert!(matches!(
            parse_range(Some("bytes=50-500"), 100),
            ByteRange::Partial(50, 99)
        ));
        assert!(matches!(
            parse_range(Some("bytes=0-0"), 1),
            ByteRange::Partial(0, 0)
        ));

        for bad in [
            "bytes=100-",
            "bytes=9-2",
            "bytes=-0",
            "bytes=abc-def",
            "items=0-1",
            "bytes=",
        ] {
            assert!(
                matches!(parse_range(Some(bad), 100), ByteRange::Invalid),
                "range {bad} should be invalid"
            );
        }
        assert!(matches!(parse_range(Some("bytes=0-0"), 0), ByteRange::Invalid));
    }
}
