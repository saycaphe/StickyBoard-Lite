use crate::model::{BoardData, Note};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SyncRequest {
    pub device_id: String,
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SyncResponse {
    pub ok: bool,
    pub server_device: String,
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncOutcome {
    pub endpoint: String,
    pub changed: bool,
    pub total_notes: usize,
}

const MAX_HTTP_BODY: usize = 4 * 1024 * 1024; // 4 MiB safety limit

/// Start ultra-lightweight HTTP/1.1 sync server on `0.0.0.0:<port>`.
/// Calls `on_updated()` whenever a remote device (Laptop / OnePlus 13R) merges new/edited notes!
pub fn spawn_sync_server<F>(
    port: u16,
    token: String,
    shared_state: Arc<Mutex<BoardData>>,
    save_path: std::path::PathBuf,
    on_updated: F,
) -> std::io::Result<SocketAddr>
where
    F: Fn() + Send + Sync + 'static,
{
    let listener = TcpListener::bind(("0.0.0.0", port))?;
    let local_addr = listener.local_addr()?;
    let on_updated = Arc::new(on_updated);

    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let token_c = token.clone();
            let state_c = Arc::clone(&shared_state);
            let path_c = save_path.clone();
            let cb_c = Arc::clone(&on_updated);
            std::thread::spawn(move || {
                let _ = handle_client(stream, &token_c, &state_c, &path_c, &*cb_c);
            });
        }
    });

    Ok(local_addr)
}

fn read_http_request(stream: &mut TcpStream) -> std::io::Result<(String, String, HashMapHeaders, Vec<u8>)> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let mut raw = Vec::with_capacity(4096);
    let mut buf = [0u8; 4096];
    let header_end = loop {
        let n = stream.read(&mut buf)?;
        if n == 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "eof"));
        }
        raw.extend_from_slice(&buf[..n]);
        if let Some(pos) = find_subsequence(&raw, b"\r\n\r\n") {
            break pos;
        }
        if raw.len() > 64 * 1024 {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "headers too large"));
        }
    };

    let head_str = String::from_utf8_lossy(&raw[..header_end]);
    let mut lines = head_str.split("\r\n");
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").to_string();

    let mut headers = HashMapHeaders::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let content_len: usize = headers
        .get("content-length")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    if content_len > MAX_HTTP_BODY {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "body too large"));
    }

    let mut body = raw[(header_end + 4)..].to_vec();
    while body.len() < content_len {
        let n = stream.read(&mut buf)?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&buf[..n]);
    }
    body.truncate(content_len);
    Ok((method, path, headers, body))
}

type HashMapHeaders = std::collections::HashMap<String, String>;

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn write_http_json(stream: &mut TcpStream, status: &str, json_body: &str) -> std::io::Result<()> {
    let bytes = json_body.as_bytes();
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        bytes.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(bytes)?;
    stream.flush()
}

fn handle_client(
    mut stream: TcpStream,
    expected_token: &str,
    shared_state: &Arc<Mutex<BoardData>>,
    save_path: &std::path::Path,
    on_updated: &dyn Fn(),
) -> std::io::Result<()> {
    let (method, path, headers, body) = read_http_request(&mut stream)?;

    if method == "GET" && path == "/health" {
        let (dev, active_count) = {
            let guard = shared_state.lock().unwrap();
            (guard.sync.device_id.clone(), guard.active_notes().len())
        };
        let resp = format!(
            "{{\"ok\":true,\"app\":\"StickyBoard-Lite\",\"version\":\"0.1.0\",\"device\":\"{}\",\"active_notes\":{}}}",
            dev, active_count
        );
        return write_http_json(&mut stream, "200 OK", &resp);
    }

    // Token auth check for /api/v1/* endpoints
    if !expected_token.is_empty() {
        let provided = headers.get("x-sync-token").map(|s| s.as_str()).unwrap_or("");
        if provided != expected_token {
            return write_http_json(&mut stream, "401 Unauthorized", "{\"ok\":false,\"error\":\"invalid_token\"}");
        }
    }

    if method == "POST" && path == "/api/v1/sync" {
        let req: SyncRequest = match serde_json::from_slice(&body) {
            Ok(r) => r,
            Err(_) => {
                return write_http_json(&mut stream, "400 Bad Request", "{\"ok\":false,\"error\":\"bad_json\"}");
            }
        };

        let (resp_obj, changed) = {
            let mut guard = shared_state.lock().unwrap();
            let changed = guard.merge_remote_notes(&req.notes);
            if changed {
                let _ = guard.save_atomic(save_path);
            }
            (
                SyncResponse {
                    ok: true,
                    server_device: guard.sync.device_id.clone(),
                    notes: guard.syncable_notes(),
                },
                changed,
            )
        };

        let resp_json = serde_json::to_string(&resp_obj).unwrap_or_else(|_| "{\"ok\":false}".to_string());
        write_http_json(&mut stream, "200 OK", &resp_json)?;
        if changed {
            on_updated();
        }
        return Ok(());
    }

    write_http_json(&mut stream, "404 Not Found", "{\"ok\":false,\"error\":\"not_found\"}")
}

/// Client-side sync: tries each URL in order (e.g. LAN `10.20.30.6:18420`, then Tailscale `100.72.95.4:18420`).
pub fn sync_with_servers(
    urls: &[String],
    token: &str,
    device_id: &str,
    local_notes: &[Note],
) -> Result<(String, SyncResponse), String> {
    if urls.is_empty() {
        return Err("No server_urls configured".to_string());
    }
    let syncable: Vec<Note> = local_notes.iter().filter(|n| n.sync_enabled).cloned().collect();
    let req_body = serde_json::to_string(&SyncRequest {
        device_id: device_id.to_string(),
        notes: syncable,
    })
    .map_err(|e| e.to_string())?;

    let mut last_err = String::from("unreachable");
    for url in urls {
        let trimmed = url.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            continue;
        }
        match post_sync_once(trimmed, token, &req_body) {
            Ok(resp) => return Ok((trimmed.to_string(), resp)),
            Err(e) => last_err = format!("{} ({})", trimmed, e),
        }
    }
    Err(last_err)
}

fn parse_host_port(url: &str) -> Result<String, String> {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .unwrap_or(url);
    let host_port = rest.split('/').next().unwrap_or("").trim();
    if host_port.is_empty() {
        return Err("empty host".to_string());
    }
    if host_port.contains(':') {
        Ok(host_port.to_string())
    } else {
        Ok(format!("{}:18420", host_port))
    }
}

fn post_sync_once(base_url: &str, token: &str, body_json: &str) -> Result<SyncResponse, String> {
    let host_port = parse_host_port(base_url)?;
    let addr = host_port
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or_else(|| "cannot resolve host".to_string())?;

    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(1800))
        .map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let req = format!(
        "POST /api/v1/sync HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nX-Sync-Token: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        host_port,
        token,
        body_json.len(),
        body_json
    );
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;

    let mut resp_bytes = Vec::with_capacity(4096);
    stream.read_to_end(&mut resp_bytes).map_err(|e| e.to_string())?;
    let sep = find_subsequence(&resp_bytes, b"\r\n\r\n")
        .ok_or_else(|| "malformed HTTP response".to_string())?;
    let head = String::from_utf8_lossy(&resp_bytes[..sep]);
    let status_line = head.lines().next().unwrap_or("");
    if !status_line.contains("200") {
        return Err(format!("HTTP {}", status_line));
    }
    let body = &resp_bytes[(sep + 4)..];
    serde_json::from_slice::<SyncResponse>(body).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{PopoutBounds, SyncRole};
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn live_http_sync_server_and_client_merge_and_auth() {
        let tmp_dir = std::env::temp_dir().join("stickyboard_sync_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let save_file = tmp_dir.join("notes.json");

        let mut server_data = BoardData::default_with_samples();
        server_data.sync.role = SyncRole::Server;
        server_data.sync.device_id = "pc-350dn".into();
        server_data.notes = vec![
            Note {
                id: "pc-1".into(), title: "From PC".into(), body: "pc body".into(),
                color_rgb: 0xFFF4B8, pinned: true, collapsed: false, popped_out: false,
                popout: PopoutBounds::default(), updated_at_ms: 1000, deleted: false, sync_enabled: true,
            },
            Note {
                id: "pc-local".into(), title: "PC Private".into(), body: "secret local".into(),
                color_rgb: 0xE6DAFF, pinned: false, collapsed: false, popped_out: false,
                popout: PopoutBounds::default(), updated_at_ms: 1100, deleted: false, sync_enabled: false,
            },
        ];
        let shared = Arc::new(Mutex::new(server_data));
        let notify_cnt = Arc::new(AtomicUsize::new(0));
        let notify_clone = Arc::clone(&notify_cnt);

        let addr = spawn_sync_server(0, "secret-token-123".into(), Arc::clone(&shared), save_file.clone(), move || {
            notify_clone.fetch_add(1, Ordering::SeqCst);
        })
        .expect("server bind");

        let url = format!("http://127.0.0.1:{}", addr.port());

        // 1. Wrong token must fail with 401
        let bad = sync_with_servers(&[url.clone()], "wrong-token", "laptop-msi", &[]);
        assert!(bad.is_err());

        // 2. Valid token with 1 synced note + 1 private phone note: only synced notes cross the wire!
        let client_notes = vec![
            Note {
                id: "13r-1".into(), title: "From OnePlus 13R".into(), body: "tailscale ok".into(),
                color_rgb: 0xCDE8FF, pinned: false, collapsed: true, popped_out: false,
                popout: PopoutBounds::default(), updated_at_ms: 2000, deleted: false, sync_enabled: true,
            },
            Note {
                id: "13r-local".into(), title: "13R Private".into(), body: "phone only".into(),
                color_rgb: 0xFFD6E5, pinned: false, collapsed: false, popped_out: false,
                popout: PopoutBounds::default(), updated_at_ms: 2100, deleted: false, sync_enabled: false,
            },
        ];
        let (used_ep, resp) = sync_with_servers(
            &["http://127.0.0.1:1".into(), url.clone()], // tests automatic failover to 2nd URL!
            "secret-token-123",
            "oneplus-13r",
            &client_notes,
        )
        .expect("sync ok");

        assert_eq!(used_ep, url);
        assert!(resp.ok);
        // Only pc-1 and 13r-1 synced; neither pc-local nor 13r-local leaked!
        assert_eq!(resp.notes.len(), 2);
        assert!(resp.notes.iter().all(|n| n.sync_enabled));
        assert!(shared.lock().unwrap().find_note("13r-local").is_none());
        assert!(shared.lock().unwrap().find_note("pc-local").is_some());
        assert_eq!(notify_cnt.load(Ordering::SeqCst), 1);
        assert!(save_file.exists());

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
