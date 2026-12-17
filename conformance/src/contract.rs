//! The contract's own lookups: interface ids, method ordinals and declared
//! field names — all GENERATED, none written by hand.
//!
//! Two sources, in this order:
//!
//! 1. **the contract's generated table** (`smart_protocol::contract`) — the
//!    schema ids, the interface type ids, the method ordinals and the
//!    declared field names of every schema this build compiled;
//! 2. **the FIXTURE schema's node tree** — the schema a client may have
//!    never compiled. Its ordinals come from the tree the provider
//!    publishes, exactly as a client would read them.
//!
//! The rule the suite enforces: a method's ordinal is never a constant
//! written in a test. It is read from the schema that declares it.

use capnp::introspect::Introspect;

use crate::dynamic::SchemaTree;

/// The fixture schema's node tree: the bytes `capnp compile -o-` produces.
pub const FIXTURE_SCHEMA_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/fixture_schema.bin"));

/// The fixture schema's canonical id, read from its own source.
pub fn fixture_schema_id() -> u64 {
    const SOURCE: &str = include_str!("../fixtures/fixture.capnp");
    for line in SOURCE.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("@0x") {
            if let Some(end) = rest.find(';') {
                if let Ok(id) = u64::from_str_radix(&rest[..end], 16) {
                    return id;
                }
            }
        }
    }
    0
}

/// The fixture schema's node tree, decoded once.
pub fn fixture_tree() -> SchemaTree {
    SchemaTree::decode(FIXTURE_SCHEMA_BYTES).expect("the fixture node tree decodes")
}

/// The interface id of a contract interface, by name.
///
/// The contract's generated table first, then the fixture's node tree (the
/// schema a client may never have compiled).
pub fn interface_type_id(interface: &str) -> Option<u64> {
    if let Some(info) = smart_protocol::contract::interface_named(interface) {
        return Some(info.type_id);
    }
    fixture_tree().interface(interface).map(|i| i.type_id)
}

/// The ordinal of a method, as the schema that declares it says.
///
/// The contract's generated table first, then the fixture's node tree.
pub fn method_ordinal(interface: &str, method: &str) -> Option<u16> {
    if let Some(info) = smart_protocol::contract::interface_named(interface) {
        if let Some(id) = smart_protocol::contract::method_id(info.stem, info.name, method) {
            return Some(id);
        }
    }
    fixture_tree()
        .method(interface, method)
        .map(|method| method.id)
}

/// The declared field names of a contract struct, in the schema's order.
///
/// The names come from the schema itself (capnp's own reflection over the
/// generated bindings), so a rendered document can be checked against the
/// contract rather than against a hand-written list.
pub fn field_names<T: Introspect>() -> Vec<String> {
    let ty = T::introspect();
    let capnp::introspect::TypeVariant::Struct(raw) = ty.which() else {
        return Vec::new();
    };
    let schema = capnp::schema::StructSchema::new(raw);
    let Ok(fields) = schema.get_fields() else {
        return Vec::new();
    };
    fields
        .iter()
        .map(|field| {
            field
                .get_proto()
                .get_name()
                .ok()
                .and_then(|name| name.to_str().ok())
                .unwrap_or("")
                .to_string()
        })
        .collect()
}

/// The leaf names of a key-path list: `a.b[].c` → `c`.
///
/// The suite uses it to tie a rendered document to the contract: every leaf
/// a conformant client renders must be a field the contract declares.
pub fn leaf_names(paths: &[&str]) -> Vec<String> {
    paths
        .iter()
        .map(|path| {
            let last = path.rsplit('.').next().unwrap_or(path);
            last.replace("[]", "")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fixture_ordinals_come_from_the_tree() {
        assert_eq!(method_ordinal("Echo", "ping"), Some(0));
        assert_eq!(method_ordinal("Echo", "echo"), Some(1));
        assert_eq!(method_ordinal("Echo", "nope"), None);
    }

    #[test]
    fn the_contract_ordinals_come_from_the_generated_table() {
        assert_eq!(
            method_ordinal("AbiService", "handshake"),
            smart_protocol::contract::method_id("abi", "AbiService", "handshake")
        );
        assert!(interface_type_id("AbiService").is_some());
    }

    #[test]
    fn a_leaf_name_is_the_last_segment() {
        assert_eq!(
            leaf_names(&["commands[].commandPath", "total"]),
            vec!["commandPath".to_string(), "total".to_string()]
        );
    }
}
