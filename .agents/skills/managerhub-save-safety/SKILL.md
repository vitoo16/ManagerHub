---
name: managerhub-save-safety
description: Use when inspecting Football Manager .fm files, designing or implementing binary parsers, live process memory readers, snapshot ingestion, save compatibility, CA/PA field decoding, or any editing/write-back of Football Manager data. Strictly separates read-only research from certified write operations.
---

# ManagerHub Save & Live Write Safety

## Read first

Read [AGENTS.md](../../../AGENTS.md), [ADR 43 (Live Editor)](../../../docs/implementation/43-live-editor-architecture-adr.md), [ADR 25 (Desktop & File Safety)](../../../docs/implementation/25-rust-desktop-architecture-adr.md), [L0–L7 Acceptance](../../../docs/implementation/44-live-editor-acceptance.md), and [Feature Catalogue](../../../docs/product/01-full-feature-catalog.md) (MH-01/03/05). Treat all `.fm` files and live process memory as untrusted binary inputs.

## Offline `.fm` decode & file safety

1. User file selected with explicit consent; compute streaming SHA-256 of immutable original, record file size and Windows file identity.
2. Detect container family and exact edition/build with explicit confidence; no filename-based assumptions.
3. Parse in bounded native execution with limits on offsets, object counts, compression ratio, time, and memory (`unsafe_code = "forbid"`).
4. Record field coverage explicitly; distinguish `not-decoded`, `not-present`, `restricted`, and observed `0`.
5. Validate decoded IDs/values against synthetic fixtures and same-save game UI under the same build.
6. Produce normalized immutable snapshots with per-field source/version provenance, preserving unknown as `null`/`None`.
7. Test malformed, corrupt, truncated, and oversized fixtures; distinguish partial, unsupported, corrupt, and success in API and UI.

## Native write & Auto Match CA policy (STRICTLY DISABLED BY DEFAULT)

- **Native write disabled unless separately authorized**: Both offline direct-file write (D4/D5) and live in-memory Apply Changes (L5) remain **disabled in production** until exact build + entity class + field + operation certification and explicit owner authorization are recorded.
- **Auto Match CA disabled unless separately authorized**: Never enable implicit or automatic CA/PA adjustment or simulation-to-game mutation.
- **Offline direct-write gate (D4/D5)**: Separate read from writer privilege; require visible diff, range validation, explicit user consent, game-closed check, stale-base SHA verification, same-volume temp candidate, checksum/HMAC/reparse/semantic diff, versioned backup via Windows replacement API with journaled recovery, independent FM2013 load/readback, and fail-closed abort on any unexpected change. Never mutate the original `.fm` in place or while FM is running.
- **Live apply gate (ADR 43 / L5)**: Editor mode only; re-verify process/career generation, object UID/class, expected old raw value, checked region/writability, and safe game state immediately before any admitted operation; serialize transactions; verify exact byte count and independent same-game readback without reload; FM2013 itself persists via Save Game (never claim disk persistence from ManagerHub). Never derive live offsets from file offsets or expose raw pointers/arbitrary address writes to GPUI or domain crates.

## Never

Guess offsets; manufacture CA/PA; treat `0` as unknown; assume `fmf.`/`afe.` compatibility; commit private saves or raw memory dumps; upload user saves silently; bypass platform integrity checks; enable write flags from unit or mock-transport tests alone.

## Required artifacts

Fixture matrix, detection confidence, source hash, coverage report, error taxonomy, roundtrip/fault-injection tests (if writing), independent same-game verification receipts, and updated compatibility ledger.
