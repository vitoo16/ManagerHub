//! Offline-first RFC 8032 Ed25519 Commercial Licensing Framework for ManagerHub.
//!
//! Token format: `MHPRO-<base64url(payload_json)>.<base64url(ed25519_sig_64)>`
//!
//! - Verification is 100% offline with zero network calls and zero `unsafe` code.
//! - Default developer/QA builds keep [`COMMERCIAL_ENFORCEMENT`] `false` so every workflow
//!   stays unlocked while still verifying and displaying any entered license token truthfully.
//! - Retail builds compiled with `--features commercial-licensing` enforce `Pro`/`Founder`
//!   activation before committing live memory writes.

use ring::signature::{ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize};

/// Current supported license payload schema identifier.
pub const LICENSE_SCHEMA_V1: &str = "mh.lic.v1";

/// Prefix required on all ManagerHub commercial license keys.
pub const LICENSE_PREFIX: &str = "MHPRO-";

/// True only when compiled with `--features commercial-licensing`.
pub const COMMERCIAL_ENFORCEMENT: bool = cfg!(feature = "commercial-licensing");

/// Default ManagerHub fallback Ed25519 public key (32 bytes).
/// Production retail builds override this at compile time via `MANAGERHUB_LICENSE_PUBKEY_HEX`
/// (`crates/domain/build.rs`); the corresponding private signing key is held strictly offline.
pub const DEFAULT_PUBLIC_KEY: [u8; 32] = [
    0x7c, 0x3b, 0x91, 0x4e, 0x20, 0x8a, 0xd4, 0x55, 0x19, 0x62, 0xa8, 0xc3, 0x0f, 0xe7, 0x44, 0x9b,
    0x51, 0x2d, 0x86, 0xbe, 0x37, 0x70, 0xc9, 0x14, 0x6a, 0xfa, 0x22, 0x8d, 0x49, 0x05, 0xb3, 0x6e,
];

include!(concat!(env!("OUT_DIR"), "/license_pubkey.rs"));

/// Parses a 64-character hex string into a 32-byte Ed25519 public key.
#[must_use]
pub fn parse_pubkey_hex(hex: &str) -> Option<[u8; 32]> {
    let trimmed = hex.trim();
    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, chunk) in trimmed.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let pair = std::str::from_utf8(chunk).ok()?;
        out[i] = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(out)
}

/// License tier encoded inside a signed [`LicensePayload`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LicenseTier {
    #[default]
    Community,
    Pro,
    Founder,
}

impl LicenseTier {
    #[must_use]
    pub const fn unlocks_pro_writes(self) -> bool {
        matches!(self, Self::Pro | Self::Founder)
    }

    #[must_use]
    pub const fn label(self, vi: bool) -> &'static str {
        match (self, vi) {
            (Self::Community, false) => "Community (Read-Only)",
            (Self::Community, true) => "Community (Chỉ đọc)",
            (Self::Pro, false) => "Pro Editor",
            (Self::Pro, true) => "Pro Editor",
            (Self::Founder, false) => "Founder Edition",
            (Self::Founder, true) => "Bản Founder",
        }
    }
}

/// Signed JSON payload embedded in a ManagerHub offline license key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicensePayload {
    pub schema: String,
    pub license_id: String,
    pub tier: LicenseTier,
    pub holder: String,
    pub issued_unix: u64,
    #[serde(default)]
    pub expires_unix: Option<u64>,
}

/// Reason why a candidate license token failed offline verification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LicenseError {
    Empty,
    InvalidFormat,
    InvalidEncoding,
    InvalidSignature,
    UnsupportedSchema,
    InvalidPayload,
}

/// Verified offline state of the active license key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LicenseStatus {
    CommunityFree,
    Active(LicensePayload),
    Expired(LicensePayload),
    Invalid(LicenseError),
}

impl LicenseStatus {
    #[must_use]
    pub fn tier(&self) -> LicenseTier {
        match self {
            Self::Active(p) => p.tier,
            Self::CommunityFree | Self::Expired(_) | Self::Invalid(_) => LicenseTier::Community,
        }
    }

    #[must_use]
    pub fn payload(&self) -> Option<&LicensePayload> {
        match self {
            Self::Active(p) | Self::Expired(p) => Some(p),
            Self::CommunityFree | Self::Invalid(_) => None,
        }
    }
}

/// Returns whether live memory writes are permitted for `status` under `commercial_enforcement`.
#[must_use]
pub fn live_write_allowed(status: &LicenseStatus, commercial_enforcement: bool) -> bool {
    if !commercial_enforcement {
        return true;
    }
    matches!(status, LicenseStatus::Active(p) if p.tier.unlocks_pro_writes())
}

/// Verifies an optional saved license key against [`ACTIVE_PUBLIC_KEY`].
#[must_use]
pub fn verify_saved_license(token: Option<&str>, now_unix: u64) -> LicenseStatus {
    let Some(raw) = token.map(str::trim).filter(|s| !s.is_empty()) else {
        return LicenseStatus::CommunityFree;
    };
    verify_license_token(raw, &ACTIVE_PUBLIC_KEY, now_unix)
}

/// Verifies a signed ManagerHub offline license key using RFC 8032 Ed25519.
#[must_use]
pub fn verify_license_token(token: &str, public_key: &[u8; 32], now_unix: u64) -> LicenseStatus {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return LicenseStatus::Invalid(LicenseError::Empty);
    }
    let Some(rest) = trimmed.strip_prefix(LICENSE_PREFIX) else {
        return LicenseStatus::Invalid(LicenseError::InvalidFormat);
    };
    let Some((payload_b64, sig_b64)) = rest.split_once('.') else {
        return LicenseStatus::Invalid(LicenseError::InvalidFormat);
    };
    if payload_b64.is_empty() || sig_b64.is_empty() || sig_b64.contains('.') {
        return LicenseStatus::Invalid(LicenseError::InvalidFormat);
    }
    let Ok(sig_bytes) = b64url_decode(sig_b64) else {
        return LicenseStatus::Invalid(LicenseError::InvalidEncoding);
    };
    if sig_bytes.len() != 64 {
        return LicenseStatus::Invalid(LicenseError::InvalidSignature);
    }
    let verifier = UnparsedPublicKey::new(&ED25519, public_key);
    if verifier.verify(payload_b64.as_bytes(), &sig_bytes).is_err() {
        return LicenseStatus::Invalid(LicenseError::InvalidSignature);
    }
    let Ok(payload_bytes) = b64url_decode(payload_b64) else {
        return LicenseStatus::Invalid(LicenseError::InvalidEncoding);
    };
    let Ok(payload) = serde_json::from_slice::<LicensePayload>(&payload_bytes) else {
        return LicenseStatus::Invalid(LicenseError::InvalidPayload);
    };
    if payload.schema != LICENSE_SCHEMA_V1 {
        return LicenseStatus::Invalid(LicenseError::UnsupportedSchema);
    }
    if payload.license_id.trim().is_empty() || payload.holder.trim().is_empty() {
        return LicenseStatus::Invalid(LicenseError::InvalidPayload);
    }
    if payload.expires_unix.is_some_and(|exp| now_unix > exp) {
        return LicenseStatus::Expired(payload);
    }
    LicenseStatus::Active(payload)
}

/// Encodes payload JSON and a 64-byte Ed25519 signature into the canonical `MHPRO-…` string.
#[must_use]
pub fn format_license_token(payload_json: &[u8], signature_64: &[u8]) -> String {
    format!(
        "{LICENSE_PREFIX}{}.{}",
        b64url_encode(payload_json),
        b64url_encode(signature_64)
    )
}

/// Pure-Rust RFC 4648 URL-safe Base64 encoder (no padding).
#[must_use]
pub fn b64url_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let (chunks, rem) = input.as_chunks::<3>();
    for chunk in chunks {
        let n = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
        out.push(TABLE[(n & 0x3f) as usize] as char);
    }
    match rem {
        [a] => {
            let n = (*a as u32) << 16;
            out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        }
        [a, b] => {
            let n = ((*a as u32) << 16) | ((*b as u32) << 8);
            out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
            out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
        }
        _ => {}
    }
    out
}

/// Pure-Rust RFC 4648 URL-safe Base64 decoder (accepts unpadded input, rejects stray bits).
pub fn b64url_decode(input: &str) -> Result<Vec<u8>, LicenseError> {
    if input.len() % 4 == 1 {
        return Err(LicenseError::InvalidEncoding);
    }
    let mut out = Vec::with_capacity((input.len() / 4) * 3 + 2);
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let rem = bytes.len() - i;
        let decode_char = |c: u8| -> Result<u32, LicenseError> {
            match c {
                b'A'..=b'Z' => Ok((c - b'A') as u32),
                b'a'..=b'z' => Ok((c - b'a' + 26) as u32),
                b'0'..=b'9' => Ok((c - b'0' + 52) as u32),
                b'-' => Ok(62),
                b'_' => Ok(63),
                _ => Err(LicenseError::InvalidEncoding),
            }
        };
        if rem >= 4 {
            let a = decode_char(bytes[i])?;
            let b = decode_char(bytes[i + 1])?;
            let c = decode_char(bytes[i + 2])?;
            let d = decode_char(bytes[i + 3])?;
            let n = (a << 18) | (b << 12) | (c << 6) | d;
            out.push(((n >> 16) & 0xff) as u8);
            out.push(((n >> 8) & 0xff) as u8);
            out.push((n & 0xff) as u8);
            i += 4;
        } else if rem == 3 {
            let a = decode_char(bytes[i])?;
            let b = decode_char(bytes[i + 1])?;
            let c = decode_char(bytes[i + 2])?;
            if (c & 0x03) != 0 {
                return Err(LicenseError::InvalidEncoding);
            }
            let n = (a << 18) | (b << 12) | (c << 6);
            out.push(((n >> 16) & 0xff) as u8);
            out.push(((n >> 8) & 0xff) as u8);
            break;
        } else {
            let a = decode_char(bytes[i])?;
            let b = decode_char(bytes[i + 1])?;
            if (b & 0x0f) != 0 {
                return Err(LicenseError::InvalidEncoding);
            }
            let n = (a << 18) | (b << 12);
            out.push(((n >> 16) & 0xff) as u8);
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    fn test_keypair() -> (Ed25519KeyPair, [u8; 32]) {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let kp = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let pub_bytes: [u8; 32] = kp.public_key().as_ref().try_into().unwrap();
        (kp, pub_bytes)
    }

    fn sign_payload(kp: &Ed25519KeyPair, payload: &LicensePayload) -> String {
        let json = serde_json::to_vec(payload).unwrap();
        let payload_b64 = b64url_encode(&json);
        let sig = kp.sign(payload_b64.as_bytes());
        format_license_token(&json, sig.as_ref())
    }

    fn sample_payload(tier: LicenseTier, expires_unix: Option<u64>) -> LicensePayload {
        LicensePayload {
            schema: LICENSE_SCHEMA_V1.to_owned(),
            license_id: "MH-2026-0001".to_owned(),
            tier,
            holder: "ManagerHub Studio Owner".to_owned(),
            issued_unix: 1_700_000_000,
            expires_unix,
        }
    }

    #[test]
    fn valid_pro_and_founder_tokens_verify_offline() {
        let (kp, pub_key) = test_keypair();
        let pro = sample_payload(LicenseTier::Pro, Some(2_000_000_000));
        let token = sign_payload(&kp, &pro);
        let status = verify_license_token(&token, &pub_key, 1_800_000_000);
        assert_eq!(status, LicenseStatus::Active(pro));
        assert!(live_write_allowed(&status, true));
        assert!(live_write_allowed(&status, false));

        let founder = sample_payload(LicenseTier::Founder, None);
        let founder_token = sign_payload(&kp, &founder);
        let founder_status = verify_license_token(&founder_token, &pub_key, 3_000_000_000);
        assert_eq!(founder_status, LicenseStatus::Active(founder));
        assert!(live_write_allowed(&founder_status, true));
    }

    #[test]
    fn expired_tampered_and_wrong_key_tokens_are_rejected() {
        let (kp, pub_key) = test_keypair();
        let (_, other_pub) = test_keypair();

        // Expired token
        let exp_payload = sample_payload(LicenseTier::Pro, Some(1_750_000_000));
        let exp_token = sign_payload(&kp, &exp_payload);
        let exp_status = verify_license_token(&exp_token, &pub_key, 1_800_000_000);
        assert_eq!(exp_status, LicenseStatus::Expired(exp_payload));
        assert!(!live_write_allowed(&exp_status, true));
        assert!(live_write_allowed(&exp_status, false));

        // Wrong public key
        assert_eq!(
            verify_license_token(&exp_token, &other_pub, 1_700_000_001),
            LicenseStatus::Invalid(LicenseError::InvalidSignature)
        );

        // Tampered payload character
        let mut chars: Vec<char> = exp_token.chars().collect();
        let idx = LICENSE_PREFIX.len() + 4;
        chars[idx] = if chars[idx] == 'A' { 'B' } else { 'A' };
        let tampered: String = chars.into_iter().collect();
        assert_eq!(
            verify_license_token(&tampered, &pub_key, 1_700_000_001),
            LicenseStatus::Invalid(LicenseError::InvalidSignature)
        );

        // Empty / malformed
        assert_eq!(
            verify_license_token("", &pub_key, 1_700_000_001),
            LicenseStatus::Invalid(LicenseError::Empty)
        );
        assert_eq!(
            verify_license_token("NOT-A-KEY", &pub_key, 1_700_000_001),
            LicenseStatus::Invalid(LicenseError::InvalidFormat)
        );
        assert_eq!(
            verify_saved_license(None, 1_700_000_001),
            LicenseStatus::CommunityFree
        );
        assert!(!live_write_allowed(&LicenseStatus::CommunityFree, true));
        assert!(live_write_allowed(&LicenseStatus::CommunityFree, false));
    }

    #[test]
    fn b64url_roundtrips_all_padding_lengths() {
        for sample in [
            b"".as_slice(),
            b"a",
            b"ab",
            b"abc",
            b"abcd",
            b"\x00\xff\xfe\x80\x7f",
        ] {
            let encoded = b64url_encode(sample);
            let decoded = b64url_decode(&encoded).unwrap();
            assert_eq!(decoded, sample);
        }
    }

    #[test]
    fn parse_pubkey_hex_validates_length_and_hex() {
        let hex = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let bytes = parse_pubkey_hex(hex).expect("valid 64-hex key");
        assert_eq!(bytes[0], 0x01);
        assert_eq!(bytes[7], 0xef);
        assert!(parse_pubkey_hex("abcd").is_none());
        assert!(parse_pubkey_hex(&"z".repeat(64)).is_none());
    }
}
