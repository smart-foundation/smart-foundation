//! The FIXTURE schema's generated bindings — the fixture host's own copy.
//!
//! The schema is deliberately OUTSIDE the canonical contract tree: it exists
//! to prove that a client can call a schema it has NEVER compiled. The
//! fixture host compiles it for itself, the way a real service compiles its
//! own contract, and publishes its node tree so a client can address it
//! generically.
//!
//! The module is declared by `mod.rs` as `crate::fixture::fixture_capnp` (see
//! the `#[path]` attribute there), because that is the path the generated
//! code names in its own type references.

#![allow(missing_docs, dead_code, unused_imports, clippy::all)]

include!(concat!(env!("OUT_DIR"), "/fixture_capnp.rs"));
