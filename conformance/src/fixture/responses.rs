//! The fixture host's DETERMINISTIC answers.
//!
//! Every literal here is derived from the contract's own shapes: a field the
//! schema declares is set, a field it does not declare is not invented, and
//! nothing is read from the machine the host happens to run on. Two runs of
//! the fixture host produce the same bytes — that is what makes it usable as
//! a conformance fixture at all.
//!
//! PORTED from `smart-cli-ng/tests/support/mock.rs` (the answer builders) and
//! from `smart-cli-ng/tests/fixtures/fixture.capnp` (the fixture schema).

use std::fmt::Write;

use capnp::capability::Results;
use smart_protocol::schema::cli_capnp;

/// Copy a built message into the call's results struct (the contract's own
/// results struct, byte for byte).
pub fn fill<'a, T>(
    message: &'a capnp::message::Builder<capnp::message::HeapAllocator>,
    mut results: Results<T>,
) where
    T: capnp::traits::Owned,
{
    if let Ok(reader) = message.get_root_as_reader::<T::Reader<'a>>() {
        let _ = results.set(reader);
    }
}

/// One command the fixture host publishes in its registry.
#[derive(Clone, Debug)]
pub struct PublishedCommand {
    /// The path the user types.
    pub path: &'static str,
    /// The schema the command routes through.
    pub schema_id: u64,
    /// The interface the command routes to.
    pub interface: &'static str,
    /// The method the command routes to.
    pub method: &'static str,
    /// The domain the command belongs to.
    pub domain: &'static str,
    /// The one-line summary a help listing shows.
    pub summary: &'static str,
}

/// The command surface the fixture host publishes.
///
/// The PATHS are the host's own grammar; the IDENTITY (schema id, interface,
/// method) is the contract's, read from the generated table — never a
/// hand-written ordinal.
pub fn published_commands() -> Vec<PublishedCommand> {
    let mut commands: Vec<PublishedCommand> = Vec::new();

    let cli_id = smart_protocol::contract::schema_id("cli").unwrap_or(0);
    let abi_id = smart_protocol::contract::schema_id("abi").unwrap_or(0);
    let capability_id = smart_protocol::contract::schema_id("capability").unwrap_or(0);

    for (path, interface, method, domain, summary) in [
        (
            "registry commands",
            "CliService",
            "listCommands",
            "registry",
            "every registered command",
        ),
        (
            "registry unavailable",
            "CliService",
            "listUnavailable",
            "registry",
            "the commands that cannot run here, and why",
        ),
        (
            "cli execute",
            "CliService",
            "execute",
            "registry",
            "run one command and answer with its result",
        ),
        (
            "abi handshake",
            "AbiService",
            "handshake",
            "contract",
            "the schemas this host and the caller both speak",
        ),
        (
            "authority list",
            "CapabilityService",
            "list",
            "authority",
            "the capabilities this host holds",
        ),
    ] {
        let schema_id = match interface {
            "CliService" => cli_id,
            "AbiService" => abi_id,
            _ => capability_id,
        };
        commands.push(PublishedCommand {
            path,
            schema_id,
            interface,
            method,
            domain,
            summary,
        });
    }

    #[cfg(feature = "schema-network")]
    {
        let id = smart_protocol::contract::schema_id("network").unwrap_or(0);
        for (path, method, summary) in [
            ("net status", "getStatus", "the current connection status"),
            ("net interfaces", "getInterfaces", "the network interfaces"),
            (
                "net wifi list",
                "listKnownWifiNetworks",
                "the known wifi networks",
            ),
            ("net bandwidth", "getCounters", "the interface counters"),
            (
                "net watch status",
                "subscribeStatus",
                "the status subscription",
            ),
            (
                "net networking",
                "isNetworkingEnabled",
                "whether networking is enabled",
            ),
        ] {
            commands.push(PublishedCommand {
                path,
                schema_id: id,
                interface: "Network",
                method,
                domain: "network",
                summary,
            });
        }
    }

    // The FIXTURE schema's commands: a schema no client has compiled. The
    // only way to reach them is the generic path — the registry names the
    // method, the metadata publishes the schema's node tree.
    let fixture_id = crate::contract::fixture_schema_id();
    for (path, method, summary) in [
        ("fixture ping", "ping", "the fixture schema's ping"),
        (
            "fixture echo",
            "echo",
            "the fixture schema's echo (a schema the client never compiled)",
        ),
        (
            "fixture broken",
            "broken",
            "a method this host does not implement",
        ),
    ] {
        commands.push(PublishedCommand {
            path,
            schema_id: fixture_id,
            interface: "Echo",
            method,
            domain: "fixture",
            summary,
        });
    }

    commands
}

/// The metadata a registration carries.
///
/// The method's IDENTITY (the ordinal the schema declares) and, for a schema
/// the client never compiled, the schema's node tree. Both are contract-legal
/// map entries — the registry's metadata is an open map.
pub fn metadata_entries(command: &PublishedCommand) -> Vec<(String, String)> {
    let mut entries: Vec<(String, String)> = Vec::new();
    if let Some(ordinal) = crate::contract::method_ordinal(command.interface, command.method) {
        entries.push((
            crate::dynamic::METHOD_ID_METADATA_KEY.to_string(),
            ordinal.to_string(),
        ));
    }
    if command.domain == "fixture" {
        entries.push((
            crate::dynamic::SCHEMA_METADATA_KEY.to_string(),
            fixture_schema_hex(),
        ));
    }
    entries
}

/// The fixture schema's node tree, hex-encoded: the contract's own
/// `CodeGeneratorRequest`, published so a client that never compiled the
/// schema can still address the call.
pub fn fixture_schema_hex() -> String {
    let mut out = String::with_capacity(crate::contract::FIXTURE_SCHEMA_BYTES.len() * 2);
    for byte in crate::contract::FIXTURE_SCHEMA_BYTES {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Write a `T.StringMap` from the entries.
pub fn write_metadata(
    map: &mut smart_protocol::schema::types_capnp::string_map::Builder<'_>,
    entries: &[(&str, &str)],
) {
    let mut list = map.reborrow().init_entries(entries.len() as u32);
    for (index, (key, value)) in entries.iter().enumerate() {
        let mut entry = list.reborrow().get(index as u32);
        entry.reborrow().set_key(key);
        entry.set_value(value);
    }
}

/// The wire reason a reason class publishes, in the contract's own enum.
pub fn wire_reason(reason: crate::availability::ReasonClass) -> cli_capnp::AvailabilityReason {
    reason.wire_reason().to_contract()
}

// ── the contract's own answers ─────────────────────────────────────────────

/// The `T.VoidResult` that says a call succeeded.
pub fn void_ok_msg() -> capnp::message::Builder<capnp::message::HeapAllocator> {
    let mut message = capnp::message::Builder::new_default();
    {
        let mut root =
            message.init_root::<smart_protocol::schema::types_capnp::void_result::Builder<'_>>();
        root.set_success(());
    }
    message
}

/// The `T.ExitStatus` that says the call exited 0.
pub fn exit_zero_msg() -> capnp::message::Builder<capnp::message::HeapAllocator> {
    let mut message = capnp::message::Builder::new_default();
    {
        let mut root =
            message.init_root::<smart_protocol::schema::types_capnp::exit_status::Builder<'_>>();
        root.set_exited(0);
    }
    message
}

// ── the network family ─────────────────────────────────────────────────────

/// The network interfaces: one interface, deterministic.
#[cfg(feature = "schema-network")]
pub fn interfaces_msg() -> capnp::message::Builder<capnp::message::HeapAllocator> {
    use smart_protocol::schema::network_capnp::network as w;
    let mut message = capnp::message::Builder::new_default();
    {
        let mut root = message.init_root::<w::get_interfaces_results::Builder<'_>>();
        let mut list = root.reborrow().init_interfaces(1);
        let mut interface = list.reborrow().get(0);
        interface.reborrow().init_id().set_id(1);
        interface.reborrow().set_name("fixture0");
        interface.reborrow().set_type("wifi");
        interface.set_up(true);
        interface.set_connected(true);
        interface.set_mt_u(1500);
    }
    message
}

/// The connection status: connected, on a named interface.
#[cfg(feature = "schema-network")]
pub fn status_msg() -> capnp::message::Builder<capnp::message::HeapAllocator> {
    use smart_protocol::schema::network_capnp::network as w;
    let mut message = capnp::message::Builder::new_default();
    {
        let mut root = message.init_root::<w::get_status_results::Builder<'_>>();
        let mut status = root.reborrow().init_status();
        status.set_connected(true);
        status.reborrow().init_interface().set_id(1);
        status.reborrow().set_type("wifi");
        status.set_strength(-52);
        status.set_speed(866_000_000);
        status.set_quality(87);
        status.reborrow().set_host_state("managed");
        status.reborrow().init_wifi().reborrow().set_ssid("FixtureNet");
    }
    message
}

/// The interface counters: fixed numbers, so a comparison is a comparison.
#[cfg(feature = "schema-network")]
pub fn counters_msg() -> capnp::message::Builder<capnp::message::HeapAllocator> {
    use smart_protocol::schema::network_capnp::network as w;
    let mut message = capnp::message::Builder::new_default();
    {
        let mut root = message.init_root::<w::get_counters_results::Builder<'_>>();
        let mut counters = root.reborrow().init_counters();
        counters.set_bytes_in(123_456);
        counters.set_bytes_out(78_910);
        counters.set_packets_in(1_000);
        counters.set_packets_out(900);
    }
    message
}

/// The known wifi networks: two, one of them auto-connecting.
#[cfg(feature = "schema-network")]
pub fn known_wifi_msg() -> capnp::message::Builder<capnp::message::HeapAllocator> {
    use smart_protocol::schema::network_capnp::network as w;
    let mut message = capnp::message::Builder::new_default();
    {
        let mut root = message.init_root::<w::list_known_wifi_networks_results::Builder<'_>>();
        let mut list = root.reborrow().init_networks(2);
        let mut first = list.reborrow().get(0);
        first.reborrow().set_ssid("FixtureNet");
        first.reborrow().set_security("wpa2");
        first.set_auto_connect(true);
        let mut second = list.reborrow().get(1);
        second.reborrow().set_ssid("FixtureGuest");
        second.reborrow().set_security("open");
        second.set_auto_connect(false);
        root.set_total(2);
    }
    message
}

/// Whether networking is enabled.
#[cfg(feature = "schema-network")]
pub fn networking_enabled_msg(
    enabled: bool,
) -> capnp::message::Builder<capnp::message::HeapAllocator> {
    use smart_protocol::schema::network_capnp::network as w;
    let mut message = capnp::message::Builder::new_default();
    {
        let mut root = message.init_root::<w::is_networking_enabled_results::Builder<'_>>();
        root.set_enabled(enabled);
    }
    message
}

// ── the discovery family ───────────────────────────────────────────────────

/// Write the service descriptor the host publishes about itself.
#[cfg(feature = "schema-discovery")]
pub fn write_descriptor(
    descriptor: &mut smart_protocol::schema::discovery_capnp::service_descriptor::Builder<'_>,
    name: &str,
    carrier: &str,
    address: &str,
    call_model: &str,
) {
    descriptor.reborrow().set_name(name);
    descriptor.set_category("network");
    descriptor
        .reborrow()
        .init_id()
        .set_id(smart_protocol::contract::schema_id("types").unwrap_or(0));
    let mut endpoints = descriptor.reborrow().init_endpoints(1);
    let mut endpoint = endpoints.reborrow().get(0);
    endpoint.set_transport(carrier);
    endpoint.set_address(address);
    write_metadata(
        &mut endpoint.reborrow().init_metadata(),
        &[
            ("callModel", call_model),
            ("carrier", carrier),
        ],
    );
    write_metadata(
        &mut descriptor.reborrow().init_metadata(),
        &[("callModel", call_model)],
    );
}

/// The discovery answer: the services the host publishes, honouring the
/// filter it was asked for.
#[cfg(feature = "schema-discovery")]
pub fn discovery_lookup_msg(
    asked: &str,
    service: &str,
    carrier: &str,
    address: &str,
    call_model: &str,
) -> capnp::message::Builder<capnp::message::HeapAllocator> {
    use smart_protocol::schema::discovery_capnp::discovery as w;
    let mut message = capnp::message::Builder::new_default();
    {
        let mut root = message.init_root::<w::lookup_results::Builder<'_>>();
        if asked != service {
            root.set_total(0);
            return message;
        }
        let mut list = root.reborrow().init_services(1);
        let mut descriptor = list.reborrow().get(0);
        write_descriptor(&mut descriptor, service, carrier, address, call_model);
        root.set_total(1);
    }
    message
}

/// The discovery answer for a name: present, or honestly absent.
#[cfg(feature = "schema-discovery")]
pub fn discovery_resolve_msg(
    asked: &str,
    service: &str,
    carrier: &str,
    address: &str,
    call_model: &str,
) -> capnp::message::Builder<capnp::message::HeapAllocator> {
    use smart_protocol::schema::discovery_capnp::discovery as w;
    let mut message = capnp::message::Builder::new_default();
    {
        let mut root = message.init_root::<w::resolve_results::Builder<'_>>();
        if asked != service {
            root.set_present(false);
            return message;
        }
        let mut descriptor = root.reborrow().init_descriptor();
        write_descriptor(&mut descriptor, service, carrier, address, call_model);
        root.set_present(true);
    }
    message
}
