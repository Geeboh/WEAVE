use std::fmt;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::json;
use weave_store::{EffectiveConfig, Store, StoreError};

pub const DEFAULT_MAX_REQUEST_BYTES: usize = 8 * 1024;
const MAX_BODY_BYTES: usize = 256;
const MAX_PATH_BYTES: usize = 256;
const READ_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub enum ServiceError {
    Io(std::io::Error),
    Store(StoreError),
    InvalidRequest,
}

impl fmt::Display for ServiceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "I/O error: {error}"),
            Self::Store(error) => write!(formatter, "store error: {error}"),
            Self::InvalidRequest => formatter.write_str("invalid HTTP request"),
        }
    }
}

impl std::error::Error for ServiceError {}

impl From<std::io::Error> for ServiceError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<StoreError> for ServiceError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

pub struct Server {
    store: Store,
    listener: TcpListener,
    max_request_bytes: usize,
}

impl Server {
    pub fn bind(store: Store, config: EffectiveConfig) -> Result<Self, ServiceError> {
        let listener = TcpListener::bind((config.listen_host.as_str(), config.port))?;
        Ok(Self::with_listener(store, listener))
    }

    pub fn bind_default(store: Store) -> Result<Self, ServiceError> {
        let config = store.effective_config(None, None, None)?;
        Self::bind(store, config)
    }

    pub fn with_listener(store: Store, listener: TcpListener) -> Self {
        Self {
            store,
            listener,
            max_request_bytes: DEFAULT_MAX_REQUEST_BYTES,
        }
    }

    pub fn local_addr(&self) -> Result<std::net::SocketAddr, ServiceError> {
        Ok(self.listener.local_addr()?)
    }

    pub fn take_setup_code(&mut self) -> Option<String> {
        self.store.take_setup_code()
    }

    pub fn serve(&mut self) -> Result<(), ServiceError> {
        loop {
            self.serve_once()?;
        }
    }

    pub fn serve_once(&mut self) -> Result<(), ServiceError> {
        let (mut stream, _) = self.listener.accept()?;
        stream.set_read_timeout(Some(READ_TIMEOUT))?;
        let response = match read_request(&mut stream, self.max_request_bytes) {
            Ok(request) => self.handle_request(request),
            Err(ServiceError::InvalidRequest) => response(400, json!({"error": "bad request"})),
            Err(error) => return Err(error),
        };
        stream.write_all(&response)?;
        stream.flush()?;
        Ok(())
    }

    pub fn handle_bytes(&mut self, bytes: &[u8]) -> Vec<u8> {
        if bytes.len() > self.max_request_bytes {
            return response(413, json!({"error": "request too large"}));
        }
        match parse_request(bytes, self.max_request_bytes) {
            Ok(request) => self.handle_request(request),
            Err(_) => response(400, json!({"error": "bad request"})),
        }
    }

    fn handle_request(&mut self, request: Request) -> Vec<u8> {
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/health") => response(200, json!({"status": "ok"})),
            ("GET", "/setup") => match self.store.has_owner() {
                Ok(true) => response(200, json!({"setup": "complete"})),
                Ok(false) => response(200, json!({"setup": "required"})),
                Err(_) => response(500, json!({"error": "service unavailable"})),
            },
            ("POST", "/claim") => self.claim(request.body.as_slice()),
            ("GET", "/api/library") => self.library(request.authorization.as_deref()),
            ("GET", "/api/config") => self.config(request.authorization.as_deref()),
            (method, path) if path.starts_with("/api/") => {
                if self.authorize(request.authorization.as_deref()).is_err() {
                    return unauthorized();
                }
                if method == "GET" || method == "POST" {
                    response(200, json!({"status": "authenticated"}))
                } else {
                    response(405, json!({"error": "method not allowed"}))
                }
            }
            _ => response(404, json!({"error": "not found"})),
        }
    }

    fn claim(&mut self, body: &[u8]) -> Vec<u8> {
        let Some(code) = extract_code(body) else {
            return unauthorized();
        };
        let now = unix_timestamp();
        match self.store.claim_owner(&code, now) {
            Ok(credentials) => response(
                200,
                json!({
                    "token": credentials.token,
                    "expires_at": credentials.expires_at,
                }),
            ),
            Err(_) => unauthorized(),
        }
    }

    fn authorize(&self, authorization: Option<&str>) -> Result<(), StoreError> {
        let Some(authorization) = authorization else {
            return Err(StoreError::AuthRequired);
        };
        let Some(token) = authorization.strip_prefix("Bearer ") else {
            return Err(StoreError::InvalidSession);
        };
        self.store.authorize(token, unix_timestamp()).map(|_| ())
    }

    fn library(&self, authorization: Option<&str>) -> Vec<u8> {
        if self.authorize(authorization).is_err() {
            return unauthorized();
        }
        match (self.store.asset_count(), self.store.revision_count()) {
            (Ok(assets), Ok(revisions)) => response(
                200,
                json!({"status": "ready", "assets": assets, "revisions": revisions}),
            ),
            _ => response(500, json!({"error": "service unavailable"})),
        }
    }

    fn config(&self, authorization: Option<&str>) -> Vec<u8> {
        if self.authorize(authorization).is_err() {
            return unauthorized();
        }
        match self.store.effective_config(None, None, None) {
            Ok(config) => response(
                200,
                json!({
                    "listen_host": config.listen_host,
                    "port": config.port,
                    "advertised_host": config.advertised_host,
                    "setup_ttl_seconds": config.setup_ttl_seconds,
                    "session_ttl_seconds": config.session_ttl_seconds,
                }),
            ),
            Err(_) => response(500, json!({"error": "service unavailable"})),
        }
    }
}

struct Request {
    method: String,
    path: String,
    authorization: Option<String>,
    body: Vec<u8>,
}

fn read_request(stream: &mut TcpStream, max_bytes: usize) -> Result<Request, ServiceError> {
    let mut bytes = Vec::with_capacity(1024);
    let mut buffer = [0u8; 1024];
    let header_end = loop {
        let read = stream.read(&mut buffer)?;
        if read == 0 {
            return Err(ServiceError::InvalidRequest);
        }
        bytes.extend_from_slice(&buffer[..read]);
        if bytes.len() > max_bytes {
            return Err(ServiceError::InvalidRequest);
        }
        if let Some(end) = find_header_end(&bytes) {
            break end;
        }
    };
    let header_text =
        std::str::from_utf8(&bytes[..header_end]).map_err(|_| ServiceError::InvalidRequest)?;
    let content_length = parse_content_length(header_text)?;
    let body_start = header_end + 4;
    if content_length > MAX_BODY_BYTES || body_start + content_length > max_bytes {
        return Err(ServiceError::InvalidRequest);
    }
    while bytes.len() < body_start + content_length {
        let read = stream.read(&mut buffer)?;
        if read == 0 {
            return Err(ServiceError::InvalidRequest);
        }
        bytes.extend_from_slice(&buffer[..read]);
        if bytes.len() > max_bytes {
            return Err(ServiceError::InvalidRequest);
        }
    }
    parse_request(&bytes[..body_start + content_length], max_bytes)
        .map_err(|_| ServiceError::InvalidRequest)
}

fn parse_request(bytes: &[u8], max_bytes: usize) -> Result<Request, ServiceError> {
    if bytes.len() > max_bytes {
        return Err(ServiceError::InvalidRequest);
    }
    let header_end = find_header_end(bytes).ok_or(ServiceError::InvalidRequest)?;
    let header_text =
        std::str::from_utf8(&bytes[..header_end]).map_err(|_| ServiceError::InvalidRequest)?;
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next().ok_or(ServiceError::InvalidRequest)?;
    let mut parts = request_line.split_ascii_whitespace();
    let method = parts.next().ok_or(ServiceError::InvalidRequest)?;
    let path = parts.next().ok_or(ServiceError::InvalidRequest)?;
    let version = parts.next().ok_or(ServiceError::InvalidRequest)?;
    if parts.next().is_some()
        || !matches!(method, "GET" | "POST")
        || version != "HTTP/1.1"
        || path.len() > MAX_PATH_BYTES
        || path.contains('?')
    {
        return Err(ServiceError::InvalidRequest);
    }
    let mut authorization = None;
    let mut content_length = 0usize;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            return Err(ServiceError::InvalidRequest);
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("authorization") {
            if value.len() > 512 {
                return Err(ServiceError::InvalidRequest);
            }
            authorization = Some(value.to_owned());
        } else if name.eq_ignore_ascii_case("content-length") {
            content_length = value.parse().map_err(|_| ServiceError::InvalidRequest)?;
        }
    }
    let body_start = header_end + 4;
    if body_start + content_length != bytes.len() || content_length > MAX_BODY_BYTES {
        return Err(ServiceError::InvalidRequest);
    }
    if method == "POST" && content_length == 0 {
        return Err(ServiceError::InvalidRequest);
    }
    Ok(Request {
        method: method.to_owned(),
        path: path.to_owned(),
        authorization,
        body: bytes[body_start..].to_vec(),
    })
}

fn parse_content_length(headers: &str) -> Result<usize, ServiceError> {
    let mut content_length = 0usize;
    for line in headers.split("\r\n").skip(1) {
        let Some((name, value)) = line.split_once(':') else {
            return Err(ServiceError::InvalidRequest);
        };
        if name.eq_ignore_ascii_case("content-length") {
            content_length = value
                .trim()
                .parse()
                .map_err(|_| ServiceError::InvalidRequest)?;
        }
    }
    Ok(content_length)
}

fn extract_code(body: &[u8]) -> Option<String> {
    let body = std::str::from_utf8(body).ok()?.trim();
    let code = if let Some(value) = body.strip_prefix("code=") {
        value.to_owned()
    } else {
        serde_json::from_str::<serde_json::Value>(body)
            .ok()?
            .get("code")?
            .as_str()?
            .to_owned()
    };
    if code.is_empty() || code.len() > 128 || !code.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return None;
    }
    Some(code)
}

fn find_header_end(bytes: &[u8]) -> Option<usize> {
    bytes.windows(4).position(|window| window == b"\r\n\r\n")
}

fn unauthorized() -> Vec<u8> {
    response(401, json!({"error": "authentication required"}))
}

fn response(status: u16, body: serde_json::Value) -> Vec<u8> {
    let body = body.to_string();
    format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        reason(status),
        body.len()
    )
    .into_bytes()
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        _ => "Error",
    }
}

fn unix_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_secs()).ok())
        .unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(0);

    fn server() -> Server {
        let root = std::env::temp_dir().join(format!(
            "weave-service-{}-{}",
            std::process::id(),
            NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let store = Store::open(&root).expect("open store");
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind test listener");
        let server = Server::with_listener(store, listener);
        fs::remove_dir_all(root).ok();
        server
    }

    #[test]
    fn health_is_public_and_library_is_denied_before_claim() {
        let mut server = server();
        let health =
            String::from_utf8(server.handle_bytes(b"GET /health HTTP/1.1\r\nHost: test\r\n\r\n"))
                .unwrap();
        assert!(health.starts_with("HTTP/1.1 200"));
        let library = String::from_utf8(
            server.handle_bytes(b"GET /api/library HTTP/1.1\r\nHost: test\r\n\r\n"),
        )
        .unwrap();
        assert!(library.starts_with("HTTP/1.1 401"));
        assert!(!library.contains("setup"));
    }

    #[test]
    fn malformed_and_oversized_requests_are_bounded() {
        let mut server = server();
        let malformed = server.handle_bytes(b"GET /health\r\n\r\n");
        assert!(String::from_utf8(malformed)
            .unwrap()
            .starts_with("HTTP/1.1 400"));
        let oversized = server.handle_bytes(&vec![b'x'; DEFAULT_MAX_REQUEST_BYTES + 1]);
        assert!(String::from_utf8(oversized)
            .unwrap()
            .starts_with("HTTP/1.1 413"));
    }
}
