use crate::JunoCore;
use crate::error::{AppError, AppResult};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use uuid::Uuid;

pub const LOCAL_API_TOKEN_SECRET_KEY: &str = "local_api_token";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalApiConfig {
    /// Must be strictly loopback (`127.0.0.1` or `[::1]`). Any non-loopback bind is rejected.
    pub bind_addr: SocketAddr,
}

impl Default for LocalApiConfig {
    fn default() -> Self {
        Self {
            bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        }
    }
}

pub struct LocalApiHandle {
    pub addr: SocketAddr,
    shutdown_tx: Option<oneshot::Sender<()>>,
    join: tokio::task::JoinHandle<()>,
}

impl LocalApiHandle {
    pub async fn shutdown(mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        let _ = self.join.await;
    }
}

/// Ensures a Bearer token exists in the `SecretStore` (macOS Keychain in production)
/// and returns its value. Never writes the token to SQLite or logs.
pub fn ensure_local_api_token(core: &JunoCore) -> AppResult<String> {
    if let Some(existing) = core.secrets.get_internal(LOCAL_API_TOKEN_SECRET_KEY)? {
        let trimmed = existing.expose_secret().trim().to_owned();
        if !trimmed.is_empty() {
            return Ok(trimmed);
        }
    }
    let token = format!("juno_local_{}", Uuid::new_v4().simple());
    core.secrets.set(
        LOCAL_API_TOKEN_SECRET_KEY,
        &SecretString::from(token.clone()),
    )?;
    Ok(token)
}

/// Constant-time byte slice equality to prevent timing leaks on Bearer tokens.
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Starts an opt-in loopback-only HTTP/1.1 JSON API server bound strictly to loopback.
pub async fn start_local_api(
    core: Arc<JunoCore>,
    config: LocalApiConfig,
) -> AppResult<LocalApiHandle> {
    if !config.bind_addr.ip().is_loopback() {
        return Err(AppError::permission_denied(format!(
            "Local API must bind strictly to a loopback address (127.0.0.1 or ::1); refused {}",
            config.bind_addr
        )));
    }

    // Ensure token exists in SecretStore before listening.
    let _ = ensure_local_api_token(&core)?;

    let listener = TcpListener::bind(config.bind_addr)
        .await
        .map_err(|e| AppError::internal(format!("Failed to bind local API listener: {e}")))?;
    let addr = listener
        .local_addr()
        .map_err(|e| AppError::internal(format!("Failed to resolve local API address: {e}")))?;

    let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();

    let join = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = &mut shutdown_rx => break,
                accepted = listener.accept() => {
                    let Ok((mut stream, _peer)) = accepted else {
                        break;
                    };
                    let core_clone = core.clone();
                    tokio::spawn(async move {
                        let mut buf = vec![0u8; 8192];
                        let n = match stream.read(&mut buf).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => n,
                        };
                        let req_text = String::from_utf8_lossy(&buf[..n]);
                        let (status_line, body) = handle_http_request(&core_clone, &req_text);
                        let resp = format!(
                            "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        );
                        let _ = stream.write_all(resp.as_bytes()).await;
                    });
                }
            }
        }
    });

    Ok(LocalApiHandle {
        addr,
        shutdown_tx: Some(shutdown_tx),
        join,
    })
}

fn handle_http_request(core: &JunoCore, raw: &str) -> (&'static str, String) {
    let mut lines = raw.lines();
    let Some(request_line) = lines.next() else {
        return (
            "400 Bad Request",
            r#"{"error":"Malformed HTTP request"}"#.to_owned(),
        );
    };
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    if method != "GET" {
        return (
            "405 Method Not Allowed",
            r#"{"error":"Only GET endpoints are exposed by the local read-only API"}"#.to_owned(),
        );
    }

    if path == "/health" {
        return (
            "200 OK",
            serde_json::json!({
                "status": "ok",
                "service": "juno-local-api",
                "version": env!("CARGO_PKG_VERSION"),
            })
            .to_string(),
        );
    }

    // Extract Authorization: Bearer <token>
    let mut provided_token: Option<&str> = None;
    for line in lines {
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("authorization")
        {
            let v = v.trim();
            if let Some(tok) = v
                .strip_prefix("Bearer ")
                .or_else(|| v.strip_prefix("bearer "))
            {
                provided_token = Some(tok.trim());
            }
        }
    }

    let expected = match core.secrets.get_internal(LOCAL_API_TOKEN_SECRET_KEY) {
        Ok(Some(t)) if !t.expose_secret().trim().is_empty() => t,
        _ => {
            return (
                "503 Service Unavailable",
                r#"{"error":"Local API token unavailable in SecretStore"}"#.to_owned(),
            );
        }
    };

    let authorized = provided_token
        .map(|tok| ct_eq(tok.as_bytes(), expected.expose_secret().trim().as_bytes()))
        .unwrap_or(false);

    if !authorized {
        return (
            "401 Unauthorized",
            r#"{"error":"Missing or invalid Bearer token"}"#.to_owned(),
        );
    }

    match path {
        "/v1/overview" => match core.shell_overview() {
            Ok(data) => (
                "200 OK",
                serde_json::to_string(&data).unwrap_or_else(|_| "{}".to_owned()),
            ),
            Err(e) => (
                "500 Internal Server Error",
                serde_json::json!({"error": e.to_string()}).to_string(),
            ),
        },
        "/v1/agents" => match core.agents.list(false) {
            Ok(data) => (
                "200 OK",
                serde_json::to_string(&data).unwrap_or_else(|_| "[]".to_owned()),
            ),
            Err(e) => (
                "500 Internal Server Error",
                serde_json::json!({"error": e.to_string()}).to_string(),
            ),
        },
        "/v1/tasks" => match core.productivity.list_tasks() {
            Ok(data) => (
                "200 OK",
                serde_json::to_string(&data).unwrap_or_else(|_| "[]".to_owned()),
            ),
            Err(e) => (
                "500 Internal Server Error",
                serde_json::json!({"error": e.to_string()}).to_string(),
            ),
        },
        "/v1/audit/verify" => match core.audit.verify_chain() {
            Ok(data) => (
                "200 OK",
                serde_json::to_string(&data).unwrap_or_else(|_| "{}".to_owned()),
            ),
            Err(e) => (
                "500 Internal Server Error",
                serde_json::json!({"error": e.to_string()}).to_string(),
            ),
        },
        _ => (
            "404 Not Found",
            r#"{"error":"Unknown endpoint"}"#.to_owned(),
        ),
    }
}
