# D3 follow-up — portable appearance settings (MH-27, 2026-12-08)

Continues the durable settings implementation in
[36](36-gpui-native-renderer.md) and the portable archive work in
[41](41-gpui-single-record-portable-backups.md).
Baseline: `a6e0b66680fab1c89cc86b032bf1b881afaa8522`.
Implementation/test tree: `a38e53bb91c3138cf60774efc5dccabc62bd7627`.

## Scope and interaction

- The native toolbar opens a compact, bilingual appearance panel even with
  no selected save. The effective defaults when the private record is
  absent are dark, English, glass on, matching the existing native shell.
- Explicit export uses the existing Browser/Tauri
  `managerhub.appearance-backup.v1` envelope and exact
  `managerhub.preferences.v1` nested record. The SHA-256 binds the compact
  UTF-8 nested JSON in its original property order; reordered valid
  Browser-generated objects remain interoperable.
- Import requires an explicitly chosen regular local JSON file, bounded to
  1024 bytes. Validate the exact envelope, hash, compact encoding, strict
  typed fields and duplicate/unknown-property rejection. This checksum
  detects content corruption, not author identity or authenticity.
- Show current and incoming theme, language and stored glass before any
  write. Cancel, close or a local settings change discards the review.
  Apply theme/language after a successful acknowledged restore only.
  Preserve the glass value without claiming GPUI renders glass blur.
- Bind confirmation to the fixed settings directory and the observed
  optional stored value. Confirm the frozen reviewed value, never reread
  the selected file. Reuse the existing lock/value CAS and atomic record
  persistence; reject a changed destination, malformed record or foreign
  review. A conflict asks for reload/review.
- Export uses the existing no-clobber bounded file transaction outside
  app-private storage. No original save writes, save decode, draft change,
  automatic Browser profile scans, network calls or new dependencies.
  Preserve other active native library/inspection views and draft previews.

## Verification

- Rust formatting/diff checks: pass.
- Linux all-target Clippy (domain, fm-save, save-session and desktop-native)
  and Windows MSVC target desktop-native all-target Clippy, with
  `-D warnings`: pass.
- Three new synthetic core cases cover absent storage, frozen review,
  explicit confirm, foreign/stale review, invalid stored record,
  size, checksum, reordered keys, UTF-8 BOM and incompatible shape
  including malformed typed records with valid recomputed hashes.
- One new native workspace integration case calls the actual existing
  TypeScript appearance codec in both directions. Export defaults without
  creating app-private storage, reject existing output, read a reordered
  Browser backup with no save open, remove the file after review, restore
  only on confirm, forbid export into private app data and reopen with
  persisted values. No private or real-save data in these synthetic cases.
- Full Rust regression: `cargo test -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session -p managerhub-desktop-native -- --test-threads=1`: 236 passed, 0 failed, 2 opt-in Release probes ignored. The four new cases were rerun successfully after final test-only corrections.
- `npm run lint && npm run check`: pass, including TypeScript, Web/node
  test suites, production build and existing bundle budgets.

## Limits

This closes the source-level portable appearance backup gap, not all of
MH-27 or D3. A physical Windows installed-app test is still needed for
native file pickers, layout, keyboard/focus, DPI, display updates and
startup/restart behavior. No new performance, Windows installer or
original-save writer certification is claimed. The Web/Tauri baseline
and existing safety gates remain intact.
