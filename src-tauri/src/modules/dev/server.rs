//! Local HTTP receiver for Claude Code http hooks. 127.0.0.1 only, token header required,
//! body capped at 64KB. Never logs bodies or the token.

use super::sessions::HookPayload;
use axum::{Router, body::Bytes, extract::{DefaultBodyLimit, State}, http::{HeaderMap, StatusCode}, routing::post};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::mpsc::UnboundedSender;

pub const MAX_BODY: usize = 64 * 1024;
pub const TOKEN_HEADER: &str = "x-island-token";
pub const HOOK_PATH: &str = "/claude/hook";

struct AppState {
    token: String,
    tx: UnboundedSender<HookPayload>,
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn hook(State(st): State<Arc<AppState>>, headers: HeaderMap, body: Bytes) -> StatusCode {
    let ok = headers.get(TOKEN_HEADER).is_some_and(|v| ct_eq(v.as_bytes(), st.token.as_bytes()));
    if !ok {
        return StatusCode::UNAUTHORIZED;
    }
    match serde_json::from_slice::<HookPayload>(&body) {
        Ok(p) => {
            let _ = st.tx.send(p);
            StatusCode::OK
        }
        Err(_) => StatusCode::BAD_REQUEST,
    }
}

pub fn router(token: String, tx: UnboundedSender<HookPayload>) -> Router {
    Router::new()
        .route(HOOK_PATH, post(hook))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(Arc::new(AppState { token, tx }))
}

/// Bind 127.0.0.1:`port`; if busy try the next ports (a restart may still hold the old
/// socket for a moment, so retry the first port briefly before moving on). Port 0 = any.
pub async fn bind(port: u16, fallbacks: u16) -> anyhow::Result<TcpListener> {
    let mut last = None;
    for i in 0..=fallbacks {
        let p = if port == 0 { 0 } else { port.saturating_add(i) };
        let attempts = if i == 0 { 5 } else { 1 };
        for _ in 0..attempts {
            match TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], p))).await {
                Ok(l) => return Ok(l),
                Err(e) => {
                    last = Some(e);
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        }
    }
    Err(anyhow::anyhow!("cannot bind 127.0.0.1 port {port}: {}", last.map(|e| e.to_string()).unwrap_or_default()))
}

pub async fn serve(listener: TcpListener, token: String, tx: UnboundedSender<HookPayload>) {
    let _ = axum::serve(listener, router(token, tx)).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    async fn start() -> (u16, tokio::sync::mpsc::UnboundedReceiver<HookPayload>) {
        let l = bind(0, 0).await.unwrap();
        assert!(l.local_addr().unwrap().ip().is_loopback());
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(serve(l, "secret".into(), tx));
        (port, rx)
    }

    async fn post(port: u16, token: Option<&str>, body: &[u8]) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let mut req = format!("POST /claude/hook HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
        if let Some(t) = token {
            req.push_str(&format!("X-Island-Token: {t}\r\n"));
        }
        req.push_str("\r\n");
        s.write_all(req.as_bytes()).await.unwrap();
        s.write_all(body).await.unwrap();
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out).await;
        String::from_utf8_lossy(&out).lines().next().unwrap_or("").to_string()
    }

    #[tokio::test]
    async fn accepts_valid_token() {
        let (port, mut rx) = start().await;
        let line = post(port, Some("secret"), br#"{"session_id":"a","hook_event_name":"Stop"}"#).await;
        assert!(line.contains("200"), "{line}");
        let p = tokio::time::timeout(Duration::from_secs(1), rx.recv()).await.unwrap().unwrap();
        assert_eq!(p.session_id.as_deref(), Some("a"));
    }

    #[tokio::test]
    async fn rejects_missing_or_wrong_token() {
        let (port, mut rx) = start().await;
        assert!(post(port, None, b"{}").await.contains("401"));
        assert!(post(port, Some("nope"), b"{}").await.contains("401"));
        assert!(rx.try_recv().is_err());
    }

    #[tokio::test]
    async fn rejects_oversized_body_and_bad_json() {
        let (port, mut rx) = start().await;
        let big = vec![b' '; MAX_BODY + 10];
        assert!(post(port, Some("secret"), &big).await.contains("413"));
        assert!(post(port, Some("secret"), b"not json").await.contains("400"));
        assert!(rx.try_recv().is_err());
    }

    #[tokio::test]
    async fn bind_falls_back_when_busy() {
        let a = bind(0, 0).await.unwrap();
        let port = a.local_addr().unwrap().port();
        let b = bind(port, 3).await.unwrap();
        assert_ne!(b.local_addr().unwrap().port(), port);
    }
}
