//! Shared streaming check for the compact JSON bytes used by portable archives.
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
