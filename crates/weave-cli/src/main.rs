use std::env;
use std::process::ExitCode;

fn help() {
    println!("WEAVE {} - runtime shell", weave_core::PRODUCT_VERSION);
    println!("Implemented: help | --version | status [--json] | doctor [--json] | serve");
    println!("Planned: harvest find assess reconcile plan apply verify rollback");
    println!("Catalogue inventory and authenticated explorer are available; harvesting and backup remain planned.");
    println!("serve uses WEAVE_STORE or .weave, binds the native LAN setup/auth/explorer service, and displays setup code once on stdout.");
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

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("help");
    let extra_valid = args.len() <= 1
        || (args.len() == 2 && args[1] == "--json" && matches!(command, "status" | "doctor"));
    if !extra_valid {
        eprintln!("Invalid arguments. Run weave help for supported bootstrap commands.");
        return ExitCode::from(2);
    }
    match command {
        "help" | "--help" | "-h" => help(),
        "--version" | "version" => println!("{} (M1 alpha candidate; release qualification pending)", weave_core::PRODUCT_VERSION),
        "serve" => return serve(),
        "status" if args.get(1).is_some() => println!(
            "{{\"product_version\":\"{}\",\"state\":\"m1_runtime_partial\",\"runtime_services\":\"native_lan_setup_auth_explorer\",\"implemented\":[\"pure_policy_core\",\"adapter_traits\",\"canonical_store\",\"native_lan_setup_auth\",\"authenticated_explorer\",\"operation_journal\"]}}",
            weave_core::PRODUCT_VERSION
        ),
        "status" => println!("M1 partial runtime: canonical store, native LAN setup/authenticated explorer and operation journal are available. Harvesting and backup remain planned. See bootstrap/status.json for the build roadmap."),
        "doctor" => {
            if args.get(1).is_some() {
                println!("{{\"status\":\"not_ready\",\"scope\":\"m1_partial_runtime\",\"runtime_checks_executed\":0,\"next\":\"weave serve\"}}");
            } else {
                println!("NOT READY: WEAVE has native LAN setup/authenticated explorer and operation services, but harvesting, backup and OMP integration remain unavailable. Run weave serve to start the native service.");
            }
            return ExitCode::from(3);
        }
        _ => {
            eprintln!("Command '{command}' is not implemented in the bootstrap. No action was taken.");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
