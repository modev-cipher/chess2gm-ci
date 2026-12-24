//! Versioned snapshot bytes: UTF-8 key order, exact safe integers, no normalization.
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fmt};

pub const SNAPSHOT_PREFIX: &[u8] = b"chess2gm.snapshot.v2\n";
pub const MAX_SNAPSHOT_BYTES: usize = 2_097_152;
const MAX_SAFE: u64 = 9_007_199_254_740_991;

struct Unique(Value);
impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct JsonVisitor;
        impl<'de> Visitor<'de> for JsonVisitor {
            type Value = Unique;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("bounded JSON with unique keys and exact safe integers")
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Unique, E> {
                Ok(Unique(Value::Null))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_string<E: de::Error>(self, v: String) -> Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Unique, E> {
                if v > MAX_SAFE {
                    return Err(E::custom("unsafe integer"));
                }
                Ok(Unique(v.into()))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Unique, E> {
                if v.unsigned_abs() > MAX_SAFE {
                    return Err(E::custom("unsafe integer"));
                }
                Ok(Unique(v.into()))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Unique, E> {
                if !v.is_finite() || v.fract() != 0.0 || v.abs() > MAX_SAFE as f64 {
                    return Err(E::custom("snapshot numbers must be safe integers"));
                }
                Ok(Unique((v as i64).into()))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Unique, A::Error> {
                let mut values = Vec::new();
                while let Some(v) = a.next_element::<Unique>()? {
                    values.push(v.0);
                }
                Ok(Unique(values.into()))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Unique, A::Error> {
                let mut keys = BTreeSet::new();
                let mut values = serde_json::Map::new();
                while let Some(key) = a.next_key::<String>()? {
                    if matches!(key.as_str(), "__proto__" | "prototype" | "constructor") {
                        return Err(de::Error::custom("reserved JSON key"));
                    }
                    if !keys.insert(key.clone()) {
                        return Err(de::Error::custom("duplicate JSON key"));
                    }
                    values.insert(key, a.next_value::<Unique>()?.0);
                }
                Ok(Unique(values.into()))
            }
        }
        deserializer.deserialize_any(JsonVisitor)
    }
}

pub fn snapshot_bytes(input: &str) -> Result<(Value, Vec<u8>, String), String> {
    let (value, bytes) = canonical_bytes(input)?;
    let digest = canonical_sha256(SNAPSHOT_PREFIX, &bytes);
    Ok((value, bytes, digest))
}

pub(super) fn canonical_bytes(input: &str) -> Result<(Value, Vec<u8>), String> {
    if input.len() > MAX_SNAPSHOT_BYTES {
        return Err("SNAPSHOT_INPUT_LIMIT".into());
    }
    let value = serde_json::from_str::<Unique>(input)
        .map_err(|_| "INVALID_SNAPSHOT_JSON")?
        .0;
    if !value.is_object() {
        return Err("Snapshot must be an object".into());
    }
    let bytes = serde_json::to_vec(&value).map_err(|_| "INVALID_SNAPSHOT_JSON")?;
    if bytes.len() > MAX_SNAPSHOT_BYTES {
        return Err("SNAPSHOT_INPUT_LIMIT".into());
    }
    Ok((value, bytes))
}

pub(super) fn canonical_sha256(prefix: &[u8], bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(prefix);
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_bytes_ignore_object_order_but_preserve_values() {
        let a = snapshot_bytes(r#"{"z":1,"a":{"𝄞":2,"":3},"raw":"é"}"#).unwrap();
        let b = snapshot_bytes(r#"{"raw":"é","a":{"":3,"𝄞":2},"z":1.0}"#).unwrap();
        assert_eq!(a.1, b.1);
        assert_eq!(a.2, b.2);
        assert_ne!(
            a.2,
            snapshot_bytes(r#"{"z":2,"a":{"𝄞":2,"":3},"raw":"é"}"#)
                .unwrap()
                .2
        );
        for input in [
            r#"{"a":1,"a":2}"#,
            r#"{"a":9007199254740992}"#,
            r#"{"a":0.5}"#,
            r#"{"a":{"x":1,"\u0078":2}}"#,
        ] {
            assert!(snapshot_bytes(input).is_err(), "{input}");
        }
    }
    #[test]
    fn canonical_output_cannot_expand_past_the_snapshot_limit() {
        let input = format!("{{\"numbers\":[{}]}}", vec!["1e15"; 140_000].join(","));
        assert!(input.len() < MAX_SNAPSHOT_BYTES);
        assert!(snapshot_bytes(&input).is_err());
    }
}
