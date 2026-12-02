use std::env;
use std::process::ExitCode;
mod mcp;

const DEFAULT_FIND_LIMIT: usize = 3;
const DEFAULT_PAYLOAD_BYTES: usize = 6 * 1024;

fn help() {
    println!("WEAVE {} - runtime shell", weave_core::PRODUCT_VERSION);
    println!(
 "Implemented: help | --version | status [--json] | doctor [--json] | serve | mcp | find [query] [--json] | get <revision_id> [--json] | assess [root] [--json] | reuse-first [--json]"
    );
    println!(
        "Versioned operations require WEAVE_STORE (or .weave) and WEAVE_TOKEN; MCP and OMP host integrations are unavailable."
    );
    println!("Unavailable: harvest reconcile plan apply verify rollback.");
    println!("serve binds the native LAN setup/auth/explorer service and displays setup code once on stdout.");
    println!("Start with START_HERE.md and python3 scripts/verify-pack.py.");
}

fn serve() -> ExitCode {
    let root = env::var_os("WEAVE_STORE");
    let root = root
        .as_deref()
        .unwrap_or_else(|| std::ffi::OsStr::new(".weave"));
    let store = match weave_store::Store::open(root) {
        Ok(store) => store,
        Err(error) => {
            eprintln!("Could not open WEAVE store: {error}");
            return ExitCode::from(1);
        }
    };
    let mut server = match weave_service::Server::bind_default(store) {
        Ok(server) => server,
        Err(error) => {
            eprintln!("Could not bind WEAVE service: {error}");
            return ExitCode::from(1);
        }
    };
    if let Some(code) = server.take_setup_code() {
        println!("WEAVE setup code (display once): {code}");
    }
    if let Err(error) = server.serve() {
        eprintln!("WEAVE service stopped: {error}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn operation(command: &str, args: &[String], json_output: bool) -> ExitCode {
    let (target, body) = match operation_request(command, args) {
        Ok(request) => request,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let root = env::var_os("WEAVE_STORE");
    let root = root
        .as_deref()
        .unwrap_or_else(|| std::ffi::OsStr::new(".weave"));
    let mut store = match weave_store::Store::open(root) {
        Ok(store) => store,
        Err(error) => {
            eprintln!("Could not open WEAVE store: {error}");
            return ExitCode::from(1);
        }
    };
    let authorization = env::var("WEAVE_TOKEN")
        .ok()
        .map(|token| format!("Bearer {token}"));
    let response = weave_service::execute_versioned_operation(
        &mut store,
        "GET",
        &target,
        authorization.as_deref(),
        &body,
    );
    let status = response_status(&response);
    let payload = response_body(&response);
    if json_output {
        println!("{}", String::from_utf8_lossy(payload));
    } else if (200..300).contains(&status) {
        println!("{}", String::from_utf8_lossy(payload));
    } else {
        eprintln!("{}", String::from_utf8_lossy(payload));
    }
    if (200..300).contains(&status) {
        ExitCode::SUCCESS
    } else if status == 401 || status >= 500 {
        ExitCode::from(3)
    } else {
        ExitCode::from(2)
    }
}

fn operation_request(command: &str, args: &[String]) -> Result<(String, Vec<u8>), &'static str> {
    match command {
        "find" => {
            if args.len() > 1 {
                return Err("find accepts at most one query");
            }
            let mut target = format!(
                "/api/v1/find?limit={DEFAULT_FIND_LIMIT}&max_payload_bytes={DEFAULT_PAYLOAD_BYTES}"
            );
            if let Some(query) = args.first() {
                target.push_str("&text=");
                target.push_str(&percent_encode(query));
            }
            Ok((target, Vec::new()))
        }
        "get" => {
            let Some(revision_id) = args.first() else {
                return Err("get requires a revision_id");
            };
            if args.len() != 1 {
                return Err("get accepts one revision_id");
            }
            Ok((
                format!("/api/v1/get/{}", percent_encode(revision_id)),
                Vec::new(),
            ))
        }
        "assess" => {
            if args.len() > 1 {
                return Err("assess accepts at most one root");
            }
            let mut target = "/api/v1/assess".to_owned();
            if let Some(root) = args.first() {
                target.push_str("?root=");
                target.push_str(&percent_encode(root));
            }
            Ok((target, Vec::new()))
        }
        "reuse-first" | "reuse-policy" => {
            if !args.is_empty() {
                return Err("reuse-first accepts no arguments");
            }
            Ok(("/api/v1/reuse-policy".to_owned(), Vec::new()))
        }
        _ => Err("unknown operation"),
    }
}

fn percent_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push('%');
            encoded.push(hex_digit(byte >> 4));
            encoded.push(hex_digit(byte & 0x0f));
        }
    }
    encoded
}

fn hex_digit(value: u8) -> char {
    match value {
        0..=9 => (b'0' + value) as char,
        10..=15 => (b'A' + value - 10) as char,
        _ => unreachable!(),
    }
}

fn response_status(response: &[u8]) -> u16 {
    response
        .split(|byte| *byte == b' ')
        .nth(1)
        .and_then(|status| {
            status
                .split(|byte| *byte == b'\r')
                .next()
                .and_then(|status| std::str::from_utf8(status).ok())
                .and_then(|status| status.parse().ok())
        })
        .unwrap_or(500)
}

fn response_body(response: &[u8]) -> &[u8] {
    response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|index| &response[index + 4..])
        .unwrap_or(b"{\"error\":\"invalid service response\"}")
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("help");
    let json_output = args.iter().any(|arg| arg == "--json");
    let command_args = args
        .iter()
        .skip(1)
        .filter(|arg| arg.as_str() != "--json")
        .cloned()
        .collect::<Vec<_>>();
    let json_allowed = matches!(
        command,
        "status" | "doctor" | "find" | "get" | "assess" | "reuse-first" | "reuse-policy"
    );
    if json_output && !json_allowed {
        eprintln!("Invalid arguments. Run weave help for supported bootstrap commands.");
        return ExitCode::from(2);
    }
    match command {
        "mcp" if command_args.is_empty() => {
            if let Err(error) = mcp::run() {
                eprintln!("MCP server stopped: {error}");
                return ExitCode::from(1);
            }
        }
        "help" | "--help" | "-h" if command_args.is_empty() => help(),
        "--version" | "version" if command_args.is_empty() => println!(
            "{} (stable release; qualification recorded)",
            weave_core::PRODUCT_VERSION
        ),
        "serve" if command_args.is_empty() => return serve(),
        "status" if command_args.is_empty() && json_output => println!(
            "{{\"product_version\":\"{}\",\"state\":\"m1_runtime_partial\",\"runtime_services\":\"native_lan_setup_auth_explorer\",\"implemented\":[\"pure_policy_core\",\"adapter_traits\",\"canonical_store\",\"native_lan_setup_auth\",\"authenticated_explorer\",\"operation_journal\"],\"operations\":[\"status\",\"find\",\"get\",\"assess\",\"reuse-policy\"],\"integrations\":{{\"mcp\":false,\"omp\":false}}}}",
            weave_core::PRODUCT_VERSION
        ),
        "status" if command_args.is_empty() => println!("M1 partial runtime: canonical store, native LAN setup/authenticated explorer and operation journal are available. Versioned find, get, assess and reuse-policy transport are available when authenticated. Harvesting and backup remain planned. See bootstrap/status.json for the build roadmap."),
        "doctor" if command_args.is_empty() => {
            if json_output {
                println!("{{\"status\":\"not_ready\",\"scope\":\"m1_partial_runtime\",\"runtime_checks_executed\":0,\"next\":\"weave serve\",\"operations\":[\"status\",\"find\",\"get\",\"assess\",\"reuse-policy\"],\"integrations\":{{\"mcp\":false,\"omp\":false}}}}");
            } else {
                println!("NOT READY: WEAVE has native LAN setup/authenticated explorer and versioned find/get/assess/reuse-policy transport, but harvesting, backup and OMP integration remain unavailable. Run weave serve to start the native service.");
            }
            return ExitCode::from(3);
        }
        "find" | "get" | "assess" | "reuse-first" | "reuse-policy" => {
            return operation(command, &command_args, json_output)
        }
        _ => {
            eprintln!("Command '{command}' is not implemented in the bootstrap. No action was taken.");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operation_targets_are_bounded_and_encoded() {
        let (target, body) = operation_request("find", &[String::from("a b/?")]).unwrap();
        assert!(body.is_empty());
        assert!(target.ends_with("text=a%20b%2F%3F"));
        let (target, _) = operation_request("get", &[String::from("a/b")]).unwrap();
        assert_eq!(target, "/api/v1/get/a%2Fb");
    }

    #[test]
    fn operation_arguments_reject_extra_values() {
        assert!(operation_request("get", &[]).is_err());
        assert!(operation_request("assess", &[String::from("a"), String::from("b")]).is_err());
        assert!(operation_request("reuse-first", &[String::from("strict")]).is_err());
    }
}
