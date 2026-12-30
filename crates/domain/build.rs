//! Compile-time Ed25519 commercial license public key injection.
//!
//! - When `MANAGERHUB_LICENSE_PUBKEY_HEX` (64 hex chars = 32 bytes) is supplied at build time,
//!   embeds that exact production public key without storing private keys or changing source files.
//! - When omitted, falls back to `DEFAULT_PUBLIC_KEY` (`CUSTOM_PUBLIC_KEY_CONFIGURED = false`).

use std::{env, fs, path::PathBuf};

fn parse_hex_32(hex: &str) -> Result<[u8; 32], String> {
    let trimmed = hex.trim();
    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!(
            "MANAGERHUB_LICENSE_PUBKEY_HEX must be exactly 64 hex characters (got length {})",
            trimmed.len()
        ));
    }
    let mut out = [0u8; 32];
    for (i, chunk) in trimmed.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let pair = std::str::from_utf8(chunk).map_err(|e| e.to_string())?;
        out[i] = u8::from_str_radix(pair, 16).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

fn main() {
    println!("cargo:rerun-if-env-changed=MANAGERHUB_LICENSE_PUBKEY_HEX");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR set by Cargo"));
    let dest = out_dir.join("license_pubkey.rs");

    let code = match env::var("MANAGERHUB_LICENSE_PUBKEY_HEX") {
        Ok(raw) if !raw.trim().is_empty() => {
            let bytes = parse_hex_32(&raw).expect("valid MANAGERHUB_LICENSE_PUBKEY_HEX");
            let formatted: Vec<String> = bytes.iter().map(|b| format!("0x{b:02x}")).collect();
            format!(
                "/// Compile-time injected production Ed25519 public key.\n\
                 pub const ACTIVE_PUBLIC_KEY: [u8; 32] = [{}];\n\
                 /// True because `MANAGERHUB_LICENSE_PUBKEY_HEX` was provided at build time.\n\
                 pub const CUSTOM_PUBLIC_KEY_CONFIGURED: bool = true;\n",
                formatted.join(", ")
            )
        }
        _ => "/// Active Ed25519 public key (default fallback; set `MANAGERHUB_LICENSE_PUBKEY_HEX` for retail builds).\n\
             pub const ACTIVE_PUBLIC_KEY: [u8; 32] = DEFAULT_PUBLIC_KEY;\n\
             /// False when built without `MANAGERHUB_LICENSE_PUBKEY_HEX`.\n\
             pub const CUSTOM_PUBLIC_KEY_CONFIGURED: bool = false;\n"
            .to_owned(),
    };
    fs::write(&dest, code).expect("write generated license_pubkey.rs");
}
