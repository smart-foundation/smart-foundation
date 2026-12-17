//! The fixture host's SERVERS: the contract's GENERATED server traits,
//! implemented from the schema alone.
//!
//! There is no hand-written ordinal table here and no second wire
//! vocabulary: the interface id and the method id arrive from the wire, and
//! the generated dispatch routes them. That is what makes this host the proof
//! that "write your own implementation, and the client works the same".
//!
//! PORTED from `smart-cli-ng/tests/support/mock.rs` (the server traits and
//! their refusals).

use std::rc::Rc;
use std::sync::atomic::Ordering;

use smart_protocol::schema::capability_capnp::Operation;
use smart_protocol::schema::{abi_capnp, capability_capnp, cli_capnp};

use crate::fixture::fixture_schema;
use crate::fixture::responses::{self, fill};
use crate::fixture::ServeConfig;

/// The contract's own refusal, as an RPC error whose text carries the
/// contract's code token first (the channel the contract defines).
pub fn refuse(code: &str, what: &str) -> capnp::Error {
    capnp::Error {
        kind: match code {
            "permissionDenied" => capnp::ErrorKind::Failed,
            "notSupported" | "unavailable" => capnp::ErrorKind::Unimplemented,
            _ => capnp::ErrorKind::Failed,
        },
        extra: format!("{code}: {what}"),
    }
}

/// The read-only class's refusal.
pub fn denied() -> capnp::Error {
    refuse(
        "permissionDenied",
        "a control verb; this connection's capability class is ReadOnly",
    )
}

// ── the ABI ────────────────────────────────────────────────────────────────

/// The ABI service: the contract's own handshake.
pub struct AbiServer {
    /// The host's configuration.
    cfg: ServeConfig,
}

impl AbiServer {
    /// A server that answers with the host's own schemas.
    pub fn new(cfg: ServeConfig) -> Self {
        Self { cfg }
    }
}

/// The schemas this host speaks: the foundation families, the families this
/// build enables, and the FIXTURE schema.
fn served_schemas() -> Vec<(u64, String)> {
    let mut out: Vec<(u64, String)> = Vec::new();
    for stem in ["abi", "cli", "capability", "types"] {
        if let Some(id) = smart_protocol::contract::schema_id(stem) {
            out.push((id, format!("smart-protocol/{stem}")));
        }
    }
    #[cfg(feature = "schema-network")]
    if let Some(id) = smart_protocol::contract::schema_id("network") {
        out.push((id, "smart-protocol/network".to_string()));
    }
    #[cfg(feature = "schema-discovery")]
    if let Some(id) = smart_protocol::contract::schema_id("discovery") {
        out.push((id, "smart-protocol/discovery".to_string()));
    }
    out.push((
        crate::contract::fixture_schema_id(),
        "smart-conformance/fixture".to_string(),
    ));
    out
}

impl abi_capnp::abi_service::Server for AbiServer {
    fn handshake(
        self: Rc<Self>,
        _params: abi_capnp::abi_service::HandshakeParams,
        results: abi_capnp::abi_service::HandshakeResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        let _ = &self.cfg;
        let mut message = capnp::message::Builder::new_default();
        {
            let mut root =
                message.init_root::<abi_capnp::abi_service::handshake_results::Builder<'_>>();
            let mut response = root.reborrow().init_response();
            let mut matched = response.reborrow().init_matched();
            matched.set_namespace("smart-protocol");
            let mut version = matched.reborrow().init_version();
            version.set_major(0);
            version.set_minor(1);
            version.set_patch(0);
            let served = served_schemas();
            let mut schemas = matched.reborrow().init_schema_versions(served.len() as u32);
            for (index, (id, name)) in served.iter().enumerate() {
                let mut schema = schemas.reborrow().get(index as u32);
                schema.set_id(*id);
                schema.set_name(name);
                schema.set_major(0);
                schema.set_minor(1);
            }
        }
        fill(&message, results);
        std::future::ready(Ok(()))
    }
}

// ── the authority ──────────────────────────────────────────────────────────

/// The capability service: what this host HOLDS, published by itself.
pub struct CapabilityServer {
    /// The host's configuration.
    cfg: ServeConfig,
}

impl CapabilityServer {
    /// A server that publishes the host's capability class.
    pub fn new(cfg: ServeConfig) -> Self {
        Self { cfg }
    }
}

impl capability_capnp::capability_service::Server for CapabilityServer {
    fn list(
        self: Rc<Self>,
        _params: capability_capnp::capability_service::ListParams,
        results: capability_capnp::capability_service::ListResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        let control = self.cfg.state.control;
        let service = self.cfg.config.service_name.clone();
        let mut message = capnp::message::Builder::new_default();
        {
            let mut root = message
                .init_root::<capability_capnp::capability_service::list_results::Builder<'_>>();
            let mut list = root.reborrow().init_caps(1);
            let mut capability = list.reborrow().get(0);
            {
                let id = capability.reborrow().init_id(4);
                id.copy_from_slice(&[0x66, 0x69, 0x78, 0x74]);
            }
            capability.set_target(&service);
            let operations = if control { 2 } else { 1 };
            let mut ops = capability.reborrow().init_operations(operations);
            ops.reborrow().set(0, Operation::Read);
            if control {
                ops.reborrow().set(1, Operation::Execute);
            }
            capability.reborrow().init_audit().set_issuer(&service);
            root.set_total_count(1);
        }
        fill(&message, results);
        std::future::ready(Ok(()))
    }
}

// ── the registry ───────────────────────────────────────────────────────────

/// The CLI service: the command registry and the payload call.
pub struct CliServer {
    /// The host's configuration.
    cfg: ServeConfig,
}

impl CliServer {
    /// A server that publishes the host's registry.
    pub fn new(cfg: ServeConfig) -> Self {
        Self { cfg }
    }
}

impl cli_capnp::cli_service::Server for CliServer {
    fn list_commands(
        self: Rc<Self>,
        _params: cli_capnp::cli_service::ListCommandsParams,
        results: cli_capnp::cli_service::ListCommandsResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        let published = responses::published_commands();
        let unavailable = self.cfg.config.unavailable.clone();
        let mut message = capnp::message::Builder::new_default();
        {
            let mut root =
                message.init_root::<cli_capnp::cli_service::list_commands_results::Builder<'_>>();
            let mut list = root.reborrow().init_commands(published.len() as u32);
            for (index, command) in published.iter().enumerate() {
                let mut registration = list.reborrow().get(index as u32);
                registration.reborrow().set_command_path(command.path);
                registration
                    .reborrow()
                    .init_schema_id()
                    .set_id(command.schema_id);
                registration.reborrow().set_interface_name(command.interface);
                registration.reborrow().set_method_name(command.method);
                let mut presentation = registration.reborrow().init_presentation();
                presentation.reborrow().set_domain(command.domain);
                presentation.reborrow().set_summary(command.summary);
                presentation.set_order(index as u32);
                presentation.set_no_args_valid(true);

                // The metadata: the method's IDENTITY and, for a schema the
                // client never compiled, the schema's node tree.
                let entries = responses::metadata_entries(command);
                let mut metadata = registration.reborrow().init_metadata();
                let mut map = metadata.reborrow().init_entries(entries.len() as u32);
                for (entry_index, (key, value)) in entries.iter().enumerate() {
                    let mut entry = map.reborrow().get(entry_index as u32);
                    entry.reborrow().set_key(key);
                    entry.set_value(value);
                }

                // A command that cannot run here says so, and says WHY.
                if let Some(entry) = unavailable.iter().find(|entry| entry.path == command.path) {
                    registration.set_unavailable_reason(responses::wire_reason(entry.reason));
                    let mut metadata = registration.reborrow().init_metadata();
                    responses::write_metadata(
                        &mut metadata,
                        &[("reason", entry.detail.as_str())],
                    );
                }
            }
            root.set_total(published.len() as u64);
        }
        fill(&message, results);
        std::future::ready(Ok(()))
    }

    fn list_unavailable(
        self: Rc<Self>,
        _params: cli_capnp::cli_service::ListUnavailableParams,
        results: cli_capnp::cli_service::ListUnavailableResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        let published = responses::published_commands();
        let unavailable = self.cfg.config.unavailable.clone();
        let mut message = capnp::message::Builder::new_default();
        {
            let mut root =
                message.init_root::<cli_capnp::cli_service::list_unavailable_results::Builder<'_>>();
            let rows: Vec<&responses::PublishedCommand> = published
                .iter()
                .filter(|command| {
                    unavailable.iter().any(|entry| entry.path == command.path)
                })
                .collect();
            let mut list = root.reborrow().init_commands(rows.len() as u32);
            for (index, command) in rows.iter().enumerate() {
                let Some(entry) = unavailable
                    .iter()
                    .find(|entry| entry.path == command.path)
                else {
                    continue;
                };
                let mut registration = list.reborrow().get(index as u32);
                registration.reborrow().set_command_path(command.path);
                registration
                    .reborrow()
                    .init_schema_id()
                    .set_id(command.schema_id);
                registration.reborrow().set_interface_name(command.interface);
                registration.reborrow().set_method_name(command.method);
                let mut presentation = registration.reborrow().init_presentation();
                presentation.reborrow().set_domain(command.domain);
                presentation.reborrow().set_summary(command.summary);
                registration.set_unavailable_reason(responses::wire_reason(entry.reason));
                let mut metadata = registration.reborrow().init_metadata();
                responses::write_metadata(
                    &mut metadata,
                    &[("reason", entry.detail.as_str())],
                );
            }
            root.set_total(rows.len() as u64);
        }
        fill(&message, results);
        std::future::ready(Ok(()))
    }

    fn execute(
        self: Rc<Self>,
        params: cli_capnp::cli_service::ExecuteParams,
        results: cli_capnp::cli_service::ExecuteResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        let command = params
            .get()
            .ok()
            .and_then(|params| params.get_request().ok())
            .map(|request| {
                request
                    .get_command()
                    .ok()
                    .and_then(|text| text.to_str().ok())
                    .unwrap_or("")
                    .to_string()
            })
            .unwrap_or_default();
        let payload = format!("{{\"fixture\":true,\"command\":\"{command}\"}}");
        let mut message = capnp::message::Builder::new_default();
        {
            let mut root =
                message.init_root::<cli_capnp::cli_service::execute_results::Builder<'_>>();
            let mut result = root.reborrow().init_result();
            result.reborrow().init_exit_status().set_exited(0);
            let output = result.reborrow().init_output();
            output
                .init_inline(payload.len() as u32)
                .copy_from_slice(payload.as_bytes());
            let error_output = result.reborrow().init_error_output();
            error_output.init_inline(0);
            result.reborrow().init_duration().set_nanoseconds(0);
        }
        fill(&message, results);
        std::future::ready(Ok(()))
    }
}

// ── the fixture schema ─────────────────────────────────────────────────────

/// The FIXTURE schema's server: the proof that a client can call a schema it
/// never compiled.
pub struct EchoServer {
    /// The host's configuration.
    cfg: ServeConfig,
}

impl EchoServer {
    /// A server for the fixture schema's own interface.
    pub fn new(cfg: ServeConfig) -> Self {
        Self { cfg }
    }
}

impl fixture_schema::echo::Server for EchoServer {
    fn ping(
        self: Rc<Self>,
        _params: fixture_schema::echo::PingParams,
        results: fixture_schema::echo::PingResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        let mut message = capnp::message::Builder::new_default();
        {
            let mut root =
                message.init_root::<fixture_schema::echo::ping_results::Builder<'_>>();
            let mut response = root.reborrow().init_response();
            response.set_pong("pong:fixture-host");
            response.set_count(1);
            response.set_ok(true);
        }
        fill(&message, results);
        std::future::ready(Ok(()))
    }

    fn echo(
        self: Rc<Self>,
        params: fixture_schema::echo::EchoParams,
        results: fixture_schema::echo::EchoResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        let host = params
            .get()
            .ok()
            .and_then(|params| params.get_host().ok())
            .and_then(|text| text.to_str().ok())
            .unwrap_or("")
            .to_string();
        let count = params.get().ok().map(|params| params.get_count()).unwrap_or(1);
        let mut message = capnp::message::Builder::new_default();
        {
            let mut root =
                message.init_root::<fixture_schema::echo::echo_results::Builder<'_>>();
            let mut response = root.reborrow().init_response();
            response.set_pong(format!("pong:{host}"));
            response.set_count(count);
            response.set_ok(true);
        }
        fill(&message, results);
        std::future::ready(Ok(()))
    }

    fn broken(
        self: Rc<Self>,
        _params: fixture_schema::echo::BrokenParams,
        _results: fixture_schema::echo::BrokenResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        std::future::ready(Err(refuse(
            "notSupported",
            "this host does not implement `broken`",
        )))
    }

    fn hang(
        self: Rc<Self>,
        _params: fixture_schema::echo::HangParams,
        _results: fixture_schema::echo::HangResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        // The host NEVER answers this call: only the caller's deadline ends
        // it. That is the one path a fixture cannot fake.
        std::future::pending()
    }

    fn fail(
        self: Rc<Self>,
        _params: fixture_schema::echo::FailParams,
        _results: fixture_schema::echo::FailResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        std::future::ready(Err(refuse(
            "failed",
            "the fixture host could not complete the call",
        )))
    }
}

// ── the network family ─────────────────────────────────────────────────────

/// The network family: the GENERATED server trait, implemented from the
/// schema alone.
#[cfg(feature = "schema-network")]
pub struct NetworkServer {
    /// The host's configuration.
    cfg: ServeConfig,
}

#[cfg(feature = "schema-network")]
impl NetworkServer {
    /// A server for the network family.
    pub fn new(cfg: ServeConfig) -> Self {
        Self { cfg }
    }
}

#[cfg(feature = "schema-network")]
impl smart_protocol::schema::network_capnp::network::Server for NetworkServer {
    fn get_interfaces(
        self: Rc<Self>,
        _params: smart_protocol::schema::network_capnp::network::GetInterfacesParams,
        results: smart_protocol::schema::network_capnp::network::GetInterfacesResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        fill(&responses::interfaces_msg(), results);
        std::future::ready(Ok(()))
    }

    fn get_status(
        self: Rc<Self>,
        _params: smart_protocol::schema::network_capnp::network::GetStatusParams,
        results: smart_protocol::schema::network_capnp::network::GetStatusResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        fill(&responses::status_msg(), results);
        std::future::ready(Ok(()))
    }

    fn get_counters(
        self: Rc<Self>,
        _params: smart_protocol::schema::network_capnp::network::GetCountersParams,
        results: smart_protocol::schema::network_capnp::network::GetCountersResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        fill(&responses::counters_msg(), results);
        std::future::ready(Ok(()))
    }

    fn list_known_wifi_networks(
        self: Rc<Self>,
        _params: smart_protocol::schema::network_capnp::network::ListKnownWifiNetworksParams,
        results: smart_protocol::schema::network_capnp::network::ListKnownWifiNetworksResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        fill(&responses::known_wifi_msg(), results);
        std::future::ready(Ok(()))
    }

    fn is_networking_enabled(
        self: Rc<Self>,
        _params: smart_protocol::schema::network_capnp::network::IsNetworkingEnabledParams,
        results: smart_protocol::schema::network_capnp::network::IsNetworkingEnabledResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        fill(&responses::networking_enabled_msg(true), results);
        std::future::ready(Ok(()))
    }

    fn set_networking(
        self: Rc<Self>,
        _params: smart_protocol::schema::network_capnp::network::SetNetworkingParams,
        results: smart_protocol::schema::network_capnp::network::SetNetworkingResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        if !self.cfg.state.control {
            return std::future::ready(Err(denied()));
        }
        fill(&responses::void_ok_msg(), results);
        std::future::ready(Ok(()))
    }

    fn subscribe_status(
        self: Rc<Self>,
        _params: smart_protocol::schema::network_capnp::network::SubscribeStatusParams,
        mut results: smart_protocol::schema::network_capnp::network::SubscribeStatusResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        let subscription: smart_protocol::schema::network_capnp::status_subscription::Client =
            capnp_rpc::new_client(StatusSubscription {
                cfg: self.cfg.clone(),
            });
        results.get().set_subscription(subscription);
        std::future::ready(Ok(()))
    }
}

/// The status subscription: the contract's own `pull`/`cancel` capability.
#[cfg(feature = "schema-network")]
pub struct StatusSubscription {
    /// The host's configuration.
    cfg: ServeConfig,
}

#[cfg(feature = "schema-network")]
impl smart_protocol::schema::network_capnp::status_subscription::Server for StatusSubscription {
    fn pull(
        self: Rc<Self>,
        _params: smart_protocol::schema::network_capnp::status_subscription::PullParams,
        results: smart_protocol::schema::network_capnp::status_subscription::PullResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        let _ = &self.cfg;
        fill(&responses::status_msg(), results);
        std::future::ready(Ok(()))
    }

    fn cancel(
        self: Rc<Self>,
        _params: smart_protocol::schema::network_capnp::status_subscription::CancelParams,
        results: smart_protocol::schema::network_capnp::status_subscription::CancelResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        let _ = &self.cfg;
        fill(&responses::void_ok_msg(), results);
        std::future::ready(Ok(()))
    }
}

// ── the discovery family ───────────────────────────────────────────────────

/// The discovery family: how a client learns of the provider without knowing
/// it.
#[cfg(feature = "schema-discovery")]
pub struct DiscoveryServer {
    /// The host's configuration.
    cfg: ServeConfig,
}

#[cfg(feature = "schema-discovery")]
impl DiscoveryServer {
    /// A server that publishes the host's own descriptor.
    pub fn new(cfg: ServeConfig) -> Self {
        Self { cfg }
    }
}

#[cfg(feature = "schema-discovery")]
impl smart_protocol::schema::discovery_capnp::discovery::Server for DiscoveryServer {
    fn lookup(
        self: Rc<Self>,
        params: smart_protocol::schema::discovery_capnp::discovery::LookupParams,
        results: smart_protocol::schema::discovery_capnp::discovery::LookupResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        let asked = params
            .get()
            .ok()
            .and_then(|params| params.get_filter().ok())
            .map(|filter| {
                filter
                    .get_name()
                    .ok()
                    .and_then(|text| text.to_str().ok())
                    .unwrap_or("")
                    .to_string()
            })
            .unwrap_or_default();
        let service = self.cfg.config.service_name.clone();
        let carrier = self.cfg.carrier.clone();
        let address = self.cfg.address.clone();
        fill(
            &responses::discovery_lookup_msg(
                &asked,
                &service,
                &carrier,
                &address,
                crate::fixture::CALL_MODEL,
            ),
            results,
        );
        std::future::ready(Ok(()))
    }

    fn resolve(
        self: Rc<Self>,
        params: smart_protocol::schema::discovery_capnp::discovery::ResolveParams,
        results: smart_protocol::schema::discovery_capnp::discovery::ResolveResults,
    ) -> impl std::future::Future<Output = Result<(), capnp::Error>> + 'static {
        self.cfg.state.requests.fetch_add(1, Ordering::SeqCst);
        let asked = params
            .get()
            .ok()
            .map(|params| {
                params
                    .get_name()
                    .ok()
                    .and_then(|text| text.to_str().ok())
                    .unwrap_or("")
                    .to_string()
            })
            .unwrap_or_default();
        let service = self.cfg.config.service_name.clone();
        let carrier = self.cfg.carrier.clone();
        let address = self.cfg.address.clone();
        fill(
            &responses::discovery_resolve_msg(
                &asked,
                &service,
                &carrier,
                &address,
                crate::fixture::CALL_MODEL,
            ),
            results,
        );
        std::future::ready(Ok(()))
    }
}
