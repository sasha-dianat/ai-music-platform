use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use sha2::{Digest, Sha256};
use thiserror::Error;
use unicode_normalization::UnicodeNormalization;

use crate::scalar::Sha256Digest;

pub const PROJECT_TREE_DOMAIN_V1: &[u8] = b"amp-project-tree\0v1\0";
pub const COMMAND_DOMAIN_V1: &[u8] = b"amp-command\0v1\0";
pub const EXPORT_SPEC_DOMAIN_V1: &[u8] = b"amp-export-spec\0v1\0";

#[derive(Debug, Error)]
pub enum CanonicalError {
    #[error("value cannot be represented as canonical JSON: {0}")]
    Serialize(#[from] serde_json::Error),
    #[error("floating-point numbers are forbidden in canonical schema v1")]
    FloatingPoint,
    #[error("object contains keys that collide after NFC normalization")]
    DuplicateNormalizedKey,
    #[error("input is valid JSON but not canonical schema-v1 bytes")]
    NonCanonicalInput,
}

/// Decodes only byte-for-byte canonical schema-v1 JSON.
///
/// The re-encoding equality check rejects whitespace, alternate key order, unknown ignored fields,
/// non-NFC text, and alternate scalar spellings even when a permissive Serde type could read them.
///
/// # Errors
///
/// Returns an error when decoding fails or the typed value does not re-encode to the exact input.
pub fn decode_canonical<T>(bytes: &[u8]) -> Result<T, CanonicalError>
where
    T: DeserializeOwned + Serialize,
{
    let value: T = serde_json::from_slice(bytes)?;
    if canonical_json(&value)? != bytes {
        return Err(CanonicalError::NonCanonicalInput);
    }
    Ok(value)
}

/// Encodes a serializable value using the restricted canonical JSON v1 grammar.
///
/// # Errors
///
/// Returns an error when Serde cannot represent the value, a floating-point number is present,
/// or object keys collide after NFC normalization.
pub fn canonical_json<T: Serialize>(value: &T) -> Result<Vec<u8>, CanonicalError> {
    let value = serde_json::to_value(value)?;
    let mut output = Vec::new();
    write_value(&value, &mut output)?;
    Ok(output)
}

/// Hashes a canonical value after an explicit domain-separation prefix.
///
/// # Errors
///
/// Returns the same errors as [`canonical_json`].
pub fn hash_canonical<T: Serialize>(
    domain: &[u8],
    value: &T,
) -> Result<Sha256Digest, CanonicalError> {
    let bytes = canonical_json(value)?;
    let mut hasher = Sha256::new();
    hasher.update(domain);
    hasher.update(bytes);
    Ok(Sha256Digest::from_array(hasher.finalize().into()))
}

fn write_value(value: &Value, output: &mut Vec<u8>) -> Result<(), CanonicalError> {
    match value {
        Value::Null => output.extend_from_slice(b"null"),
        Value::Bool(true) => output.extend_from_slice(b"true"),
        Value::Bool(false) => output.extend_from_slice(b"false"),
        Value::Number(number) => {
            if let Some(value) = number.as_i64() {
                output.extend_from_slice(value.to_string().as_bytes());
            } else if let Some(value) = number.as_u64() {
                output.extend_from_slice(value.to_string().as_bytes());
            } else {
                return Err(CanonicalError::FloatingPoint);
            }
        }
        Value::String(value) => {
            let normalized: String = value.nfc().collect();
            output.extend_from_slice(serde_json::to_string(&normalized)?.as_bytes());
        }
        Value::Array(values) => {
            output.push(b'[');
            for (index, value) in values.iter().enumerate() {
                if index != 0 {
                    output.push(b',');
                }
                write_value(value, output)?;
            }
            output.push(b']');
        }
        Value::Object(values) => {
            let mut normalized = values
                .iter()
                .map(|(key, value)| (key.nfc().collect::<String>(), value))
                .collect::<Vec<_>>();
            normalized.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
            if normalized.windows(2).any(|pair| pair[0].0 == pair[1].0) {
                return Err(CanonicalError::DuplicateNormalizedKey);
            }

            output.push(b'{');
            for (index, (key, value)) in normalized.into_iter().enumerate() {
                if index != 0 {
                    output.push(b',');
                }
                output.extend_from_slice(serde_json::to_string(&key)?.as_bytes());
                output.push(b':');
                write_value(value, output)?;
            }
            output.push(b'}');
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde::Serialize;

    use super::{CanonicalError, canonical_json, decode_canonical};

    #[derive(Serialize)]
    struct Fixture {
        zulu: u32,
        alpha: BTreeMap<String, String>,
    }

    #[test]
    fn writes_sorted_nfc_canonical_json() {
        let fixture = Fixture {
            zulu: 7,
            alpha: BTreeMap::from([("z".into(), "e\u{301}".into()), ("a".into(), "ok".into())]),
        };
        let bytes = canonical_json(&fixture).expect("fixture should serialize");
        assert_eq!(
            String::from_utf8(bytes).expect("JSON is UTF-8"),
            "{\"alpha\":{\"a\":\"ok\",\"z\":\"é\"},\"zulu\":7}"
        );
    }

    #[test]
    fn rejects_floating_point_numbers() {
        assert!(matches!(
            canonical_json(&serde_json::json!({"gain": 0.5})),
            Err(CanonicalError::FloatingPoint)
        ));
    }

    #[test]
    fn rejects_object_keys_that_collide_after_normalization() {
        let value = serde_json::json!({"é": 1, "e\u{301}": 2});
        assert!(matches!(
            canonical_json(&value),
            Err(CanonicalError::DuplicateNormalizedKey)
        ));
    }

    #[test]
    fn decoder_rejects_unknown_or_noncanonical_input() {
        #[derive(Debug, PartialEq, serde::Deserialize, Serialize)]
        struct StrictFixture {
            alpha: u32,
        }

        assert_eq!(
            decode_canonical::<StrictFixture>(br#"{"alpha":1}"#)
                .expect("canonical fixture should decode"),
            StrictFixture { alpha: 1 }
        );
        assert!(matches!(
            decode_canonical::<StrictFixture>(br#"{ "alpha": 1 }"#),
            Err(CanonicalError::NonCanonicalInput)
        ));
        assert!(matches!(
            decode_canonical::<StrictFixture>(br#"{"alpha":1,"ignored":2}"#),
            Err(CanonicalError::NonCanonicalInput)
        ));
    }
}
