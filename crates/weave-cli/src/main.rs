use std::env;
use std::process::ExitCode;

fn help() {
    println!("WEAVE {} - bootstrap shell", weave_core::PRODUCT_VERSION);
    println!("Implemented: help | --version | status [--json] | doctor [--json]");
    println!("Planned: harvest find assess reconcile plan apply verify rollback serve");
    println!("No catalogue, server, harvesting or project mutation is implemented yet.");
    println!("Start with START_HERE.md and python3 scripts/verify-pack.py.");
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
        "--version" | "version" => println!("{} (bootstrap, not a product release)", weave_core::PRODUCT_VERSION),
        "status" if args.get(1).is_some() => println!(
            "{{\"product_version\":\"{}\",\"state\":\"bootstrap\",\"runtime_services\":\"not_implemented\",\"implemented\":[\"pure_policy_core\",\"adapter_traits\",\"cli_shell\"]}}",
            weave_core::PRODUCT_VERSION
        ),
        "status" => println!("Bootstrap: pure policy core, adapter traits and CLI shell. Runtime services are not implemented. See bootstrap/status.json for the build roadmap."),
        "doctor" => {
            if args.get(1).is_some() {
                println!("{{\"status\":\"not_ready\",\"scope\":\"bootstrap_shell\",\"runtime_checks_executed\":0,\"next\":\"python3 scripts/verify-pack.py\"}}");
            } else {
                println!("NOT READY: WEAVE runtime does not exist yet. This command has not checked a database, server, backup or OMP integration. Validate the build pack with python3 scripts/verify-pack.py.");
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
