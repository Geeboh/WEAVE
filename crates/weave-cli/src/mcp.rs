use std::env;
use std::io::{self, BufRead, Write};

use serde_json::{json, Value};

const PROTOCOL_VERSION: &str = "2025-11-25";
const TOOLS: &[(&str, &str)] = &[
    ("weave_status", "Return bounded WEAVE status."),
    ("weave_find", "Find eligible assets with bounded summaries."),
    ("weave_get", "Retrieve a bounded revision reference."),
    ("weave_assess", "Assess a pinned revision or scope."),
    ("weave_reuse_policy", "Return the active reuse policy."),
];

pub fn run() -> Result<(), String> {
    let root = env::var_os("WEAVE_STORE").unwrap_or_else(|| ".weave".into());
    let mut store = weave_store::Store::open(root).map_err(|error| error.to_string())?;
    let token =
        env::var("WEAVE_TOKEN").map_err(|_| "WEAVE_TOKEN is required for MCP".to_owned())?;
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = line.map_err(|error| error.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let request: Value =
            serde_json::from_str(&line).map_err(|_| "invalid JSON-RPC request".to_owned())?;
        if request.get("method").and_then(Value::as_str) == Some("notifications/initialized") {
            continue;
        }
        let response = dispatch(&mut store, &token, &request);
        serde_json::to_writer(&mut stdout, &response).map_err(|error| error.to_string())?;
        stdout.write_all(b"\n").map_err(|error| error.to_string())?;
        stdout.flush().map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn dispatch(store: &mut weave_store::Store, token: &str, request: &Value) -> Value {
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let method = request
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match method {
        "initialize" => {
            json!({"jsonrpc":"2.0","id":id,"result":{"protocolVersion":PROTOCOL_VERSION,"capabilities":{"tools":{"listChanged":false}},"serverInfo":{"name":"weave","version":weave_core::PRODUCT_VERSION}}})
        }
        "tools/list" => {
            json!({"jsonrpc":"2.0","id":id,"result":{"tools":TOOLS.iter().map(|(name,description)| json!({"name":name,"description":description,"inputSchema":{"type":"object","additionalProperties":true}})).collect::<Vec<_>>()}})
        }
        "tools/call" => call_tool(
            store,
            token,
            id,
            request.get("params").unwrap_or(&Value::Null),
        ),
        _ => json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"method not found"}}),
    }
}

fn call_tool(store: &mut weave_store::Store, token: &str, id: Value, params: &Value) -> Value {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let target = match name {
        "weave_status" => "/api/v1/status".to_owned(),
        "weave_reuse_policy" => "/api/v1/reuse-policy".to_owned(),
        "weave_find" => format!(
            "/api/v1/find?limit=3&max_payload_bytes=6144&text={}",
            encode(
                args.get("query")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
            )
        ),
        "weave_get" => format!(
            "/api/v1/get/{}",
            encode(
                args.get("revision_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
            )
        ),
        "weave_assess" => assess_target(&args),
        _ => {
            return json!({"jsonrpc":"2.0","id":id,"error":{"code":-32602,"message":"unknown WEAVE tool"}})
        }
    };
    let response = weave_service::execute_versioned_operation(
        store,
        "GET",
        &target,
        Some(&format!("Bearer {token}")),
        &[],
    );
    let body = response_body(&response);
    let text = String::from_utf8_lossy(body).into_owned();
    let parsed: Value = serde_json::from_slice(body)
        .unwrap_or_else(|_| json!({"error":"invalid service response"}));
    json!({"jsonrpc":"2.0","id":id,"result":{"content":[{"type":"text","text":text}],"structuredContent":parsed,"isError":!response.starts_with(b"HTTP/1.1 2")}})
}

fn assess_target(args: &Value) -> String {
    let mut target = "/api/v1/assess".to_owned();
    let mut first = true;
    for (key, value) in [
        ("revision_id", args.get("revision_id").and_then(Value::as_str)),
        ("root", args.get("root").and_then(Value::as_str)),
    ] {
        if let Some(value) = value {
            target.push(if first { '?' } else { '&' });
            first = false;
            target.push_str(key);
            target.push('=');
            target.push_str(&encode(value));
        }
    }
    if let Some(value) = args.get("max_payload_bytes").and_then(Value::as_u64) {
        target.push(if first { '?' } else { '&' });
        target.push_str("max_payload_bytes=");
        target.push_str(&value.to_string());
    }
    target
}

fn response_body(response: &[u8]) -> &[u8] {
    response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|index| &response[index + 4..])
        .unwrap_or(b"{}")
}
fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() {
                (byte as char).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tools_are_bounded_and_named() {
        assert_eq!(TOOLS.len(), 5);
        assert_eq!(PROTOCOL_VERSION, "2025-11-25");
        assert_eq!(encode("a b"), "a%20b");
    }
    #[test]
    fn assess_preserves_scope_and_revision() {
        assert_eq!(
            assess_target(&json!({
                "revision_id": "abc",
                "root": "src/a b",
                "max_payload_bytes": 1024
            })),
            "/api/v1/assess?revision_id=abc&root=src%2Fa%20b&max_payload_bytes=1024"
        );
    }
}
