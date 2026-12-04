# ManagerHub native Windows desktop
Use the pinned workspace Rust toolchain and MSVC tools on Windows.

```powershell
cargo run --locked -p managerhub-desktop-native
```

Open a local FM2013 save; browse the seven entity kinds, inspect records, select a managed club through Clubs, compare formations in Squad Planner. Use Editor mode for protected fields, advisory ability diagnostics, preview/apply draft and history. A language `.dat` may be attached via the native picker. No original save writes are enabled. Resolve pending drafts explicitly before closing. See [the migration evidence](../../docs/implementation/36-gpui-native-renderer.md) for verification and remaining parity gates.

This renderer is an implementation candidate; the existing Tauri app is retained until the native application has passed feature, storage, Windows runtime and resource acceptance.
