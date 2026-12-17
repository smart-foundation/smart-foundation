//! The honest availability model: what a provider may claim about a method,
//! and what it may NOT claim.
//!
//! # The law
//!
//! Every method a provider serves has an availability ROW:
//! `REAL`, `DEGRADED` or `UNAVAILABLE`. An unavailable method carries a
//! REASON CLASS — one of exactly four:
//!
//! | class | what it claims |
//! |---|---|
//! | `no-backend` | "we have not built it here" |
//! | `no-privilege` | "you may not do that" |
//! | `not-applicable` | "another provider owns this, here" |
//! | `disabled-by-policy` | "it is held back on purpose" |
//!
//! The distinction the foundation makes mechanical: **"we have not built it"
//! is `no-backend`, NEVER `not-applicable`.** `not-applicable` is a claim
//! about the WORLD — it names the provider that owns the method, and a
//! provider that cannot name one is admitting it simply did not build it.
//!
//! The wire form of a reason is the contract's own
//! `cli.capnp AvailabilityReason`; the mapping between the two vocabularies
//! is the foundation's convention and is declared here, once.

use smart_protocol::schema::cli_capnp;

/// How well a method works on this provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    /// The method works, fully.
    Real,
    /// The method works, but not fully (a subset, a slower path, a fallback).
    Degraded,
    /// The method cannot run here, and the reason says why.
    Unavailable,
}

impl Availability {
    /// The row's own token.
    pub fn token(self) -> &'static str {
        match self {
            Availability::Real => "REAL",
            Availability::Degraded => "DEGRADED",
            Availability::Unavailable => "UNAVAILABLE",
        }
    }
}

/// WHY a method is not fully available.
///
/// Exactly four classes. A fifth would be a private vocabulary; a provider
/// that needs one says so in the detail, not by inventing a class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReasonClass {
    /// "We have not built it here."
    NoBackend,
    /// "The caller does not hold the privilege."
    NoPrivilege,
    /// "Another provider owns this domain."
    NotApplicable,
    /// "It is held back on purpose."
    DisabledByPolicy,
}

impl ReasonClass {
    /// The class's own token.
    pub fn token(self) -> &'static str {
        match self {
            ReasonClass::NoBackend => "no-backend",
            ReasonClass::NoPrivilege => "no-privilege",
            ReasonClass::NotApplicable => "not-applicable",
            ReasonClass::DisabledByPolicy => "disabled-by-policy",
        }
    }

    /// The class's token, parsed back. `None` for a token the foundation does
    /// not declare — never a guess.
    pub fn from_token(token: &str) -> Option<Self> {
        Some(match token {
            "no-backend" => ReasonClass::NoBackend,
            "no-privilege" => ReasonClass::NoPrivilege,
            "not-applicable" => ReasonClass::NotApplicable,
            "disabled-by-policy" => ReasonClass::DisabledByPolicy,
            _ => return None,
        })
    }

    /// The contract's wire reason this class publishes
    /// (`cli.capnp AvailabilityReason`).
    ///
    /// The mapping is the foundation's convention, declared once so no two
    /// implementations spell it differently:
    ///
    /// * `no-backend` → `serviceUnavailable` (the backing service is not
    ///   registered or not healthy);
    /// * `no-privilege` → `capabilityDenied` (the caller lacks the
    ///   capability);
    /// * `not-applicable` → `unsupportedPlatform` (the command exists only
    ///   on another provider / platform);
    /// * `disabled-by-policy` → `disabledByPolicy` (held back by
    ///   configuration).
    pub fn wire_reason(self) -> WireReason {
        match self {
            ReasonClass::NoBackend => WireReason::ServiceUnavailable,
            ReasonClass::NoPrivilege => WireReason::CapabilityDenied,
            ReasonClass::NotApplicable => WireReason::UnsupportedPlatform,
            ReasonClass::DisabledByPolicy => WireReason::DisabledByPolicy,
        }
    }
}

/// The contract's own availability reason (`cli.capnp AvailabilityReason`),
/// as the suite sees it — a plain enum so a client in another language can
/// speak it without the generated bindings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireReason {
    /// The command is available.
    Available,
    /// The caller lacks the capability the routing service requires.
    CapabilityDenied,
    /// A required backing service is not registered or not healthy.
    ServiceUnavailable,
    /// The command exists only on this platform or architecture.
    UnsupportedPlatform,
    /// The registry has no answer.
    Unknown,
    /// Held back deliberately by configuration.
    DisabledByPolicy,
    /// A reason the contract does not name.
    Custom,
}

impl WireReason {
    /// The reason's own token.
    pub fn token(self) -> &'static str {
        match self {
            WireReason::Available => "available",
            WireReason::CapabilityDenied => "capabilityDenied",
            WireReason::ServiceUnavailable => "serviceUnavailable",
            WireReason::UnsupportedPlatform => "unsupportedPlatform",
            WireReason::Unknown => "unknown",
            WireReason::DisabledByPolicy => "disabledByPolicy",
            WireReason::Custom => "custom",
        }
    }

    /// The reason's token, parsed back.
    pub fn from_token(token: &str) -> Option<Self> {
        Some(match token {
            "available" => WireReason::Available,
            "capabilityDenied" => WireReason::CapabilityDenied,
            "serviceUnavailable" => WireReason::ServiceUnavailable,
            "unsupportedPlatform" => WireReason::UnsupportedPlatform,
            "unknown" => WireReason::Unknown,
            "disabledByPolicy" => WireReason::DisabledByPolicy,
            "custom" => WireReason::Custom,
            _ => return None,
        })
    }

    /// The contract's generated enum, for the wire.
    pub fn to_contract(self) -> cli_capnp::AvailabilityReason {
        match self {
            WireReason::Available => cli_capnp::AvailabilityReason::Available,
            WireReason::CapabilityDenied => cli_capnp::AvailabilityReason::CapabilityDenied,
            WireReason::ServiceUnavailable => cli_capnp::AvailabilityReason::ServiceUnavailable,
            WireReason::UnsupportedPlatform => cli_capnp::AvailabilityReason::UnsupportedPlatform,
            WireReason::Unknown => cli_capnp::AvailabilityReason::Unknown,
            WireReason::DisabledByPolicy => cli_capnp::AvailabilityReason::DisabledByPolicy,
            WireReason::Custom => cli_capnp::AvailabilityReason::Custom,
        }
    }

    /// The contract's generated enum, read back.
    pub fn from_contract(reason: cli_capnp::AvailabilityReason) -> Self {
        match reason {
            cli_capnp::AvailabilityReason::Available => WireReason::Available,
            cli_capnp::AvailabilityReason::CapabilityDenied => WireReason::CapabilityDenied,
            cli_capnp::AvailabilityReason::ServiceUnavailable => WireReason::ServiceUnavailable,
            cli_capnp::AvailabilityReason::UnsupportedPlatform => WireReason::UnsupportedPlatform,
            cli_capnp::AvailabilityReason::Unknown => WireReason::Unknown,
            cli_capnp::AvailabilityReason::DisabledByPolicy => WireReason::DisabledByPolicy,
            cli_capnp::AvailabilityReason::Custom => WireReason::Custom,
        }
    }
}

/// One method's availability row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MethodAvailability {
    /// The interface the method lives on ("Network").
    pub interface: String,
    /// The method ("getStatus").
    pub method: String,
    /// The ordinal the implementation serves it at, when it knows one.
    pub ordinal: Option<u16>,
    /// The row.
    pub availability: Availability,
    /// The reason class — required unless the row is `REAL`.
    pub reason: Option<ReasonClass>,
    /// The human detail: why, in the provider's own words.
    pub detail: String,
    /// The provider that owns this method — required exactly when the reason
    /// class is `not-applicable`.
    pub owner: Option<String>,
    /// The wire reason the implementation publishes, when it publishes one.
    pub wire_reason: Option<WireReason>,
}

impl MethodAvailability {
    /// A row that says the method works, fully.
    pub fn real(interface: &str, method: &str, ordinal: Option<u16>) -> Self {
        Self {
            interface: interface.to_string(),
            method: method.to_string(),
            ordinal,
            availability: Availability::Real,
            reason: None,
            detail: String::new(),
            owner: None,
            wire_reason: Some(WireReason::Available),
        }
    }

    /// A row that says the method works, but not fully.
    pub fn degraded(interface: &str, method: &str, ordinal: Option<u16>, detail: &str) -> Self {
        Self {
            interface: interface.to_string(),
            method: method.to_string(),
            ordinal,
            availability: Availability::Degraded,
            reason: Some(ReasonClass::NoBackend),
            detail: detail.to_string(),
            owner: None,
            wire_reason: Some(WireReason::ServiceUnavailable),
        }
    }

    /// A row that says the method cannot run here, and why.
    pub fn unavailable(
        interface: &str,
        method: &str,
        ordinal: Option<u16>,
        reason: ReasonClass,
        detail: &str,
    ) -> Self {
        Self {
            interface: interface.to_string(),
            method: method.to_string(),
            ordinal,
            availability: Availability::Unavailable,
            reason: Some(reason),
            detail: detail.to_string(),
            owner: None,
            wire_reason: Some(reason.wire_reason()),
        }
    }

    /// The method's identity, as `Interface.method`.
    pub fn key(&self) -> String {
        format!("{}.{}", self.interface, self.method)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_reason_classes_round_trip() {
        for class in [
            ReasonClass::NoBackend,
            ReasonClass::NoPrivilege,
            ReasonClass::NotApplicable,
            ReasonClass::DisabledByPolicy,
        ] {
            assert_eq!(ReasonClass::from_token(class.token()), Some(class));
        }
        assert_eq!(ReasonClass::from_token("because"), None);
    }

    #[test]
    fn a_reason_class_maps_to_exactly_one_wire_reason() {
        assert_eq!(
            ReasonClass::NoBackend.wire_reason(),
            WireReason::ServiceUnavailable
        );
        assert_eq!(
            ReasonClass::NoPrivilege.wire_reason(),
            WireReason::CapabilityDenied
        );
        assert_eq!(
            ReasonClass::NotApplicable.wire_reason(),
            WireReason::UnsupportedPlatform
        );
        assert_eq!(
            ReasonClass::DisabledByPolicy.wire_reason(),
            WireReason::DisabledByPolicy
        );
    }
}
