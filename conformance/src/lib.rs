//! # smart-conformance — the conformance kit for the `smart-protocol` contract
//!
//! This crate is the Phase 2 deliverable of the foundation: the **proof that
//! the contract is enough**.
//!
//! It holds three things:
//!
//! 1. **the fixture host** ([`fixture`]) — a schema-only implementation of the
//!    contract. No platform code, no implementation crate, no backend behind
//!    it: every answer is a literal the contract's own shape dictates. It runs
//!    IN-PROCESS (over an in-memory byte pipe) and OVER A SOCKET (a unix
//!    socket, and the same service on a TCP port), so a client can be pointed
//!    at a provider with nothing installed;
//! 2. **the client suite** — the reusable assertions a client must pass;
//! 3. **the implementation suite** — the reusable obligations an
//!    implementation must meet.
//!
//! ## The law this crate makes mechanical (L1)
//!
//! **A client needs no implementation crate in its graph.** This crate's own
//! dependency graph holds the CONTRACT (`smart-protocol`), the capnp runtime
//! and the RPC runtime — never `smart-lib`, never `smart-lib-ng`, never
//! `smart-cli`. A client proves itself by CALLING the suite, never by being
//! linked into it. The same holds in the other direction: an implementation
//! proves itself by CALLING the implementation suite, and never links a
//! client.
//!
//! ## The two directions
//!
//! * A **new client** runs the client suite against the fixture host (or any
//!   conformant host). It adds a FILE; it never edits this crate.
//! * A **new implementation** runs the implementation suite against itself.
//!   It adds a FILE; it never edits this crate, and it never links a client.
//!
//! ## The fixture schema
//!
//! [`fixture`] also compiles `fixtures/fixture.capnp` — a schema deliberately
//! OUTSIDE the contract tree, which no client has compiled. The host serves
//! it and publishes its node tree, so a client can be shown addressing a
//! contract it has never seen: the registry names the method, the schema
//! publishes the ordinal, and the client calls it by identity.

#![deny(missing_docs)]

pub mod availability;
pub mod contract;
pub mod duplex;
pub mod dynamic;
pub mod fixture;
pub mod json;
pub mod rpc;
pub mod shape;
pub mod transport;
