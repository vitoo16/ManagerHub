//! Offline Ed25519 Commercial License Keygen & Verifier CLI (`mh-keygen`).
//!
//! Operator-only build/fulfillment tool (never bundled inside the end-user NSIS installer).
//! Generates RFC 8032 Ed25519 PKCS#8 keypairs, signs `MHPRO-…` tokens matching
//! `managerhub_domain::licensing::LICENSE_SCHEMA_V1`, and verifies tokens offline.

use managerhub_domain::licensing::{
    ACTIVE_PUBLIC_KEY, LICENSE_SCHEMA_V1, LicensePayload, LicenseStatus, LicenseTier,
    b64url_encode, format_license_token, parse_pubkey_hex, verify_license_token,
};
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs, path::PathBuf, process};

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn from_hex(raw: &str) -> Result<Vec<u8>, String> {
    let clean: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.is_empty() || !clean.len().is_multiple_of(2) {
        return Err("Hex input must have an even non-zero length.".into());
    }
    let mut out = Vec::with_capacity(clean.len() / 2);
    for chunk in clean.as_bytes().as_chunks::<2>().0 {
        let pair = std::str::from_utf8(chunk).map_err(|e| e.to_string())?;
        let byte = u8::from_str_radix(pair, 16).map_err(|e| format!("Invalid hex: {e}"))?;
        out.push(byte);
    }
    Ok(out)
}

fn generate_keypair_pkcs8() -> Result<(Vec<u8>, [u8; 32]), String> {
    let rng = SystemRandom::new();
    let doc = Ed25519KeyPair::generate_pkcs8(&rng)
        .map_err(|_| "Failed to generate Ed25519 PKCS#8 keypair".to_owned())?;
    let pair = Ed25519KeyPair::from_pkcs8(doc.as_ref())
        .map_err(|_| "Failed to parse generated PKCS#8 document".to_owned())?;
    let pub_bytes: [u8; 32] = pair
        .public_key()
        .as_ref()
        .try_into()
        .map_err(|_| "Unexpected Ed25519 public key length".to_owned())?;
    Ok((doc.as_ref().to_vec(), pub_bytes))
}

fn sign_license(pkcs8: &[u8], payload: &LicensePayload) -> Result<(String, [u8; 32]), String> {
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8)
        .map_err(|_| "Invalid Ed25519 PKCS#8 private key".to_owned())?;
    let pub_bytes: [u8; 32] = pair
        .public_key()
        .as_ref()
        .try_into()
        .map_err(|_| "Unexpected Ed25519 public key length".to_owned())?;
    let payload_json =
        serde_json::to_vec(payload).map_err(|e| format!("Serialize payload failed: {e}"))?;
    let payload_b64 = b64url_encode(&payload_json);
    let sig = pair.sign(payload_b64.as_bytes());
    let token = format_license_token(&payload_json, sig.as_ref());
    // Self-check before returning
    match verify_license_token(&token, &pub_bytes, payload.issued_unix) {
        LicenseStatus::Active(_) => Ok((token, pub_bytes)),
        other => Err(format!("Self-verification failed: {other:?}")),
    }
}

fn usage() {
    eprintln!(
        "ManagerHub Offline Ed25519 License Tool (mh-keygen)\n\
         \n\
         Commands:\n\
           mh-keygen generate [--out <private-pkcs8.hex>]\n\
           mh-keygen sign --key <private-pkcs8.hex> --tier <pro|founder> --holder <NAME> --id <LIC-ID> [--days <N>]\n\
           mh-keygen verify --token <MHPRO-...> [--pubkey <64-hex>]"
    );
}

fn arg_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn run_cli(args: &[String]) -> Result<(), String> {
    let Some(cmd) = args.first().map(String::as_str) else {
        usage();
        return Err("Missing subcommand.".into());
    };
    let rest = &args[1..];
    match cmd {
        "generate" => {
            let (pkcs8, pubkey) = generate_keypair_pkcs8()?;
            let pub_hex = to_hex(&pubkey);
            let priv_hex = to_hex(&pkcs8);
            if let Some(out) = arg_value(rest, "--out") {
                let path = PathBuf::from(&out);
                if path.exists() {
                    return Err(format!(
                        "Refusing to overwrite existing key file: {}",
                        path.display()
                    ));
                }
                fs::write(&path, format!("{priv_hex}\n"))
                    .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
                println!("PRIVATE_KEY_FILE={}", path.display());
            } else {
                println!("PRIVATE_PKCS8_HEX={priv_hex}");
            }
            println!("MANAGERHUB_LICENSE_PUBKEY_HEX={pub_hex}");
            println!("# Keep PRIVATE key strictly offline; never commit to git.");
            Ok(())
        }
        "sign" => {
            let key_path = arg_value(rest, "--key").ok_or("Missing --key <private-pkcs8.hex>")?;
            let tier_raw = arg_value(rest, "--tier").ok_or("Missing --tier <pro|founder>")?;
            let holder = arg_value(rest, "--holder").ok_or("Missing --holder <NAME>")?;
            let id = arg_value(rest, "--id").ok_or("Missing --id <LIC-ID>")?;
            let tier = match tier_raw.to_ascii_lowercase().as_str() {
                "pro" => LicenseTier::Pro,
                "founder" => LicenseTier::Founder,
                other => {
                    return Err(format!(
                        "Unsupported tier '{other}'; expected pro or founder"
                    ));
                }
            };
            let issued = now_unix();
            let expires_unix = match arg_value(rest, "--days") {
                Some(raw) => {
                    let days: u64 = raw
                        .parse()
                        .map_err(|_| format!("Invalid --days value: {raw}"))?;
                    if days == 0 {
                        return Err("--days must be >= 1".into());
                    }
                    Some(issued.saturating_add(days.saturating_mul(86_400)))
                }
                None => None,
            };
            let key_hex = fs::read_to_string(&key_path)
                .map_err(|e| format!("Cannot read key file {key_path}: {e}"))?;
            let pkcs8 = from_hex(&key_hex)?;
            let payload = LicensePayload {
                schema: LICENSE_SCHEMA_V1.to_owned(),
                license_id: id,
                tier,
                holder,
                issued_unix: issued,
                expires_unix,
            };
            let (token, pubkey) = sign_license(&pkcs8, &payload)?;
            println!("LICENSE_TOKEN={token}");
            println!("PUBKEY_HEX={}", to_hex(&pubkey));
            Ok(())
        }
        "verify" => {
            let token = arg_value(rest, "--token").ok_or("Missing --token <MHPRO-...>")?;
            let pubkey = match arg_value(rest, "--pubkey") {
                Some(hex) => parse_pubkey_hex(&hex).ok_or("Invalid --pubkey (expected 64 hex)")?,
                None => ACTIVE_PUBLIC_KEY,
            };
            let status = verify_license_token(&token, &pubkey, now_unix());
            match status {
                LicenseStatus::Active(p) => {
                    println!(
                        "VALID: tier={:?} holder={} id={} issued={} expires={:?}",
                        p.tier, p.holder, p.license_id, p.issued_unix, p.expires_unix
                    );
                    Ok(())
                }
                LicenseStatus::Expired(p) => Err(format!(
                    "EXPIRED: holder={} id={} expired_at={:?}",
                    p.holder, p.license_id, p.expires_unix
                )),
                other => Err(format!("INVALID: {other:?}")),
            }
        }
        _ => {
            usage();
            Err(format!("Unknown subcommand: {cmd}"))
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Err(err) = run_cli(&args) {
        eprintln!("Error: {err}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keygen_sign_and_verify_roundtrip_pro_and_founder() {
        let (pkcs8, pubkey) = generate_keypair_pkcs8().expect("generate keypair");
        let payload = LicensePayload {
            schema: LICENSE_SCHEMA_V1.to_owned(),
            license_id: "MH-2026-0001".to_owned(),
            tier: LicenseTier::Founder,
            holder: "ManagerHub QA".to_owned(),
            issued_unix: 1_798_500_000,
            expires_unix: Some(1_830_036_000),
        };
        let (token, signed_pub) = sign_license(&pkcs8, &payload).expect("sign token");
        assert_eq!(signed_pub, pubkey);
        assert_eq!(
            verify_license_token(&token, &pubkey, 1_798_500_100),
            LicenseStatus::Active(payload.clone())
        );
        assert_eq!(
            verify_license_token(&token, &pubkey, 1_830_036_001),
            LicenseStatus::Expired(payload)
        );
        let tampered = format!("{token}x");
        assert!(matches!(
            verify_license_token(&tampered, &pubkey, 1_798_500_100),
            LicenseStatus::Invalid(_)
        ));
    }
}
