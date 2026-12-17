---
name: managerhub-architecture
description: Use when designing, implementing, reviewing, or refactoring ManagerHub Rust crates, GPUI native presentation adapters, shared live/offline sessions, or module boundaries across MH-01..MH-27.
---

# ManagerHub Rust-First Architecture

## Canonical references

- [AGENTS.md](../../../AGENTS.md)
- [Live Editor ADR 43](../../../docs/implementation/43-live-editor-architecture-adr.md)
- [Rust Desktop ADR 25](../../../docs/implementation/25-rust-desktop-architecture-adr.md)
- [Migration & Feature Preservation Contract 26](../../../docs/implementation/26-rust-desktop-feature-preservation.md)
- [GPUI Native Renderer 36](../../../docs/implementation/36-gpui-native-renderer.md)

## Workspace layout and ownership

- `crates/fm-live`: FM2013 live process discovery, exact-build admission, bounded local process reads, and separately certified live operations.
- `crates/fm-save`: offline `.fm` container codec, reader, validation, and gated writer machinery.
- `crates/save-session`: unified source-aware session lifecycle (live vs offline/historical), identity/revision tracking, bounded queries, sparse draft transactions, and recovery.
- `crates/domain`: canonical football domain rules, role catalogue, optimizer, development scenarios, visibility/redaction, and edit contracts.
- `apps/desktop-native`: GPUI Kit (`=0.12.0`) Windows native renderer; thin presentation adapter over direct typed Rust session calls. No WebView2, Node, React, or embedded JS runtime.
- `apps/desktop/src-tauri` & `apps/web` & `packages/*`: retained Tauri/React parity baseline and TypeScript differential oracle during transition; do not embed into `desktop-native` or run duplicate production engines.

## Non-negotiable architectural rules

1. **One canonical data owner**: Rust owns all raw bytes, handles, decoded entities, indexes, sparse drafts, and domain calculations. GPUI holds only bounded paged DTOs, active detail projections, and small UI state.
2. **Primary workflow (ADR 43)**: FM2013 already running with a loaded career -> **Load Game / Kết nối game** -> one shared live session -> certified live **Apply Changes** -> FM2013 persists via its own Save Game. Offline `.fm` files remain a separate, explicitly discriminated source; never conflate live and offline state.
3. **No unnecessary abstraction or dependencies**: Reuse existing domain/session contracts before adding crates, traits, or layers. Keep `unsafe_code = "forbid"` at workspace level; any OS FFI exception requires narrow isolation, documented safety invariants, and explicit review. Keep development/QA tools completely separate from production `Cargo.toml` dependencies.
4. **No duplicate engines or full mirrors**: Never hold simultaneous full JS + full Rust + full SQLite resident copies. SQLite is an opt-in disk-backed candidate only when justified by measured dataset envelopes.
5. **Full 27-module scope (MH-01..MH-27)**: No MVP cuts, placeholder routes, or dropped subfeatures. Preserve Realism/Editor isolation at the native projection boundary before UI rendering, export, or caching.
6. **Production hygiene**: Keep research-only evidence, REA/tool IDs, raw dumps, offsets, and private saves out of production source and runtime exports.
