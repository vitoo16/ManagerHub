# S02 — System architecture and deployment

Target **local-first Rust-first Windows desktop architecture**, owner-approved 2026-11-30. The [ADR](../implementation/25-rust-desktop-architecture-adr.md) owns target decisions and [migration contract](../implementation/26-rust-desktop-feature-preservation.md) owns execution/parity/performance gates. Native implementation and certification remain pending.

Pipeline: user picks save -> sandboxed binary detector/parser version-adapter -> normalization and data evidence/coverage -> immutable SQLite snapshots -> deterministic scoring/optimizer engines -> Tauri/React UI -> optional AI explanation.

Separate bounded contexts: Save Ingestion, Domain/Provenance, Football Rules (eCA/role/tactics), Squad Optimizer, Scouting/Development, Finance/Club, Reports, Optional Cloud AI, and **privileged gated Editor**. The web frontend must not directly read arbitrary disk paths or process memory. Use desktop bridge only with user-controlled narrow permissions.

Approved target stack: existing React/TypeScript UI in Tauri 2; Rust core owns native data, session, decode/encode, permissions and ported domain operations. SQLite is the candidate disk-backed bounded store; no duplicate full JS/native DB, no local Node server, no Electron. Port in verified slices rather than replace working UI. UI libraries follow [design contract](../product/02-design-system.md).

Canonical service boundaries use typed schemas and stable IDs; every field has edition/build, data source, missing state. Each derived model embeds algorithm revision and explainable drivers. Dedicated writer adapter has no dependency path from read-only import.

Data integrity: original save immutable until exact-build/field-certified, explicitly confirmed native replacement using verified temp candidate, backup and recovery; content hash, fixture corpus with expected IDs and values, parser fuzz tests, optional encrypted credentials, user-driven deletion of locally stored data. Keep game binaries out of repository. External AI receives data only after user opt-in; output cannot be trusted for editor patches.

Architectural decisions pending: which edition parser first; format probe; choice of on-device inference and AI provider; optimizer solver; renderer/performance benchmarking; game-specific writer feasibility.

See [schema](03-domain-schema-and-provenance.md), [save compatibility](04-save-reader-compatibility.md).