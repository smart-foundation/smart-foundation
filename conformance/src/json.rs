//! A tiny STRUCTURAL JSON validator, plus the JSON writer primitives the
//! suite's renderers use.
//!
//! PORTED from `smart-cli-ng/tests/support/json.rs` (the validator) and
//! `smart-cli-ng/src/json.rs` (the writer primitives).
//!
//! Why test-local in the original: the crate's only dependency is the
//! contract, so the golden tests cannot pull in a JSON library. What the
//! suite needs is not a parser but a proof — "this line is one complete JSON
//! value" — and that is exactly what the validator checks. The writer
//! primitives write into a caller-owned `&mut String` and borrow the
//! contract's readers: no per-field heap allocation (the zero-cost law).

use std::fmt::Write as _;

/// Structural errors a line can have.
#[derive(Debug, PartialEq, Eq)]
pub enum JsonError {
    /// The line was empty.
    Empty,
    /// A string was never closed.
    UnterminatedString,
    /// The braces or brackets do not balance.
    Unbalanced {
        /// What went wrong.
        detail: &'static str,
    },
    /// Content followed the root value.
    Trailing,
}

impl core::fmt::Display for JsonError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            JsonError::Empty => write!(f, "empty"),
            JsonError::UnterminatedString => write!(f, "unterminated string"),
            JsonError::Unbalanced { detail } => write!(f, "{detail}"),
            JsonError::Trailing => write!(f, "trailing content after the root value"),
        }
    }
}

/// Validate that `text` is exactly one complete JSON value.
pub fn validate(text: &str) -> Result<(), JsonError> {
    let bytes: Vec<char> = text.trim().chars().collect();
    if bytes.is_empty() {
        return Err(JsonError::Empty);
    }
    let mut stack: Vec<char> = Vec::new();
    let mut in_string = false;
    let mut escaped = false;
    let mut index = 0usize;
    while index < bytes.len() {
        let ch = bytes[index];
        index += 1;
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' | '[' => stack.push(if ch == '{' { '}' } else { ']' }),
            '}' | ']' => match stack.pop() {
                Some(expected) if expected == ch => {}
                _ => return Err(JsonError::Unbalanced {
                    detail: "mismatched closer",
                }),
            },
            ' ' | '\t' | '\n' | '\r' => {}
            _ => {
                if stack.is_empty() {
                    while index < bytes.len()
                        && !matches!(bytes[index], ' ' | '\t' | '\n' | '\r')
                    {
                        index += 1;
                    }
                    if index != bytes.len() {
                        return Err(JsonError::Trailing);
                    }
                }
            }
        }
    }
    if in_string {
        return Err(JsonError::UnterminatedString);
    }
    if !stack.is_empty() {
        return Err(JsonError::Unbalanced {
            detail: "unclosed object or array",
        });
    }
    Ok(())
}

/// Write a bare key (suited for `key:`).
pub fn write_key(out: &mut String, key: &str) {
    write_str(out, key);
    out.push(':');
}

/// A JSON string literal with only quotes/backslash/control escaping.
pub fn write_str(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// The contract's error-code token for a code (`types.capnp`'s `ErrorCode`).
pub fn error_code(code: smart_protocol::schema::types_capnp::ErrorCode) -> &'static str {
    use smart_protocol::schema::types_capnp::ErrorCode as E;
    match code {
        E::NotFound => "notFound",
        E::PermissionDenied => "permissionDenied",
        E::Failed => "failed",
        E::Temporary => "temporary",
        E::Unavailable => "unavailable",
        E::LimitExceeded => "limitExceeded",
        E::OutOfMemory => "outOfMemory",
        E::InvalidArgument => "invalidArgument",
        E::Timeout => "timeout",
        E::Cancelled => "cancelled",
        E::AlreadyExists => "alreadyExists",
        E::NotSupported => "notSupported",
        E::Conflict => "conflict",
        E::Unknown => "unknown",
        E::HardwareFault => "hardwareFault",
        E::DriverError => "driverError",
        E::ProtocolViolation => "protocolViolation",
        E::BusError => "busError",
        E::ThermalThrottling => "thermalThrottling",
        E::PowerStateFailure => "powerStateFailure",
    }
}

/// The JSON `error` object the failure laws print (the contract `T.Error`
/// shape: `{"kind","code","message"}`).
pub fn write_error(out: &mut String, code: smart_protocol::schema::types_capnp::ErrorCode, message: &str) {
    out.push('{');
    write_key(out, "kind");
    write_str(out, error_code(code));
    out.push(',');
    write_key(out, "code");
    write_str(out, error_code(code));
    out.push(',');
    write_key(out, "message");
    write_str(out, message);
    out.push('}');
}

/// The JSON `error` result the failure laws print: the whole answer is one
/// object carrying the contract `T.Error` shape under `error`.
pub fn error_object(
    out: &mut String,
    code: smart_protocol::schema::types_capnp::ErrorCode,
    message: &str,
) {
    out.push('{');
    write_key(out, "error");
    write_error(out, code, message);
    out.push('}');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_complete_object_validates() {
        assert_eq!(validate("{\"a\":1,\"b\":[1,2,{\"c\":true}]}"), Ok(()));
        assert_eq!(validate("{}"), Ok(()));
        assert_eq!(validate("[]"), Ok(()));
        assert_eq!(validate("42"), Ok(()));
        assert_eq!(validate("\"text\""), Ok(()));
        assert_eq!(validate("null"), Ok(()));
    }

    #[test]
    fn a_fragment_does_not() {
        assert_eq!(
            validate("{\"a\":1"),
            Err(JsonError::Unbalanced {
                detail: "unclosed object or array"
            })
        );
        assert_eq!(
            validate("{\"a\":1}}"),
            Err(JsonError::Unbalanced {
                detail: "mismatched closer"
            })
        );
        assert_eq!(validate("{\"a\":\"unterminated"), Err(JsonError::UnterminatedString));
        assert_eq!(validate(""), Err(JsonError::Empty));
        assert_eq!(validate("{\"a\":\"{\"}"), Ok(()));
    }
}
