//! The FIXTURE HOST — a schema-only implementation of the contract.
//!
//! This is the "provider with nothing installed" half of the foundation's
//! promise: a host that answers contract calls with honest, deterministic
//! data, written from the SCHEMA ALONE. There is no platform code here, no
//! implementation crate, no backend: every answer is a literal the contract's
//! own shape dictates.
//!
//! PORTED from `smart-cli-ng/tests/support/mock.rs` — the proof that was
//! trapped inside one repo — and from `smart-cli-ng/tests/fixtures/
//! fixture.capnp` — the schema deliberately outside the contract tree.
//!
//! # What it serves
//!
//! * `cli.capnp` — the command registry (`listCommands`, `listUnavailable`)
//!   and `execute` (the payload call: the payload rides a `T.DataHandle`);
//! * `abi.capnp` — the session handshake and the schema intersection;
//! * `capability.capnp` — the published authority surface;
//! * the FIXTURE schema's `Echo` — a schema no client has compiled, reached
//!   through the contract's own introspection;
//! * `network.capnp` (feature `schema-network`) — the family the shape
//!   agreement is asserted over;
//! * `discovery.capnp` (feature `schema-discovery`) — how a client learns of
//!   the provider without knowing it.
//!
//! # How a client reaches it
//!
//! * IN-PROCESS: [`FixtureHost::in_process`] returns a session in the same
//!   address space, over an in-memory byte pipe — no socket at all;
//! * OVER A UNIX SOCKET: [`FixtureHost::unix_path`] — the `fixture-host`
//!   binary binds one and serves until it is killed;
//! * OVER TCP: [`FixtureHost::tcp_address`] — the same service, the other
//!   carrier, so the transport-interchange proof has two carriers to
//!   compare.
//!
//! # The honesty
//!
//! The host refuses what it must refuse and says why: a mutating verb on a
//! read-only class is `permissionDenied`, a method it does not serve is
//! `notSupported`, a method it does not implement answers with the contract's
//! generic `failed`. It never fabricates a success.

use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;

use capnp::capability::FromClientHook;
use capnp::traits::HasTypeId;
use capnp_rpc::rpc_twoparty_capnp::Side;
use capnp_rpc::twoparty;
use capnp_rpc::RpcSystem;
use futures::executor::LocalPool;

use crate::availability::{ReasonClass, WireReason};
use crate::transport::{CallError, Connection, Endpoint};

pub mod responses;
pub mod servers;

/// The FIXTURE schema's generated bindings — the fixture host's own copy.
///
/// The module lives in `schema.rs` but is NAMED `fixture_capnp`, because
/// that is the path the generated code names in its own type references
/// (`crate::fixture::fixture_capnp::…`).
#[path = "schema.rs"]
pub mod fixture_capnp;

/// The fixture schema's generated bindings, under the name the servers use.
pub use fixture_capnp as fixture_schema;

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// The name the fixture host publishes itself under.
pub const SERVICE_NAME: &str = "fixture-host";

/// The CALL MODEL the fixture host speaks (the contract's own).
pub const CALL_MODEL: &str = "capnp";

/// One command the host publishes as NOT runnable, and why.
#[derive(Clone, Debug)]
pub struct UnavailableCommand {
    /// The command path the user types.
    pub path: String,
    /// The interface the command routes to.
    pub interface: &'static str,
    /// The method the command routes to.
    pub method: &'static str,
    /// The reason class (the foundation's four).
    pub reason: ReasonClass,
    /// The human detail.
    pub detail: String,
}

impl UnavailableCommand {
    /// A command that is unavailable because this host has no backend for it.
    pub fn no_backend(path: &str, interface: &'static str, method: &'static str, detail: &str) -> Self {
        Self {
            path: path.to_string(),
            interface,
            method,
            reason: ReasonClass::NoBackend,
            detail: detail.to_string(),
        }
    }
}

/// How the fixture host behaves.
#[derive(Clone, Debug)]
pub struct Config {
    /// Whether the host serves the mutating verbs (the capability class).
    pub control: bool,
    /// The commands the registry reports unavailable.
    pub unavailable: Vec<UnavailableCommand>,
    /// The name the host publishes itself under.
    pub service_name: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            control: false,
            unavailable: vec![UnavailableCommand::no_backend(
                "fixture broken",
                "Echo",
                "broken",
                "this host has no backend for `broken`",
            )],
            service_name: SERVICE_NAME.to_string(),
        }
    }
}

/// The state one fixture host holds: the calls it answered, and the
/// capability class it serves at.
pub struct State {
    /// How many calls this host answered.
    requests: AtomicUsize,
    /// Whether the mutating verbs are served.
    control: bool,
}

impl State {
    /// A fresh state.
    fn new(control: bool) -> Self {
        Self {
            requests: AtomicUsize::new(0),
            control,
        }
    }

    /// The calls this host answered.
    pub fn requests(&self) -> usize {
        self.requests.load(Ordering::SeqCst)
    }
}

/// The fixture host: a schema-only implementation of the contract.
pub struct FixtureHost {
    /// The unix socket it serves on.
    unix_path: PathBuf,
    /// The loopback address it serves on (the other carrier).
    tcp_address: SocketAddr,
    /// The shared state.
    state: Arc<State>,
    /// How the host behaves.
    config: Config,
}

impl FixtureHost {
    /// Start a fixture host: a unix socket and a TCP port, both served by the
    /// SAME implementation, so the interchange proof compares one
    /// implementation with itself over two carriers.
    pub fn start() -> io::Result<Self> {
        Self::start_with(Config::default())
    }

    /// Start a fixture host with a configuration.
    pub fn start_with(config: Config) -> io::Result<Self> {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "smart-conformance-fixture-{}-{unique}.sock",
            std::process::id()
        ));
        Self::start_at(&path, config)
    }

    /// Start a fixture host on a GIVEN unix socket path.
    ///
    /// The binary target uses this: the path it was asked for is the path it
    /// binds, so a client can be pointed at it without reading anything.
    pub fn start_at(path: &Path, config: Config) -> io::Result<Self> {
        let unix_path = path.to_path_buf();
        let _ = std::fs::remove_file(&unix_path);
        let listener = std::os::unix::net::UnixListener::bind(&unix_path)?;
        let tcp = std::net::TcpListener::bind("127.0.0.1:0")?;
        let tcp_address = tcp.local_addr()?;
        let state = Arc::new(State::new(config.control));

        let unix_cfg = ServeConfig {
            carrier: "unix".to_string(),
            address: unix_path.display().to_string(),
            state: Arc::clone(&state),
            config: config.clone(),
        };
        let tcp_cfg = ServeConfig {
            carrier: "tcp".to_string(),
            address: tcp_address.to_string(),
            state: Arc::clone(&state),
            config: config.clone(),
        };
        thread::spawn(move || accept_unix_loop(listener, unix_cfg));
        thread::spawn(move || accept_tcp_loop(tcp, tcp_cfg));

        Ok(Self {
            unix_path,
            tcp_address,
            state,
            config,
        })
    }

    /// The socket path a client points at.
    pub fn unix_path(&self) -> &Path {
        &self.unix_path
    }

    /// The loopback address the same host serves on.
    pub fn tcp_address(&self) -> SocketAddr {
        self.tcp_address
    }

    /// The calls this host answered.
    pub fn requests(&self) -> usize {
        self.state.requests()
    }

    /// How this host behaves.
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// The endpoints this host is reachable at.
    pub fn endpoints(&self) -> Vec<Endpoint> {
        vec![
            Endpoint::new("unix", &self.unix_path.display().to_string()),
            Endpoint::new("tcp", &self.tcp_address.to_string()),
        ]
    }

    /// A session to this host IN-PROCESS: same address space, no socket.
    ///
    /// The host's half of the connection is served on its own thread over an
    /// in-memory byte pipe, so the contract's call model is exercised
    /// exactly as it is over a socket.
    pub fn in_process(&self) -> io::Result<Connection> {
        let (server_end, client_end) = crate::duplex::pipe();
        let (server_reader, server_writer) = server_end.split();
        let cfg = ServeConfig {
            carrier: "memory".to_string(),
            address: "in-process".to_string(),
            state: Arc::clone(&self.state),
            config: self.config.clone(),
        };
        thread::spawn(move || {
            serve_conn(
                Box::new(server_reader),
                Box::new(server_writer),
                cfg,
            );
        });
        let (client_reader, client_writer) = client_end.split();
        Connection::connect_stream(Box::new(client_reader), Box::new(client_writer))
            .map_err(|e| io::Error::other(e.to_string()))
    }

    /// A session over the unix socket.
    pub fn connect_unix(&self) -> Result<Connection, CallError> {
        Connection::connect(&Endpoint::new("unix", &self.unix_path.display().to_string()))
    }

    /// A session over TCP.
    pub fn connect_tcp(&self) -> Result<Connection, CallError> {
        Connection::connect(&Endpoint::new("tcp", &self.tcp_address.to_string()))
    }
}

impl Drop for FixtureHost {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.unix_path);
    }
}

/// What one served connection needs to know.
///
/// It is PUBLIC because the servers are public: a host's configuration is
/// what a server is built from, and a server is what a caller may want to
/// mount on its own connection.
#[derive(Clone)]
pub struct ServeConfig {
    /// The carrier this connection arrived over ("unix", "tcp", "memory").
    pub carrier: String,
    /// The address this host is reachable at.
    pub address: String,
    /// The shared state.
    pub state: Arc<State>,
    /// How the host behaves.
    pub config: Config,
}

/// Accept unix connections and serve each on its own thread.
fn accept_unix_loop(listener: std::os::unix::net::UnixListener, cfg: ServeConfig) {
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let cfg = cfg.clone();
                thread::spawn(move || {
                    let Ok(reader) = stream.try_clone() else {
                        return;
                    };
                    serve_conn(Box::new(reader), Box::new(stream), cfg);
                });
            }
            Err(_) => break,
        }
    }
}

/// Accept TCP connections and serve each on its own thread.
fn accept_tcp_loop(listener: std::net::TcpListener, cfg: ServeConfig) {
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let cfg = cfg.clone();
                thread::spawn(move || {
                    let Ok(reader) = stream.try_clone() else {
                        return;
                    };
                    serve_conn(Box::new(reader), Box::new(stream), cfg);
                });
            }
            Err(_) => break,
        }
    }
}

/// Serve one connection: capnp RPC over the byte stream, with the contract's
/// own root capability (every interface this host serves).
pub(crate) fn serve_conn(
    reader: Box<dyn std::io::Read + Send>,
    writer: Box<dyn std::io::Write + Send>,
    cfg: ServeConfig,
) {
    let (reader, writer) = crate::rpc::PumpedStream::new(reader, writer).split();
    let network: Box<dyn capnp_rpc::VatNetwork<twoparty::VatId>> = Box::new(
        twoparty::VatNetwork::new(
            reader,
            writer,
            Side::Server,
            capnp::message::ReaderOptions::new(),
        ),
    );
    let system: RpcSystem<twoparty::VatId> = RpcSystem::new(network, Some(bootstrap(cfg)));
    let mut pool = LocalPool::new();
    let _ = pool.run_until(system);
}

/// The host's ROOT capability: every contract interface it serves.
///
/// A capnp RPC connection has exactly one bootstrap capability, and every
/// call on it carries the **interface id** the contract's generated code
/// assigned to the interface it means. So the bootstrap routes on the
/// interface id — and the *methods* are dispatched by each interface's
/// GENERATED `ServerDispatch`. There is no hand-written ordinal table here.
#[derive(Clone)]
struct InterfaceRouter {
    /// The routes, by interface id.
    routes: Rc<Vec<Route>>,
    /// The capability for an interface this host does not serve.
    broken: capnp::capability::Client,
}

/// One contract interface the host serves.
struct Route {
    /// The interface id the contract's generated code gave this interface.
    interface_id: u64,
    /// The hook that dispatches to the generated server for that interface.
    hook: Box<dyn capnp::private::capability::ClientHook>,
}

impl InterfaceRouter {
    /// The route for an interface id, if the host serves it.
    fn route(&self, interface_id: u64) -> Option<&Route> {
        self.routes.iter().find(|route| route.interface_id == interface_id)
    }
}

impl capnp::private::capability::ClientHook for InterfaceRouter {
    fn add_ref(&self) -> Box<dyn capnp::private::capability::ClientHook> {
        Box::new(self.clone())
    }

    fn new_call(
        &self,
        interface_id: u64,
        method_id: u16,
        size_hint: Option<capnp::MessageSize>,
    ) -> capnp::capability::Request<capnp::any_pointer::Owned, capnp::any_pointer::Owned> {
        match self.route(interface_id) {
            Some(route) => route.hook.new_call(interface_id, method_id, size_hint),
            None => self.broken.new_call(interface_id, method_id, size_hint),
        }
    }

    fn call(
        &self,
        interface_id: u64,
        method_id: u16,
        params: Box<dyn capnp::private::capability::ParamsHook>,
        results: Box<dyn capnp::private::capability::ResultsHook>,
    ) -> capnp::capability::Promise<(), capnp::Error> {
        match self.route(interface_id) {
            Some(route) => route.hook.call(interface_id, method_id, params, results),
            None => capnp::capability::Promise::err(capnp::Error::unimplemented(format!(
                "no contract interface with id {interface_id} is served on this connection"
            ))),
        }
    }

    fn get_brand(&self) -> usize {
        0
    }

    fn get_ptr(&self) -> usize {
        Rc::as_ptr(&self.routes) as *const u8 as usize
    }

    fn get_resolved(&self) -> Option<Box<dyn capnp::private::capability::ClientHook>> {
        None
    }

    fn when_more_resolved(
        &self,
    ) -> Option<capnp::capability::Promise<Box<dyn capnp::private::capability::ClientHook>, capnp::Error>>
    {
        None
    }

    fn when_resolved(&self) -> capnp::capability::Promise<(), capnp::Error> {
        capnp::capability::Promise::ok(())
    }
}

/// Build the host's router: every contract interface this build serves.
fn bootstrap(cfg: ServeConfig) -> capnp::capability::Client {
    let mut routes: Vec<Route> = Vec::new();

    {
        let client: smart_protocol::schema::cli_capnp::cli_service::Client =
            capnp_rpc::new_client(servers::CliServer::new(cfg.clone()));
        routes.push(Route {
            interface_id: smart_protocol::schema::cli_capnp::cli_service::Client::TYPE_ID,
            hook: client.into_client_hook(),
        });
    }
    {
        let client: smart_protocol::schema::abi_capnp::abi_service::Client =
            capnp_rpc::new_client(servers::AbiServer::new(cfg.clone()));
        routes.push(Route {
            interface_id: smart_protocol::schema::abi_capnp::abi_service::Client::TYPE_ID,
            hook: client.into_client_hook(),
        });
    }
    {
        let client: smart_protocol::schema::capability_capnp::capability_service::Client =
            capnp_rpc::new_client(servers::CapabilityServer::new(cfg.clone()));
        routes.push(Route {
            interface_id:
                smart_protocol::schema::capability_capnp::capability_service::Client::TYPE_ID,
            hook: client.into_client_hook(),
        });
    }
    {
        // The FIXTURE schema's interface: a schema no client has compiled.
        // The host serves it the way a real service serves its own contract,
        // and a client reaches it through the generic path.
        let client: fixture_schema::echo::Client =
            capnp_rpc::new_client(servers::EchoServer::new(cfg.clone()));
        routes.push(Route {
            interface_id: fixture_schema::echo::Client::TYPE_ID,
            hook: client.into_client_hook(),
        });
    }
    #[cfg(feature = "schema-network")]
    {
        let client: smart_protocol::schema::network_capnp::network::Client =
            capnp_rpc::new_client(servers::NetworkServer::new(cfg.clone()));
        routes.push(Route {
            interface_id: smart_protocol::schema::network_capnp::network::Client::TYPE_ID,
            hook: client.into_client_hook(),
        });
    }
    #[cfg(feature = "schema-discovery")]
    {
        let client: smart_protocol::schema::discovery_capnp::discovery::Client =
            capnp_rpc::new_client(servers::DiscoveryServer::new(cfg.clone()));
        routes.push(Route {
            interface_id: smart_protocol::schema::discovery_capnp::discovery::Client::TYPE_ID,
            hook: client.into_client_hook(),
        });
    }

    capnp::capability::Client::new(Box::new(InterfaceRouter {
        routes: Rc::new(routes),
        broken: capnp_rpc::new_broken_cap(capnp::Error::unimplemented(
            "no contract interface is served on this connection".to_string(),
        )),
    }))
}

/// The reason class a wire reason corresponds to (the foundation's mapping,
/// declared once in `availability.rs`).
pub fn reason_class_for(wire: WireReason) -> ReasonClass {
    match wire {
        WireReason::ServiceUnavailable => ReasonClass::NoBackend,
        WireReason::CapabilityDenied => ReasonClass::NoPrivilege,
        WireReason::UnsupportedPlatform => ReasonClass::NotApplicable,
        WireReason::DisabledByPolicy => ReasonClass::DisabledByPolicy,
        _ => ReasonClass::NoBackend,
    }
}
