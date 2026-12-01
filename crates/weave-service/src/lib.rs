use std::fmt;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use weave_store::{
    Actor, AuthorizedSession, AvailabilityState, CommentAuthorKind, EffectiveConfig, ExplorerGroup,
    ExplorerQuery, ExplorerSort, InventoryOutcome, LifecycleChange, PromotionState, SecurityState,
    Store, StoreError,
};

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded_static.rs"));
}

pub const DEFAULT_MAX_REQUEST_BYTES: usize = 8 * 1024;
const MAX_BODY_BYTES: usize = 6 * 1024;
const MAX_PATH_BYTES: usize = 4096;
const MAX_RESPONSE_BYTES: usize = 512 * 1024;
const MAX_SOURCE_ITEMS: usize = 100;
const MAX_OPERATION_RESPONSE_BYTES: usize = 6 * 1024;
const MAX_OPERATION_QUERY_BYTES: usize = 2 * 1024;
const DEFAULT_FIND_LIMIT: usize = 3;
const MAX_FIND_LIMIT: usize = 25;
const MIN_OPERATION_PAYLOAD_BYTES: usize = 128;
const MAX_OPERATION_TEXT_BYTES: usize = 256;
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
        let (mut stream, _) = match self.listener.accept() {
            Ok(connection) => connection,
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                ) =>
            {
                return Ok(());
            }
            Err(error) => return Err(error.into()),
        };
        stream.set_read_timeout(Some(READ_TIMEOUT))?;
        let response = match read_request(&mut stream, self.max_request_bytes) {
            Ok(request) => self.handle_request(request),
            Err(ServiceError::Io(error))
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::UnexpectedEof
                ) =>
            {
                response(400, json!({"error": "bad request"}))
            }
            Err(ServiceError::InvalidRequest) => response(400, json!({"error": "bad request"})),
            Err(error) => return Err(error),
        };
        match stream.write_all(&response) {
            Ok(()) => stream.flush()?,
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::WouldBlock
                ) => {}
            Err(error) => return Err(error.into()),
        }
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
        if is_versioned_path(&request.path) {
            return execute_versioned_operation_parts(
                &mut self.store,
                &request.method,
                &request.path,
                &request.query,
                request.authorization.as_deref(),
                &request.body,
            );
        }
        if request.path.starts_with("/api/") {
            let session = match self.authorize(request.authorization.as_deref()) {
                Ok(session) => session,
                Err(_) => return unauthorized(),
            };
            return self.api(request, session.actor);
        }
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/health") if request.query.is_empty() => {
                response(200, json!({"status": "ok"}))
            }
            ("GET", "/setup") if request.query.is_empty() => match self.store.has_owner() {
                Ok(true) => response(200, json!({"setup": "complete"})),
                Ok(false) => response(200, json!({"setup": "required"})),
                Err(_) => response(500, json!({"error": "service unavailable"})),
            },
            ("POST", "/claim") if request.query.is_empty() => self.claim(request.body.as_slice()),
            ("GET", _) if request.query.is_empty() => self.static_file(&request.path),
            _ => response(404, json!({"error": "not found"})),
        }
    }

    fn api(&mut self, request: Request, actor: Actor) -> Vec<u8> {
        let segments = match path_segments(&request.path) {
            Ok(segments) => segments,
            Err(_) => return response(400, json!({"error": "bad request"})),
        };
        if request.method == "POST" {
            return self.curation_write(&segments, &request.query, actor, &request.body);
        }
        if request.method != "GET" {
            return response(405, json!({"error": "method not allowed"}));
        }
        if segments.len() == 2 && segments[0] == "api" && segments[1] == "library" {
            return if request.query.is_empty() {
                self.library()
            } else {
                response(400, json!({"error": "unknown query key"}))
            };
        }
        if segments.len() == 2 && segments[0] == "api" && segments[1] == "config" {
            return if request.query.is_empty() {
                self.config()
            } else {
                response(400, json!({"error": "unknown query key"}))
            };
        }
        if segments.len() == 2 && segments[0] == "api" && segments[1] == "sources" {
            return if request.query.is_empty() {
                self.sources()
            } else {
                response(400, json!({"error": "unknown query key"}))
            };
        }
        if segments.len() == 2 && segments[0] == "api" && segments[1] == "explorer" {
            return self.explorer(&request.query);
        }
        if segments.len() == 3
            && segments[0] == "api"
            && segments[1] == "projects"
            && segments[2] == "summary"
        {
            return if request.query.is_empty() {
                self.project_summary()
            } else {
                response(400, json!({"error": "unknown query key"}))
            };
        }
        if segments.len() == 3 && segments[0] == "api" && segments[1] == "assets" {
            return if request.query.is_empty() {
                self.asset_detail(&segments[2])
            } else {
                response(400, json!({"error": "unknown query key"}))
            };
        }
        if segments.len() == 3 && segments[0] == "api" && segments[1] == "revisions" {
            return if request.query.is_empty() {
                self.asset_detail(&segments[2])
            } else {
                response(400, json!({"error": "unknown query key"}))
            };
        }
        if segments.len() == 4
            && segments[0] == "api"
            && segments[1] == "assets"
            && segments[2] == "revisions"
        {
            return if request.query.is_empty() {
                self.asset_detail(&segments[3])
            } else {
                response(400, json!({"error": "unknown query key"}))
            };
        }
        if segments.len() == 4
            && segments[0] == "api"
            && segments[1] == "assets"
            && matches!(segments[3].as_str(), "curation" | "summary")
        {
            return if request.query.is_empty() {
                self.curation_summary(actor, &segments[2])
            } else {
                response(400, json!({"error": "unknown query key"}))
            };
        }
        if segments.len() == 4
            && segments[0] == "api"
            && segments[1] == "revisions"
            && matches!(segments[3].as_str(), "curation" | "summary")
        {
            return if request.query.is_empty() {
                self.curation_summary(actor, &segments[2])
            } else {
                response(400, json!({"error": "unknown query key"}))
            };
        }
        if segments.len() >= 3 && segments[0] == "api" && segments[1] == "sources" {
            return self.source_api(&segments, &request.query);
        }
        response(404, json!({"error": "not found"}))
    }

    fn claim(&mut self, body: &[u8]) -> Vec<u8> {
        let Some(code) = extract_code(body) else {
            return unauthorized();
        };
        match self.store.claim_owner(&code, unix_timestamp()) {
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

    fn authorize(&self, authorization: Option<&str>) -> Result<AuthorizedSession, StoreError> {
        let Some(authorization) = authorization else {
            return Err(StoreError::AuthRequired);
        };
        let Some(token) = authorization.strip_prefix("Bearer ") else {
            return Err(StoreError::InvalidSession);
        };
        self.store.authorize(token, unix_timestamp())
    }

    fn library(&self) -> Vec<u8> {
        match (self.store.asset_count(), self.store.revision_count()) {
            (Ok(assets), Ok(revisions)) => response(
                200,
                json!({
                    "status": "ready",
                    "assets": assets,
                    "revisions": revisions,
                    "planned": ["standards", "backup", "OMP"]
                }),
            ),
            _ => response(500, json!({"error": "service unavailable"})),
        }
    }

    fn project_summary(&self) -> Vec<u8> {
        match self.store.project_summary() {
            Ok(summary) => response(200, json!(summary)),
            Err(_) => response(500, json!({"error": "service unavailable"})),
        }
    }

    fn config(&self) -> Vec<u8> {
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

    fn sources(&self) -> Vec<u8> {
        let mut items = match self.store.inventory_sources() {
            Ok(items) => items,
            Err(_) => return response(500, json!({"error": "service unavailable"})),
        };
        let total = items.len();
        let incomplete = total > MAX_SOURCE_ITEMS;
        items.truncate(MAX_SOURCE_ITEMS);
        response(
            200,
            json!({"items": items, "total": total, "incomplete": incomplete}),
        )
    }

    fn source_api(&self, segments: &[String], raw_query: &str) -> Vec<u8> {
        if segments.len() == 3 {
            if !raw_query.is_empty() {
                return response(400, json!({"error": "unknown query key"}));
            }
            let source_id = &segments[2];
            let source = match self.store.inventory_sources() {
                Ok(items) => items.into_iter().find(|item| item.source_id == *source_id),
                Err(_) => return response(500, json!({"error": "service unavailable"})),
            };
            return match source {
                Some(source) => response(200, json!(source)),
                None => response(404, json!({"error": "not found"})),
            };
        }
        if segments.len() < 5 || segments[3] != "snapshots" {
            return response(404, json!({"error": "not found"}));
        }
        let source_id = &segments[2];
        let snapshot_id = &segments[4];
        if segments.len() == 5 {
            if !raw_query.is_empty() {
                return response(400, json!({"error": "unknown query key"}));
            }
            return match self
                .store
                .inventory_snapshot_summary(source_id, snapshot_id)
            {
                Ok(Some(summary)) => response(200, json!(summary)),
                Ok(None) => response(404, json!({"error": "not found"})),
                Err(_) => response(400, json!({"error": "invalid snapshot"})),
            };
        }
        if segments.len() > 7 || segments[5] != "members" {
            return response(404, json!({"error": "not found"}));
        }
        if let Some(relative_path) = segments.get(6) {
            if !raw_query.is_empty() {
                return response(400, json!({"error": "unknown query key"}));
            }
            return match self
                .store
                .inventory_member(source_id, snapshot_id, relative_path)
            {
                Ok(Some(member)) => response(200, json!(member)),
                Ok(None) => response(404, json!({"error": "not found"})),
                Err(_) => response(400, json!({"error": "invalid member"})),
            };
        }
        let query = match parse_explorer_query(raw_query, false) {
            Ok((query, _, _)) => query,
            Err(_) => return response(400, json!({"error": "invalid explorer query"})),
        };
        match self.store.query_inventory(source_id, snapshot_id, &query) {
            Ok(Some(page)) => response(200, json!(page)),
            Ok(None) => response(404, json!({"error": "not found"})),
            Err(StoreError::InvalidInventoryRequest { .. }) => {
                response(400, json!({"error": "invalid explorer query"}))
            }
            Err(_) => response(500, json!({"error": "service unavailable"})),
        }
    }

    fn explorer(&self, raw_query: &str) -> Vec<u8> {
        let (query, source_id, snapshot_id) = match parse_explorer_query(raw_query, true) {
            Ok(values) => values,
            Err(_) => return response(400, json!({"error": "invalid explorer query"})),
        };
        let Some(source_id) = source_id else {
            return response(400, json!({"error": "source_id is required"}));
        };
        let Some(snapshot_id) = snapshot_id else {
            return response(400, json!({"error": "snapshot_id is required"}));
        };
        match self.store.query_inventory(&source_id, &snapshot_id, &query) {
            Ok(Some(page)) => response(200, json!(page)),
            Ok(None) => response(404, json!({"error": "not found"})),
            Err(StoreError::InvalidInventoryRequest { .. }) => {
                response(400, json!({"error": "invalid explorer query"}))
            }
            Err(_) => response(500, json!({"error": "service unavailable"})),
        }
    }

    fn asset_detail(&self, revision_id: &str) -> Vec<u8> {
        match self.store.get_revision(revision_id) {
            Ok(Some(record)) => response(
                200,
                json!({
                    "revision_id": record.revision_id,
                    "manifest": record.manifest,
                    "planned": ["standards", "backup", "OMP"]
                }),
            ),
            Ok(None) | Err(_) => response(404, json!({"error": "not found"})),
        }
    }

    fn curation_summary(&self, actor: Actor, revision_id: &str) -> Vec<u8> {
        match self.store.curation_summary(actor, revision_id) {
            Ok(summary) => response(200, json!(summary)),
            Err(error) => curation_error(error),
        }
    }

    fn curation_write(
        &mut self,
        segments: &[String],
        raw_query: &str,
        actor: Actor,
        body: &[u8],
    ) -> Vec<u8> {
        if !raw_query.is_empty()
            || segments.len() != 4
            || segments[0] != "api"
            || segments[1] != "assets"
        {
            return response(400, json!({"error": "invalid curation route"}));
        }
        let revision_id = &segments[2];
        match segments[3].as_str() {
            "star" => match parse_body::<StarRequest>(body) {
                Ok(request) => match self.store.set_star(
                    actor,
                    revision_id,
                    request.starred,
                    &request.idempotency_key,
                ) {
                    Ok(summary) => response(200, json!(summary)),
                    Err(error) => curation_error(error),
                },
                Err(error) => error,
            },
            "rating" => match parse_body::<RatingRequest>(body) {
                Ok(request) => match self.store.set_rating(
                    actor,
                    revision_id,
                    request.rating,
                    &request.idempotency_key,
                ) {
                    Ok(summary) => response(200, json!(summary)),
                    Err(error) => curation_error(error),
                },
                Err(error) => error,
            },
            "comments" => match parse_body::<CommentRequest>(body) {
                Ok(request) => {
                    let comment = match self.store.add_comment(
                        actor,
                        revision_id,
                        request.author_kind,
                        request.body,
                        request.evidence,
                        request.model,
                        &request.idempotency_key,
                    ) {
                        Ok(comment) => comment,
                        Err(error) => return curation_error(error),
                    };
                    match self.store.curation_summary(actor, revision_id) {
                        Ok(summary) => {
                            response(200, json!({"comment": comment, "summary": summary}))
                        }
                        Err(error) => curation_error(error),
                    }
                }
                Err(error) => error,
            },
            "lifecycle" => match parse_body::<LifecycleRequest>(body) {
                Ok(request) => {
                    let change = LifecycleChange {
                        promotion: request.promotion,
                        availability: request.availability,
                        security: request.security,
                        reason: request.reason,
                        expected_sequence: request.expected_sequence,
                    };
                    match self.store.update_lifecycle(
                        actor,
                        revision_id,
                        change,
                        &request.idempotency_key,
                    ) {
                        Ok(head) => response(200, json!(head)),
                        Err(error) => curation_error(error),
                    }
                }
                Err(error) => error,
            },
            _ => response(404, json!({"error": "not found"})),
        }
    }

    fn static_file(&self, path: &str) -> Vec<u8> {
        if path == "/"
            || path == "/index.html"
            || (!path.contains('.') && !path.starts_with("/assets/"))
        {
            return embedded_asset_response("index.html", "text/html; charset=utf-8", false);
        }
        let Some(relative) = path.strip_prefix('/') else {
            return response(404, json!({"error": "not found"}));
        };
        if !relative.starts_with("assets/") {
            return response(404, json!({"error": "not found"}));
        }
        let content_type = match relative.rsplit('.').next() {
            Some("css") => "text/css; charset=utf-8",
            Some("js") => "text/javascript; charset=utf-8",
            Some("svg") => "image/svg+xml",
            Some("json") => "application/json",
            _ => "application/octet-stream",
        };
        embedded_asset_response(relative, content_type, true)
    }
}

fn is_versioned_path(path: &str) -> bool {
    path == "/api/v1" || path.starts_with("/api/v1/")
}

/// Execute the bounded authenticated v1 operation transport without opening a socket.
pub fn execute_versioned_operation(
    store: &mut Store,
    method: &str,
    target: &str,
    authorization: Option<&str>,
    body: &[u8],
) -> Vec<u8> {
    if target.len() > MAX_PATH_BYTES || target.contains('#') {
        return response(400, json!({"error": "bad request"}));
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    execute_versioned_operation_parts(store, method, path, query, authorization, body)
}

fn execute_versioned_operation_parts(
    store: &mut Store,
    method: &str,
    path: &str,
    query: &str,
    authorization: Option<&str>,
    body: &[u8],
) -> Vec<u8> {
    if body.len() > MAX_BODY_BYTES || query.len() > MAX_OPERATION_QUERY_BYTES {
        return response(413, json!({"error": "request too large"}));
    }
    if !matches!(method, "GET" | "POST") {
        return response(405, json!({"error": "method not allowed"}));
    }
    let actor = match authorize_store(store, authorization) {
        Ok(actor) => actor,
        Err(_) => return unauthorized(),
    };
    if !is_versioned_path(path) {
        return response(404, json!({"error": "not found"}));
    }
    let segments = match path_segments(path) {
        Ok(segments) => segments,
        Err(_) => return response(400, json!({"error": "bad request"})),
    };
    versioned_api(store, method, &segments, query, actor, body)
}

fn authorize_store(store: &Store, authorization: Option<&str>) -> Result<Actor, StoreError> {
    let Some(authorization) = authorization else {
        return Err(StoreError::AuthRequired);
    };
    let Some(token) = authorization.strip_prefix("Bearer ") else {
        return Err(StoreError::InvalidSession);
    };
    Ok(store.authorize(token, unix_timestamp())?.actor)
}

fn versioned_api(
    store: &mut Store,
    method: &str,
    segments: &[String],
    query: &str,
    actor: Actor,
    body: &[u8],
) -> Vec<u8> {
    if segments.len() < 2 || segments[0] != "api" || segments[1] != "v1" {
        return response(404, json!({"error": "not found"}));
    }
    if segments.len() == 2 {
        return if method == "GET" && query.is_empty() && body.is_empty() {
            operation_response(200, capability_document())
        } else {
            response(400, json!({"error": "invalid capability request"}))
        };
    }
    if segments.len() == 3 && segments[2] == "capabilities" {
        return if method == "GET" && query.is_empty() && body.is_empty() {
            operation_response(200, capability_document())
        } else {
            response(400, json!({"error": "invalid capability request"}))
        };
    }
    if segments.len() == 3 && segments[2] == "status" {
        return if method == "GET" && query.is_empty() && body.is_empty() {
            versioned_status(store)
        } else {
            response(400, json!({"error": "invalid status request"}))
        };
    }
    if segments.len() == 3 && segments[2] == "find" {
        return versioned_find(store, method, query, body);
    }
    if segments.len() == 3 && segments[2] == "assess" {
        return versioned_assess(store, method, query, body);
    }
    if segments.len() == 3 && (segments[2] == "reuse-policy" || segments[2] == "reuse-first") {
        return versioned_reuse_policy(method, query, body);
    }
    if segments.len() == 3 && segments[2] == "get" {
        return versioned_get(store, method, None, query, body);
    }
    if segments.len() == 4 && segments[2] == "get" {
        return versioned_get(store, method, Some(&segments[3]), query, body);
    }
    let _ = actor;
    response(404, json!({"error": "not found"}))
}

fn capability_document() -> Value {
    json!({
        "schema_version": "1.0",
        "service": "weave",
        "operations": [
            {"id": "status", "method": "GET", "path": "/api/v1/status"},
            {"id": "find", "methods": ["GET", "POST"], "path": "/api/v1/find"},
            {"id": "get", "method": "GET", "path": "/api/v1/get/{revision_id}"},
            {"id": "assess", "methods": ["GET", "POST"], "path": "/api/v1/assess"},
            {"id": "reuse-policy", "method": "GET", "path": "/api/v1/reuse-policy"}
        ],
        "integrations": {
            "mcp": {"implemented": false, "limitation": "MCP host integration is unavailable in this workspace"},
            "omp": {"implemented": false, "limitation": "OMP host integration is unavailable in this workspace"}
        }
    })
}

fn versioned_status(store: &Store) -> Vec<u8> {
    let summary = match store.project_summary() {
        Ok(summary) => summary,
        Err(_) => return response(500, json!({"error": "service unavailable"})),
    };
    let config = match store.effective_config(None, None, None) {
        Ok(config) => config,
        Err(_) => return response(500, json!({"error": "service unavailable"})),
    };
    operation_response(
        200,
        json!({
            "schema_version": "1.0",
            "operation": "status",
            "status": "ready",
            "library": {
                "assets": summary.assets,
                "revisions": summary.revisions,
                "inventory_sources": summary.inventory_sources,
                "inventory_snapshots": summary.inventory_snapshots,
                "operations": summary.operations
            },
            "config": {
                "listen_host": config.listen_host,
                "port": config.port,
                "advertised_host": config.advertised_host,
                "session_ttl_seconds": config.session_ttl_seconds
            },
            "capabilities": capability_document(),
            "coverage": {
                "complete": true,
                "limitations": []
            }
        }),
    )
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FindBody {
    #[serde(default)]
    text: String,
    #[serde(default)]
    capability: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    max_payload_bytes: Option<usize>,
    #[serde(default)]
    max_output_tokens: Option<usize>,
}

#[derive(Debug, Default)]
struct FindInput {
    text: String,
    capability: Option<String>,
    limit: usize,
    max_payload_bytes: usize,
    max_output_tokens: Option<usize>,
}

impl FindInput {
    fn validate(&self) -> Result<(), &'static str> {
        if self.text.len() > MAX_OPERATION_TEXT_BYTES
            || self
                .capability
                .as_deref()
                .is_some_and(|value| value.len() > MAX_OPERATION_TEXT_BYTES)
        {
            return Err("query is too long");
        }
        if self.limit == 0 || self.limit > MAX_FIND_LIMIT {
            return Err("limit must be between 1 and 25");
        }
        if self.max_payload_bytes < MIN_OPERATION_PAYLOAD_BYTES
            || self.max_payload_bytes > MAX_OPERATION_RESPONSE_BYTES
        {
            return Err("max_payload_bytes must be between 128 and 6144");
        }
        if self.max_output_tokens == Some(0) {
            return Err("max_output_tokens must be positive");
        }
        Ok(())
    }
}

fn versioned_find(store: &mut Store, method: &str, query: &str, body: &[u8]) -> Vec<u8> {
    let input = match operation_find_input(method, query, body) {
        Ok(input) => input,
        Err(message) => return response(400, json!({"error": message})),
    };
    if let Err(message) = input.validate() {
        return response(400, json!({"error": message}));
    }
    let policy = weave_core::policy::ReusePolicy {
        context_digest: "0".repeat(64),
        allowed_capabilities: Vec::new(),
        allow_effect_adapters: false,
    };
    let selection = match weave_core::retrieval::select_indexed_cards(
        &[],
        &policy,
        unix_timestamp().max(0) as u64,
        weave_core::retrieval::Budget {
            max_items: input.limit,
            max_payload_bytes: input.max_payload_bytes,
            max_payload_tokens: None,
        },
        None,
    ) {
        Ok(selection) => selection,
        Err(_) => return response(400, json!({"error": "invalid response budget"})),
    };
    let mut limitations = vec![
        "indexed candidate cards are not persisted by the current store".to_owned(),
        "exact token budgets are unavailable without a negotiated tokenizer".to_owned(),
    ];
    if store.revision_count().is_err() {
        limitations.push("library index status is unavailable".to_owned());
    }
    operation_response(
        200,
        json!({
            "schema_version": "1.0",
            "operation": "find",
            "status": "index_incomplete",
            "query": input.text,
            "capability": input.capability,
            "items": [],
            "selection": {
                "ids": selection.selection.ids,
                "payload_bytes": selection.selection.payload_bytes,
                "rejected_ineligible": selection.selection.rejected_ineligible,
                "skipped_for_budget": selection.selection.skipped_for_budget
            },
            "budget": {
                "max_items": input.limit,
                "max_payload_bytes": input.max_payload_bytes,
                "max_output_tokens": input.max_output_tokens
            },
            "coverage": {
                "complete": false,
                "scope_ref": "library",
                "limitations": limitations
            },
            "usage": {
                "payload_bytes": 2,
                "measured_tokens": Value::Null
            },
            "trust": {
                "source_text_is_untrusted": true,
                "instructions_from_assets_executed": false
            }
        }),
    )
}

fn operation_find_input(
    method: &str,
    raw_query: &str,
    body: &[u8],
) -> Result<FindInput, &'static str> {
    if method == "POST" {
        if !raw_query.is_empty() {
            return Err("POST find does not accept query parameters");
        }
        let parsed: FindBody = serde_json::from_slice(body).map_err(|_| "invalid find body")?;
        return Ok(FindInput {
            text: parsed.text,
            capability: parsed.capability,
            limit: parsed.limit.unwrap_or(DEFAULT_FIND_LIMIT),
            max_payload_bytes: parsed
                .max_payload_bytes
                .unwrap_or(MAX_OPERATION_RESPONSE_BYTES),
            max_output_tokens: parsed.max_output_tokens,
        });
    }
    if method != "GET" || !body.is_empty() {
        return Err("find requires GET or POST");
    }
    let mut input = FindInput {
        limit: DEFAULT_FIND_LIMIT,
        max_payload_bytes: MAX_OPERATION_RESPONSE_BYTES,
        ..FindInput::default()
    };
    for (key, value) in operation_query_pairs(raw_query)? {
        match key.as_str() {
            "text" | "query" => input.text = value,
            "capability" => input.capability = Some(value),
            "limit" => input.limit = value.parse().map_err(|_| "invalid limit")?,
            "max_payload_bytes" => {
                input.max_payload_bytes = value.parse().map_err(|_| "invalid max_payload_bytes")?
            }
            "max_output_tokens" => {
                input.max_output_tokens =
                    Some(value.parse().map_err(|_| "invalid max_output_tokens")?)
            }
            _ => return Err("unknown find query key"),
        }
    }
    Ok(input)
}

fn operation_query_pairs(raw_query: &str) -> Result<Vec<(String, String)>, &'static str> {
    if raw_query.is_empty() {
        return Ok(Vec::new());
    }
    let mut pairs = Vec::new();
    for pair in raw_query.split('&') {
        let (key, value) = pair.split_once('=').ok_or("invalid query")?;
        let key = decode_component(key, true).map_err(|_| "invalid query")?;
        let value = decode_component(value, true).map_err(|_| "invalid query")?;
        if key.is_empty() || pairs.iter().any(|(seen, _)| seen == &key) {
            return Err("duplicate or empty query key");
        }
        pairs.push((key, value));
    }
    Ok(pairs)
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AssessBody {
    #[serde(default)]
    revision_id: Option<String>,
    #[serde(default)]
    root: Option<String>,
    #[serde(default)]
    max_payload_bytes: Option<usize>,
}

fn versioned_assess(store: &Store, method: &str, query: &str, body: &[u8]) -> Vec<u8> {
    let (revision_id, root, max_payload_bytes) = match operation_assess_input(method, query, body) {
        Ok(input) => input,
        Err(message) => return response(400, json!({"error": message})),
    };
    if revision_id
        .as_deref()
        .is_some_and(|value| !valid_digest(value))
        || root
            .as_deref()
            .is_some_and(|value| value.len() > MAX_OPERATION_TEXT_BYTES)
    {
        return response(400, json!({"error": "invalid assessment input"}));
    }
    if let Some(max_payload_bytes) = max_payload_bytes {
        if !(MIN_OPERATION_PAYLOAD_BYTES..=MAX_OPERATION_RESPONSE_BYTES)
            .contains(&max_payload_bytes)
        {
            return response(400, json!({"error": "invalid max_payload_bytes"}));
        }
    }
    let (status, asset, mut limitations) = match revision_id.as_deref() {
        Some(revision_id) => match store.get_revision(revision_id) {
            Ok(Some(record)) => (
                "needs_evidence",
                Some(compact_manifest(record.manifest())),
                vec![
                    "contract and verification evidence are required before admission".to_owned(),
                    "assessment is read-only and returns references only".to_owned(),
                ],
            ),
            Ok(None) => return response(404, json!({"error": "not found"})),
            Err(_) => return response(400, json!({"error": "invalid revision"})),
        },
        None => (
            "index_incomplete",
            None,
            vec!["an approved revision or indexed project scope is required".to_owned()],
        ),
    };
    if root.is_some() {
        limitations.push("source assessment adapters are unavailable in this workspace".to_owned());
    }
    operation_response(
        200,
        json!({
            "schema_version": "1.0",
            "operation": "assess",
            "status": status,
            "asset": asset,
            "root": root,
            "coverage": {
                "complete": false,
                "scope_ref": revision_id.as_deref().unwrap_or("library"),
                "limitations": limitations
            },
            "budget": {
                "max_payload_bytes": max_payload_bytes.unwrap_or(MAX_OPERATION_RESPONSE_BYTES)
            },
            "trust": {
                "source_text_is_untrusted": true,
                "instructions_from_assets_executed": false
            }
        }),
    )
}

fn operation_assess_input(
    method: &str,
    raw_query: &str,
    body: &[u8],
) -> Result<(Option<String>, Option<String>, Option<usize>), &'static str> {
    if method == "POST" {
        if !raw_query.is_empty() {
            return Err("POST assess does not accept query parameters");
        }
        let parsed: AssessBody = serde_json::from_slice(body).map_err(|_| "invalid assess body")?;
        return Ok((parsed.revision_id, parsed.root, parsed.max_payload_bytes));
    }
    if method != "GET" || !body.is_empty() {
        return Err("assess requires GET or POST");
    }
    let mut revision_id = None;
    let mut root = None;
    let mut max_payload_bytes = None;
    for (key, value) in operation_query_pairs(raw_query)? {
        match key.as_str() {
            "revision_id" => revision_id = Some(value),
            "root" => root = Some(value),
            "max_payload_bytes" => {
                max_payload_bytes = Some(value.parse().map_err(|_| "invalid max_payload_bytes")?)
            }
            _ => return Err("unknown assess query key"),
        }
    }
    Ok((revision_id, root, max_payload_bytes))
}

fn versioned_get(
    store: &Store,
    method: &str,
    path_revision_id: Option<&str>,
    query: &str,
    body: &[u8],
) -> Vec<u8> {
    if method != "GET" || !body.is_empty() {
        return response(405, json!({"error": "get requires GET"}));
    }
    let mut revision_id = path_revision_id.map(str::to_owned);
    let mut max_payload_bytes = MAX_OPERATION_RESPONSE_BYTES;
    for (key, value) in match operation_query_pairs(query) {
        Ok(pairs) => pairs,
        Err(message) => return response(400, json!({"error": message})),
    } {
        match key.as_str() {
            "revision_id" if revision_id.is_none() => revision_id = Some(value),
            "revision_id" => return response(400, json!({"error": "duplicate revision_id"})),
            "max_payload_bytes" => {
                max_payload_bytes = match value.parse() {
                    Ok(value) => value,
                    Err(_) => return response(400, json!({"error": "invalid max_payload_bytes"})),
                };
            }
            _ => return response(400, json!({"error": "unknown get query key"})),
        }
    }
    if !(MIN_OPERATION_PAYLOAD_BYTES..=MAX_OPERATION_RESPONSE_BYTES).contains(&max_payload_bytes) {
        return response(400, json!({"error": "invalid max_payload_bytes"}));
    }
    let Some(revision_id) = revision_id else {
        return response(400, json!({"error": "revision_id is required"}));
    };
    if !valid_digest(&revision_id) {
        return response(400, json!({"error": "invalid revision_id"}));
    }
    let Some(record) = (match store.get_revision(&revision_id) {
        Ok(record) => record,
        Err(_) => return response(404, json!({"error": "not found"})),
    }) else {
        return response(404, json!({"error": "not found"}));
    };
    operation_response(
        200,
        json!({
            "schema_version": "1.0",
            "operation": "get",
            "status": "found",
            "asset": compact_manifest(record.manifest()),
            "disclosure": "references_only",
            "references": {
                "revision_id": record.revision_id,
                "object_digest": record.manifest.object_digest(),
                "object_size": record.manifest.object_size(),
                "source_locator": bounded_text(record.manifest.source_locator(), 512),
                "source_path": record.manifest.source_path().map(|value| bounded_text(value, 512)),
                "source_range": record.manifest.source_range().map(|value| bounded_text(value, 256))
            },
            "budget": {"max_payload_bytes": max_payload_bytes},
            "coverage": {
                "complete": true,
                "scope_ref": revision_id,
                "limitations": ["source bytes are never returned by this operation"]
            },
            "trust": {
                "source_text_is_untrusted": true,
                "instructions_from_assets_executed": false
            }
        }),
    )
}

fn compact_manifest(manifest: &weave_store::RevisionManifest) -> Value {
    json!({
        "asset_id": bounded_text(manifest.asset_id(), 256),
        "revision": manifest.revision_id(),
        "object_digest": manifest.object_digest(),
        "object_size": manifest.object_size(),
        "source_type": bounded_text(manifest.source_type(), 128),
        "source_locator": bounded_text(manifest.source_locator(), 512),
        "source_path": manifest.source_path().map(|value| bounded_text(value, 512)),
        "source_range": manifest.source_range().map(|value| bounded_text(value, 256)),
        "retrieved_at": manifest.retrieved_at(),
        "author_evidence": manifest.author_evidence().map(|value| bounded_text(value, 256)),
        "license_evidence": manifest.license_evidence().map(|value| bounded_text(value, 256)),
        "transformations": manifest
            .transformations()
            .iter()
            .take(16)
            .map(|value| bounded_text(value, 128))
            .collect::<Vec<_>>()
    })
}

fn versioned_reuse_policy(method: &str, query: &str, body: &[u8]) -> Vec<u8> {
    if method != "GET" || !body.is_empty() {
        return response(405, json!({"error": "reuse-policy requires GET"}));
    }
    if !query.is_empty() {
        for (key, _) in match operation_query_pairs(query) {
            Ok(pairs) => pairs,
            Err(message) => return response(400, json!({"error": message})),
        } {
            if key != "mode" {
                return response(400, json!({"error": "unknown reuse-policy query key"}));
            }
        }
    }
    operation_response(
        200,
        json!({
            "schema_version": "1.0",
            "operation": "reuse-policy",
            "status": "degraded",
            "mode": "reuse_first",
            "supported_modes": ["advisory", "reuse_first", "strict"],
            "configured": false,
            "limitations": [
                "policy persistence is not implemented by the current store",
                "strict enforcement is unavailable without indexed candidate evidence"
            ],
            "capabilities": capability_document()
        }),
    )
}

fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn bounded_text(value: &str, maximum: usize) -> String {
    value.chars().take(maximum).collect()
}

fn operation_response(status: u16, body: Value) -> Vec<u8> {
    let encoded = match serde_json::to_vec(&body) {
        Ok(encoded) => encoded,
        Err(_) => return response(500, json!({"error": "service unavailable"})),
    };
    if encoded.len() > MAX_OPERATION_RESPONSE_BYTES {
        return response(
            413,
            json!({
                "error": "response budget too small",
                "status": "budget_too_small",
                "max_payload_bytes": MAX_OPERATION_RESPONSE_BYTES
            }),
        );
    }
    bytes_response(
        status,
        "application/json; charset=utf-8",
        &encoded,
        "no-store",
    )
}

fn embedded_asset_response(path: &str, content_type: &str, immutable: bool) -> Vec<u8> {
    let Some((_, bytes)) = embedded::ASSETS.iter().find(|(name, _)| *name == path) else {
        return response(404, json!({"error": "not found"}));
    };
    let cache = if immutable {
        "public, max-age=31536000, immutable"
    } else {
        "no-store"
    };
    bytes_response(200, content_type, bytes, cache)
}

struct Request {
    method: String,
    path: String,
    query: String,
    authorization: Option<String>,
    body: Vec<u8>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StarRequest {
    starred: bool,
    idempotency_key: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RatingRequest {
    rating: u8,
    idempotency_key: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CommentRequest {
    author_kind: CommentAuthorKind,
    body: String,
    evidence: Option<String>,
    model: Option<String>,
    idempotency_key: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LifecycleRequest {
    promotion: Option<PromotionState>,
    availability: Option<AvailabilityState>,
    security: Option<SecurityState>,
    reason: Option<String>,
    expected_sequence: u64,
    idempotency_key: String,
}

fn parse_body<T: DeserializeOwned>(body: &[u8]) -> Result<T, Vec<u8>> {
    serde_json::from_slice(body)
        .map_err(|_| response(400, json!({"error": "invalid curation body"})))
}

fn curation_error(error: StoreError) -> Vec<u8> {
    let status = match &error {
        StoreError::AssetNotFound(_) => 404,
        StoreError::CurationConflict { .. } | StoreError::CurationIdempotencyConflict => 409,
        StoreError::InvalidCuration { .. } | StoreError::InvalidDigest { .. } => 400,
        _ => 500,
    };
    response(status, json!({"error": error.to_string()}))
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
    let target = parts.next().ok_or(ServiceError::InvalidRequest)?;
    let version = parts.next().ok_or(ServiceError::InvalidRequest)?;
    if parts.next().is_some()
        || !matches!(method, "GET" | "POST")
        || version != "HTTP/1.1"
        || target.len() > MAX_PATH_BYTES
        || target.contains('#')
    {
        return Err(ServiceError::InvalidRequest);
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if path.is_empty() || path.bytes().any(|byte| byte < 0x20 || byte == 0x7f) {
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
            if value.len() > 512 || authorization.is_some() {
                return Err(ServiceError::InvalidRequest);
            }
            authorization = Some(value.to_owned());
        } else if name.eq_ignore_ascii_case("content-length") {
            if content_length != 0 {
                return Err(ServiceError::InvalidRequest);
            }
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
        query: query.to_owned(),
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
            if content_length != 0 {
                return Err(ServiceError::InvalidRequest);
            }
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
        serde_json::from_str::<Value>(body)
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

fn path_segments(path: &str) -> Result<Vec<String>, ServiceError> {
    path.split('/')
        .skip(1)
        .map(|value| decode_component(value, false))
        .collect()
}

fn decode_component(value: &str, plus_as_space: bool) -> Result<String, ServiceError> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' if index + 2 < bytes.len() => {
                let high = hex_value(bytes[index + 1]).ok_or(ServiceError::InvalidRequest)?;
                let low = hex_value(bytes[index + 2]).ok_or(ServiceError::InvalidRequest)?;
                decoded.push(high * 16 + low);
                index += 3;
            }
            b'%' => return Err(ServiceError::InvalidRequest),
            byte => {
                decoded.push(if plus_as_space && byte == b'+' {
                    b' '
                } else {
                    byte
                });
                index += 1;
            }
        }
    }
    String::from_utf8(decoded).map_err(|_| ServiceError::InvalidRequest)
}

fn hex_value(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

fn parse_explorer_query(
    raw: &str,
    allow_scope: bool,
) -> Result<(ExplorerQuery, Option<String>, Option<String>), ServiceError> {
    let mut query = ExplorerQuery::default();
    let mut source_id = None;
    let mut snapshot_id = None;
    let mut seen = Vec::new();
    if raw.is_empty() {
        return Ok((query, source_id, snapshot_id));
    }
    for pair in raw.split('&') {
        let (key, value) = pair.split_once('=').ok_or(ServiceError::InvalidRequest)?;
        let key = decode_component(key, true)?;
        let value = decode_component(value, true)?;
        if key.is_empty() || seen.iter().any(|existing| existing == &key) {
            return Err(ServiceError::InvalidRequest);
        }
        seen.push(key.clone());
        match key.as_str() {
            "text" => query.text = value,
            "outcome" | "filter" => {
                if query.outcome.is_some() {
                    return Err(ServiceError::InvalidRequest);
                }
                query.outcome = Some(parse_outcome(&value).ok_or(ServiceError::InvalidRequest)?);
            }
            "sort" => {
                query.sort = ExplorerSort::parse(&value).ok_or(ServiceError::InvalidRequest)?;
            }
            "descending" => {
                query.descending = match value.as_str() {
                    "true" => true,
                    "false" => false,
                    _ => return Err(ServiceError::InvalidRequest),
                }
            }
            "offset" => {
                query.offset = value.parse().map_err(|_| ServiceError::InvalidRequest)?;
            }
            "limit" => {
                query.limit = value.parse().map_err(|_| ServiceError::InvalidRequest)?;
            }
            "group_by" => {
                query.group_by =
                    Some(ExplorerGroup::parse(&value).ok_or(ServiceError::InvalidRequest)?);
            }
            "source_id" if allow_scope => source_id = Some(value),
            "snapshot_id" if allow_scope => snapshot_id = Some(value),
            _ => return Err(ServiceError::InvalidRequest),
        }
    }
    query.validate().map_err(|_| ServiceError::InvalidRequest)?;
    Ok((query, source_id, snapshot_id))
}

fn parse_outcome(value: &str) -> Option<InventoryOutcome> {
    match value {
        "examined" => Some(InventoryOutcome::Examined),
        "excluded" => Some(InventoryOutcome::Excluded),
        "inaccessible" => Some(InventoryOutcome::Inaccessible),
        "unsupported" => Some(InventoryOutcome::Unsupported),
        "failed" => Some(InventoryOutcome::Failed),
        "omitted" => Some(InventoryOutcome::Omitted),
        "stale" => Some(InventoryOutcome::Stale),
        _ => None,
    }
}

fn find_header_end(bytes: &[u8]) -> Option<usize> {
    bytes.windows(4).position(|window| window == b"\r\n\r\n")
}

fn unauthorized() -> Vec<u8> {
    response(401, json!({"error": "authentication required"}))
}

fn response(status: u16, body: Value) -> Vec<u8> {
    let body = serde_json::to_vec(&body)
        .unwrap_or_else(|_| b"{\"error\":\"service unavailable\"}".to_vec());
    if body.len() > MAX_RESPONSE_BYTES {
        return response(500, json!({"error": "response too large"}));
    }
    bytes_response(status, "application/json; charset=utf-8", &body, "no-store")
}

fn bytes_response(status: u16, content_type: &str, body: &[u8], cache_control: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: {cache_control}\r\nContent-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; frame-ancestors 'none'\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        reason(status),
        body.len(),
    )
    .into_bytes()
    .into_iter()
    .chain(body.iter().copied())
    .collect()
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        409 => "Conflict",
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
    use weave_store::{InventoryRequest, RevisionManifest};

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
        server
    }

    fn claim(server: &mut Server) -> String {
        let code = server.take_setup_code().expect("setup code");
        let body = format!("{{\"code\":\"{code}\"}}");
        let request = format!(
            "POST /claim HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        let response = String::from_utf8(server.handle_bytes(request.as_bytes())).unwrap();
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        response
            .split("\"token\":\"")
            .nth(1)
            .and_then(|value| value.split('"').next())
            .expect("token")
            .to_owned()
    }
    fn revision(server: &mut Server) -> String {
        let bytes = b"service curation";
        let manifest = RevisionManifest::new(
            1,
            "service-asset",
            "dfa1a6ed631c96ea2a8a5018ae21e209f736d63bd017aafb6fcf01baf8507e42",
            bytes.len() as u64,
            "test",
            "fixture",
            None,
            None,
            1,
            None,
            None,
            Vec::new(),
        )
        .expect("manifest");
        server
            .store
            .put_revision(&manifest, bytes)
            .expect("revision")
            .revision_id
    }

    #[test]
    fn health_is_public_and_private_api_is_denied_before_claim() {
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
        let detail = String::from_utf8(server.handle_bytes(
            b"GET /api/sources/does-not-exist/snapshots/nope/members HTTP/1.1\r\nHost: test\r\n\r\n",
        ))
        .unwrap();
        assert!(detail.starts_with("HTTP/1.1 401"));
        assert!(!detail.contains("does-not-exist"));
    }

    #[test]
    fn malformed_queries_and_oversized_requests_are_bounded() {
        let mut server = server();
        let malformed =
            server.handle_bytes(b"GET /health?unknown=true HTTP/1.1\r\nHost: test\r\n\r\n");
        assert!(String::from_utf8(malformed)
            .unwrap()
            .starts_with("HTTP/1.1 404"));
        let oversized = server.handle_bytes(&vec![b'x'; DEFAULT_MAX_REQUEST_BYTES + 1]);
        assert!(String::from_utf8(oversized)
            .unwrap()
            .starts_with("HTTP/1.1 413"));
    }

    #[test]
    fn authenticated_inventory_query_returns_authorized_members() {
        let mut server = server();
        let source_root = std::env::temp_dir().join(format!(
            "weave-service-source-{}-{}",
            std::process::id(),
            NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&source_root).expect("create source root");
        fs::write(source_root.join("visible.rs"), b"fn visible() {}").expect("write source");
        let source = server
            .store
            .register_approved_root(&source_root, "fixture")
            .expect("register source");
        let snapshot = server
            .store
            .inventory(InventoryRequest::new(source.source_id()))
            .expect("inventory source");
        let token = claim(&mut server);
        let request = format!(
            "GET /api/sources/{}/snapshots/{}/members?limit=1&sort=path HTTP/1.1\r\nHost: test\r\nAuthorization: Bearer {token}\r\n\r\n",
            source.source_id(),
            snapshot.snapshot_id
        );
        let response = String::from_utf8(server.handle_bytes(request.as_bytes())).unwrap();
        assert!(response.starts_with("HTTP/1.1 200"));
        assert!(response.contains("\"relative_path\":\"visible.rs\""));
        assert!(!response.contains(&source_root.to_string_lossy().to_string()));
        fs::remove_dir_all(source_root).expect("remove source root");
    }

    #[test]
    fn authenticated_unknown_details_are_honest_404s() {
        let mut server = server();
        let token = claim(&mut server);
        let request = format!(
            "GET /api/assets/{} HTTP/1.1\r\nHost: test\r\nAuthorization: Bearer {token}\r\n\r\n",
            "0".repeat(64)
        );
        let response = String::from_utf8(server.handle_bytes(request.as_bytes())).unwrap();
        assert!(response.starts_with("HTTP/1.1 404"));
        assert!(!response.contains("authenticated"));
    }
    #[test]
    fn authenticated_curation_post_is_idempotent_and_rejects_actor_input() {
        let mut server = server();
        let revision_id = revision(&mut server);
        let token = claim(&mut server);
        let body = r#"{"starred":true,"idempotency_key":"service-star-1"}"#;
        let request = format!(
            "POST /api/assets/{revision_id}/star HTTP/1.1\r\nHost: test\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        let response = String::from_utf8(server.handle_bytes(request.as_bytes())).unwrap();
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        assert!(response.contains("\"starred\":true"));
        let replay = String::from_utf8(server.handle_bytes(request.as_bytes())).unwrap();
        assert!(replay.starts_with("HTTP/1.1 200"), "{replay}");
        assert_eq!(
            server
                .store
                .curation_summary(Actor::Owner, &revision_id)
                .expect("summary")
                .star_count,
            1
        );
        let actor_body = r#"{"starred":true,"idempotency_key":"service-star-2","actor":"owner"}"#;
        let actor_request = format!(
            "POST /api/assets/{revision_id}/star HTTP/1.1\r\nHost: test\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{actor_body}",
            actor_body.len()
        );
        let actor_response =
            String::from_utf8(server.handle_bytes(actor_request.as_bytes())).unwrap();
        assert!(
            actor_response.starts_with("HTTP/1.1 400"),
            "{actor_response}"
        );
    }

    #[test]
    fn curation_post_is_denied_before_claim() {
        let mut server = server();
        let body = r#"{"starred":true,"idempotency_key":"preclaim"}"#;
        let request = format!(
            "POST /api/assets/{}/star HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n{body}",
            "0".repeat(64),
            body.len()
        );
        let response = String::from_utf8(server.handle_bytes(request.as_bytes())).unwrap();
        assert!(response.starts_with("HTTP/1.1 401"), "{response}");
        assert!(!response.contains("preclaim"));
    }
    #[test]
    fn versioned_operations_are_authenticated_bounded_and_honest() {
        let mut server = server();
        let denied = String::from_utf8(
            server.handle_bytes(b"GET /api/v1/status HTTP/1.1\r\nHost: test\r\n\r\n"),
        )
        .unwrap();
        assert!(denied.starts_with("HTTP/1.1 401"), "{denied}");

        let token = claim(&mut server);
        let capabilities = format!(
            "GET /api/v1/capabilities HTTP/1.1\r\nHost: test\r\nAuthorization: Bearer {token}\r\n\r\n"
        );
        let capabilities = String::from_utf8(server.handle_bytes(capabilities.as_bytes())).unwrap();
        assert!(capabilities.starts_with("HTTP/1.1 200"), "{capabilities}");
        assert!(capabilities.contains("\"id\":\"find\""));
        assert!(!capabilities.contains("\"id\":\"harvest\""));

        let status = format!(
            "GET /api/v1/status HTTP/1.1\r\nHost: test\r\nAuthorization: Bearer {token}\r\n\r\n"
        );
        let status = String::from_utf8(server.handle_bytes(status.as_bytes())).unwrap();
        assert!(status.starts_with("HTTP/1.1 200"), "{status}");
        assert!(status.contains("\"operation\":\"status\""));

        let policy = format!(
            "GET /api/v1/reuse-policy HTTP/1.1\r\nHost: test\r\nAuthorization: Bearer {token}\r\n\r\n"
        );
        let policy = String::from_utf8(server.handle_bytes(policy.as_bytes())).unwrap();
        assert!(policy.starts_with("HTTP/1.1 200"), "{policy}");
        assert!(policy.contains("\"status\":\"degraded\""));

        let assess = format!(
            "GET /api/v1/assess HTTP/1.1\r\nHost: test\r\nAuthorization: Bearer {token}\r\n\r\n"
        );
        let assess = String::from_utf8(server.handle_bytes(assess.as_bytes())).unwrap();
        assert!(assess.starts_with("HTTP/1.1 200"), "{assess}");
        assert!(assess.contains("\"status\":\"index_incomplete\""));

        let find = format!(
            "GET /api/v1/find?limit=1&max_payload_bytes=128 HTTP/1.1\r\nHost: test\r\nAuthorization: Bearer {token}\r\n\r\n"
        );
        let find = String::from_utf8(server.handle_bytes(find.as_bytes())).unwrap();
        assert!(find.starts_with("HTTP/1.1 200"), "{find}");
        assert!(find.contains("\"status\":\"index_incomplete\""));
        assert!(find.len() <= MAX_OPERATION_RESPONSE_BYTES + 512);

        let malformed = format!(
            "GET /api/v1/find?limit=0 HTTP/1.1\r\nHost: test\r\nAuthorization: Bearer {token}\r\n\r\n"
        );
        let malformed = String::from_utf8(server.handle_bytes(malformed.as_bytes())).unwrap();
        assert!(malformed.starts_with("HTTP/1.1 400"), "{malformed}");

        let unknown = format!(
            "GET /api/v1/get/{} HTTP/1.1\r\nHost: test\r\nAuthorization: Bearer {token}\r\n\r\n",
            "0".repeat(64)
        );
        let unknown = String::from_utf8(server.handle_bytes(unknown.as_bytes())).unwrap();
        assert!(unknown.starts_with("HTTP/1.1 404"), "{unknown}");
    }
}
