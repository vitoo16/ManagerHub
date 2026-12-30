# ManagerHub Commercial Licensing, Code Signing & Release Playbook

This playbook documents the exact operator workflow for issuing offline Ed25519 commercial license keys, compiling a retail `--features commercial-licensing` binary, signing Windows binaries with Authenticode, and publishing a GitHub Release compatible with the in-app opt-in updater (`apps/desktop-native/src/ui/updater.rs`).

---

## 1. Generate the Production Ed25519 Keypair (One-Time, Offline Vault)

Never commit private keys to git. Store `managerhub-prod-ed25519.hex` on an encrypted offline drive or hardware vault:

```powershell
cargo run -p managerhub-domain --bin mh-keygen -- generate --out D:\SecureVault\managerhub-prod-ed25519.hex
```

Save the printed `MANAGERHUB_LICENSE_PUBKEY_HEX=<64-hex>` value — this is public and passed at build time.

## 2. Issue a Customer License Key (`MHPRO-…`)

```powershell
# Perpetual Founder Edition license
cargo run -p managerhub-domain --bin mh-keygen -- sign `
  --key D:\SecureVault\managerhub-prod-ed25519.hex `
  --tier founder --holder "Customer Name" --id "MH-2026-0001"

# 365-day Pro Editor license
cargo run -p managerhub-domain --bin mh-keygen -- sign `
  --key D:\SecureVault\managerhub-prod-ed25519.hex `
  --tier pro --holder "Customer Name" --id "MH-2026-0002" --days 365

# Verify offline
cargo run -p managerhub-domain --bin mh-keygen -- verify `
  --token "MHPRO-..." --pubkey "<64-hex>"
```

## 3. Build Retail Commercial Binary & Signed Windows NSIS Installer

Set the compile-time public key and (when your CA Authenticode cert is installed) the opt-in signing variables before running `scripts/gpui-stage-release.mjs`:

```powershell
$env:MANAGERHUB_LICENSE_PUBKEY_HEX = "<64-hex-public-key>"
$env:MANAGERHUB_COMMERCIAL_BUILD   = "1"              # enables --features commercial-licensing
$env:MAKENSIS                      = "D:\Temp\mh195-nsis\portable\makensis.exe"

# Optional Authenticode signing (CA-issued OV/EV cert in Windows Cert Store or PFX):
$env:MANAGERHUB_SIGN_THUMBPRINT    = "<40-hex-sha1-thumbprint>"
# OR:
# $env:MANAGERHUB_SIGN_PFX         = "D:\SecureVault\codesign.pfx"
# $env:MANAGERHUB_SIGN_PASSWORD    = "<pfx-password>"
$env:MANAGERHUB_TIMESTAMP_URL      = "http://timestamp.digicert.com"

$env:MANAGERHUB_QA_INSTALL         = "1"
node scripts/gpui-stage-release.mjs --smoke --installed-smoke
```

Without signing env vars, `gpui-stage-release.mjs` keeps builds explicitly labeled `LOCAL_UNSIGNED_NATIVE_CANDIDATE_ONLY` (`signed: false`) and never fakes or self-signs certificates.

## 4. Publish GitHub Release (Compatible with In-App Opt-In Updater)

`apps/desktop-native/src/ui/updater.rs` queries `https://api.github.com/repos/vitoo16/ManagerHub/releases/latest` only when the user clicks **Check for Updates**, compares SemVer against `CARGO_PKG_VERSION`, and parses any 64-character SHA-256 hex digest from the release notes:

```powershell
$setup = ".local-ci\gpui-releases\<staged-dir>\ManagerHub-Native-Setup.exe"
$sha256 = (Get-FileHash $setup -Algorithm SHA256).Hash.ToLowerInvariant()

gh release create v1.0.0 $setup `
  --title "ManagerHub v1.0.0 — Football Tactical & Live Studio" `
  --notes "ManagerHub Native Windows x64 installer.\n\nSHA-256: $sha256"
```
