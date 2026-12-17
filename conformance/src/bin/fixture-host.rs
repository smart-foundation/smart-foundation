//! The FIXTURE HOST, as a binary: a provider with NOTHING installed behind
//! it, reachable over a unix socket (and the same service over a TCP port).
//!
//! A client — in any language, in any process — can be pointed at this socket
//! and speak the contract's own call model against it. Nothing has to be
//! installed, because there is nothing behind it but the schema.
//!
//! ```text
//! fixture-host --socket /tmp/smart-fixture.sock [--control]
//! ```
//!
//! The socket path is printed on stdout as it is bound, so a harness can
//! read it. The host serves until it is killed.

use std::path::PathBuf;
use std::process::ExitCode;

use smart_conformance::fixture::{Config, FixtureHost};

/// The usage the host prints when it is asked for help.
const USAGE: &str = "\
fixture-host — the smart-protocol fixture host (a schema-only provider)

USAGE:
    fixture-host [--socket <PATH>] [--control]

OPTIONS:
    -s, --socket <PATH>   the unix socket to bind (default: a temporary path)
        --control         serve the mutating verbs (the control capability class)
    -h, --help            print this help

The socket path is printed on stdout when the host is bound.
";

fn main() -> ExitCode {
    let mut socket: Option<PathBuf> = None;
    let mut control = false;
    let mut args = std::env::args().skip(1);
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--socket" | "-s" => match args.next() {
                Some(path) => socket = Some(PathBuf::from(path)),
                None => {
                    eprintln!("fixture-host: --socket needs a path");
                    return ExitCode::FAILURE;
                }
            },
            "--control" => control = true,
            "--help" | "-h" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("fixture-host: unknown argument `{other}`");
                print!("{USAGE}");
                return ExitCode::FAILURE;
            }
        }
    }

    let config = Config {
        control,
        ..Config::default()
    };

    let host = match socket {
        Some(path) => FixtureHost::start_at(&path, config),
        None => FixtureHost::start_with(config),
    };
    let host = match host {
        Ok(host) => host,
        Err(error) => {
            eprintln!("fixture-host: cannot bind: {error}");
            return ExitCode::FAILURE;
        }
    };

    println!("{}", host.unix_path().display());
    println!("tcp:{}", host.tcp_address());
    use std::io::Write;
    let _ = std::io::stdout().flush();

    // Serve until killed: the accept loops own the sockets, and this thread
    // only has to stay alive.
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}
