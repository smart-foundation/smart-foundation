//! The fixture host's OWN tests: it answers a call — IN-PROCESS and OVER A
//! SOCKET — and it answers honestly when it cannot.
//!
//! These are the tests of the PROVIDER half of the kit. The client suite and
//! the implementation suite land in the next slices; what is proved here is
//! that the thing they will be pointed at actually speaks the contract.

use std::time::Duration;

use smart_conformance::contract::{fixture_tree, interface_type_id, method_ordinal};
use smart_conformance::dynamic::{build_params, read_results, ReadValue};
use smart_conformance::fixture::{Config, FixtureHost};
use smart_conformance::transport::{decode_message, CallError, Connection};
use smart_protocol::schema::cli_capnp;

/// Read a contract text field as plain text.
fn text<E>(value: Result<capnp::text::Reader<'_>, E>) -> String {
    value
        .ok()
        .and_then(|reader| reader.to_str().ok())
        .unwrap_or("")
        .to_string()
}

/// One published registration, read into plain data.
#[derive(Clone, Debug)]
struct Row {
    /// The command path the user types.
    path: String,
    /// The interface the command routes to.
    interface: String,
    /// The method the command routes to.
    method: String,
    /// Why the command cannot run, when it cannot.
    reason: Option<cli_capnp::AvailabilityReason>,
    /// The registration's metadata.
    metadata: Vec<(String, String)>,
}

impl Row {
    /// One metadata value, by key.
    fn meta(&self, key: &str) -> Option<&str> {
        self.metadata
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }
}

/// The ids of a contract method, as the contract's generated table says.
fn contract_ids(stem: &str, interface: &str, method: &str) -> (u64, u16) {
    let info = smart_protocol::contract::interface_by_name(stem, interface)
        .unwrap_or_else(|| panic!("the contract declares `{interface}`"));
    let id = smart_protocol::contract::method_id(stem, interface, method)
        .unwrap_or_else(|| panic!("the contract declares `{interface}.{method}`"));
    (info.type_id, id)
}

/// Read one registration into plain data.
fn row(command: cli_capnp::command_registration::Reader<'_>) -> Row {
    let metadata = match command.get_metadata() {
        Ok(map) => match map.get_entries() {
            Ok(entries) => (0..entries.len())
                .map(|index| {
                    let entry = entries.get(index);
                    (text(entry.get_key()), text(entry.get_value()))
                })
                .collect(),
            Err(_) => Vec::new(),
        },
        Err(_) => Vec::new(),
    };
    Row {
        path: text(command.get_command_path()),
        interface: text(command.get_interface_name()),
        method: text(command.get_method_name()),
        reason: command.get_unavailable_reason().ok(),
        metadata,
    }
}

/// The registry rows, as the host published them.
fn registry(connection: &mut Connection) -> Vec<Row> {
    let (interface, method) = contract_ids("cli", "CliService", "listCommands");
    let payload = connection
        .call(interface, method, &[])
        .expect("the registry answers");
    let reader = decode_message::<cli_capnp::cli_service::list_commands_results::Owned>(&payload)
        .expect("the registry answers decode");
    let results = reader.get().expect("the registry answers have a root");
    let commands = results.get_commands().expect("the command list is there");
    (0..commands.len()).map(|index| row(commands.get(index))).collect()
}

/// The unavailable rows, as the host published them.
fn unavailable(connection: &mut Connection) -> Vec<Row> {
    let (interface, method) = contract_ids("cli", "CliService", "listUnavailable");
    let payload = connection
        .call(interface, method, &[])
        .expect("the unavailable list answers");
    let reader = decode_message::<cli_capnp::cli_service::list_unavailable_results::Owned>(&payload)
        .expect("the unavailable list decodes");
    let results = reader.get().expect("the unavailable list has a root");
    let commands = results.get_commands().expect("the command list is there");
    (0..commands.len()).map(|index| row(commands.get(index))).collect()
}

#[test]
fn the_host_answers_the_registry_in_process() {
    let host = FixtureHost::start().expect("the fixture host starts");
    let mut connection = host.in_process().expect("the in-process session opens");
    assert_eq!(connection.namespace(), "smart-protocol");

    let commands = registry(&mut connection);
    let fixture = commands
        .iter()
        .find(|command| command.path == "fixture echo")
        .expect("the fixture command is published");
    assert_eq!(fixture.interface, "Echo");
    assert_eq!(fixture.method, "echo");

    // The method's IDENTITY is published: the ordinal the schema declares.
    assert_eq!(fixture.meta("methodId"), Some("1"), "{:?}", fixture.metadata);

    // And the schema's node tree, so a client that never compiled the schema
    // can still address the call.
    assert!(
        fixture.meta("capnpSchema").is_some(),
        "the fixture schema's tree is published"
    );
}

#[test]
fn the_host_answers_over_a_unix_socket() {
    let host = FixtureHost::start().expect("the fixture host starts");
    let mut connection = host.connect_unix().expect("the unix session opens");
    assert!(connection.label().starts_with("unix:"));

    let commands = registry(&mut connection);
    assert!(
        commands.iter().any(|command| command.path == "registry commands"),
        "the registry lists itself"
    );
}

#[test]
fn the_same_answers_come_over_every_carrier() {
    let host = FixtureHost::start().expect("the fixture host starts");

    let mut over_unix = host.connect_unix().expect("the unix session opens");
    let mut over_tcp = host.connect_tcp().expect("the tcp session opens");
    let mut in_process = host.in_process().expect("the in-process session opens");

    let (interface, method) = contract_ids("cli", "CliService", "listCommands");
    let unix_payload = over_unix.call(interface, method, &[]).expect("unix answers");
    let tcp_payload = over_tcp.call(interface, method, &[]).expect("tcp answers");
    let memory_payload = in_process.call(interface, method, &[]).expect("memory answers");

    // The transport is a CARRIER, not a dialect: the same implementation
    // answers the same bytes over every one of them.
    assert_eq!(unix_payload, tcp_payload);
    assert_eq!(unix_payload, memory_payload);
}

#[test]
fn the_host_publishes_what_it_cannot_run() {
    let host = FixtureHost::start().expect("the fixture host starts");
    let mut connection = host.in_process().expect("the in-process session opens");
    let rows = unavailable(&mut connection);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].path, "fixture broken");
    // `no-backend` — "we have not built it here" — is the contract's
    // `serviceUnavailable`, NEVER `unsupportedPlatform`.
    assert_eq!(
        rows[0].reason,
        Some(cli_capnp::AvailabilityReason::ServiceUnavailable)
    );
    assert!(rows[0].meta("reason").is_some(), "the row says WHY");
}

#[test]
fn the_host_refuses_a_method_it_does_not_implement() {
    let host = FixtureHost::start().expect("the fixture host starts");
    let mut connection = host.in_process().expect("the in-process session opens");
    let interface = interface_type_id("Echo").expect("the fixture interface has an id");
    let method = method_ordinal("Echo", "broken").expect("the fixture declares `broken`");
    match connection.call(interface, method, &[]) {
        Err(CallError::Service(error)) => {
            assert!(
                error.is_unavailable(),
                "a method the host does not serve is unavailable, not a failure: {error:?}"
            );
        }
        other => panic!("expected an honest refusal, got {other:?}"),
    }
}

#[test]
fn the_host_answers_the_fixture_schema_generically() {
    let host = FixtureHost::start().expect("the fixture host starts");
    let mut connection = host.in_process().expect("the in-process session opens");

    // The GENERIC path: the schema's own tree says what the call looks like.
    let tree = fixture_tree();
    let method = tree
        .method("Echo", "echo")
        .expect("the fixture schema declares `echo`")
        .clone();
    let params = build_params(
        &tree,
        &method,
        &[("host".to_string(), "generic".to_string())],
    )
    .expect("the params build");
    let interface = interface_type_id("Echo").expect("the fixture interface has an id");
    let payload = connection
        .call(interface, method.id, &params)
        .expect("the fixture schema answers");

    let results = read_results(&tree, method.results_type_id, &payload)
        .expect("the generic path reads the answer");
    let response = results
        .iter()
        .find(|(name, _)| name == "response")
        .map(|(_, value)| value.clone())
        .expect("the answer carries the response");
    let ReadValue::Struct(fields) = response else {
        panic!("the response is a struct");
    };
    let pong = fields
        .iter()
        .find(|(name, _)| name == "pong")
        .map(|(_, value)| value.clone());
    match pong {
        Some(ReadValue::Text(text)) => assert_eq!(text, "pong:generic"),
        other => panic!("expected the pong text, got {other:?}"),
    }
}

#[test]
fn the_host_never_answers_the_hanging_method() {
    let host = FixtureHost::start().expect("the fixture host starts");
    let mut connection = host.in_process().expect("the in-process session opens");
    connection.set_timeout(Duration::from_millis(200));
    let interface = interface_type_id("Echo").expect("the fixture interface has an id");
    let method = method_ordinal("Echo", "hang").expect("the fixture declares `hang`");
    // The host never answers: only the caller's deadline ends the call.
    assert!(
        connection.call(interface, method, &[]).is_err(),
        "the hanging call must not answer"
    );
}

#[test]
fn the_binary_serves_a_client_over_a_socket() {
    // The BINARY: a provider with nothing installed behind it. A client in
    // another process — or another language — is pointed at the socket and
    // speaks the contract against it.
    let path = std::env::temp_dir().join(format!(
        "smart-conformance-host-{}.sock",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_fixture-host"))
        .arg("--socket")
        .arg(&path)
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("the fixture-host binary starts");

    // Wait for the socket to be bound.
    let mut waited = 0;
    while !path.exists() && waited < 200 {
        std::thread::sleep(Duration::from_millis(25));
        waited += 1;
    }
    assert!(path.exists(), "the host bound its socket");

    let mut connection = Connection::connect(&smart_conformance::transport::Endpoint::new(
        "unix",
        &path.display().to_string(),
    ))
    .expect("the client reaches the host over the socket");
    let commands = registry(&mut connection);
    assert!(
        commands.iter().any(|command| command.path == "fixture echo"),
        "the host publishes its registry over the socket"
    );

    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_file(&path);
}

#[test]
#[cfg(feature = "schema-network")]
fn the_host_serves_the_capability_class_it_was_given() {
    // The read-only class: a mutating verb is refused, with the reason.
    let read_only = FixtureHost::start_with(Config::default()).expect("the host starts");
    let mut connection = read_only.in_process().expect("the session opens");
    let (interface, method) = contract_ids("network", "Network", "setNetworking");
    match connection.call(interface, method, &[]) {
        Err(CallError::Service(error)) => assert!(error.is_permission(), "{error:?}"),
        other => panic!("expected a permission refusal, got {other:?}"),
    }

    // The control class: the same verb succeeds.
    let control = FixtureHost::start_with(Config {
        control: true,
        ..Config::default()
    })
    .expect("the host starts");
    let mut connection = control.in_process().expect("the session opens");
    let (interface, method) = contract_ids("network", "Network", "setNetworking");
    assert!(
        connection.call(interface, method, &[]).is_ok(),
        "the control class may mutate"
    );
}
