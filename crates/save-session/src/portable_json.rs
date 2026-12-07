//! Shared JSON validation for portable archives.
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Value};
use std::fmt;

/// Preserve ordinary JSON semantics but reject duplicate object keys, including
/// escaped-equivalent keys, before typed validation.
pub(crate) struct StrictValue(pub(crate) Value);
impl<'de> Deserialize<'de> for StrictValue {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = StrictValue;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("JSON without duplicate object keys")
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> Result<StrictValue, E> {
                Ok(StrictValue(v.into()))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<StrictValue, E> {
                Ok(StrictValue(v.into()))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<StrictValue, E> {
                Ok(StrictValue(v.into()))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<StrictValue, E> {
                Ok(StrictValue(v.into()))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<StrictValue, E> {
                Ok(StrictValue(v.into()))
            }
            fn visit_unit<E: de::Error>(self) -> Result<StrictValue, E> {
                Ok(StrictValue(Value::Null))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<StrictValue, A::Error> {
                let mut v = Vec::new();
                while let Some(StrictValue(item)) = a.next_element()? {
                    v.push(item);
                }
                Ok(StrictValue(Value::Array(v)))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<StrictValue, A::Error> {
                let mut v = Map::new();
                while let Some((k, StrictValue(item))) = a.next_entry()? {
                    if v.insert(k, item).is_some() {
                        return Err(de::Error::custom("duplicate key"));
                    }
                }
                Ok(StrictValue(Value::Object(v)))
            }
        }
        d.deserialize_any(V)
    }
}

/// The browser archive requires JSON.stringify-compatible compact bytes, not
/// a reserialized record. Typed validation handles structure, duplicate keys
/// and numeric ranges; here we reject noncanonical whitespace/escape spellings.
pub(crate) fn compact_record(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b' ' | b'\t' | b'\r' | b'\n' | b'-' => return false,
            b'0'..=b'9' => {
                while index < bytes.len() && bytes[index].is_ascii_digit() {
                    index += 1;
                }
                if matches!(bytes.get(index), Some(b'.' | b'e' | b'E')) {
                    return false;
                }
            }
            b'"' => {
                let start = index;
                let mut escaped = false;
                index += 1;
                while index < bytes.len() && bytes[index] != b'"' {
                    if bytes[index] == b'\\' {
                        escaped = true;
                        index += 1;
                    }
                    index += 1;
                }
                if index >= bytes.len() {
                    return false;
                }
                index += 1;
                if escaped {
                    let token = &raw[start..index];
                    if !serde_json::from_str::<String>(token)
                        .ok()
                        .and_then(|value| serde_json::to_string(&value).ok())
                        .is_some_and(|canonical| canonical == token)
                    {
                        return false;
                    }
                }
            }
            _ => index += 1,
        }
    }
    true
}
