# ManagerHub native Windows desktop
Use the pinned workspace Rust toolchain and MSVC tools on Windows.

```powershell
cargo run --locked -p managerhub-desktop-native
```

Open a local FM2013 save; browse the seven entity kinds, inspect records, select a managed club through Clubs, compare formations in Squad Planner. Use Editor mode for protected fields, advisory ability diagnostics, preview/apply draft and history. A language `.dat` may be attached via the native picker. No original save writes are enabled. Resolve pending drafts explicitly before closing. See [the migration evidence](../../docs/implementation/36-gpui-native-renderer.md) for verification and remaining parity gates.

This renderer is an implementation candidate; the existing Tauri app is retained until the native application has passed feature, storage, Windows runtime and resource acceptance.

## Windows local release candidate

On a **disposable Windows x64 test account/VM**, open the x64 MSVC Developer
PowerShell with the workspace's pinned Rust toolchain, Windows SDK,
`dumpbin.exe`, Node 24 (development scripts only) and pinned NSIS 3.12
(`makensis.exe` on PATH or `MAKENSIS` set to its absolute path). Dependencies
must be available locally or fetched during the development build; the
installed application must operate offline.

From a clean committed worktree:

```powershell
npm run desktop:native:stage
```

The script builds locked Release native source, checks the selected dependency
graph and PE/DLL metadata, creates a distinct per-user EXE installer and
records exact source, binary, installer and manifest hashes under
`.local-ci/gpui-releases/`. It neither installs nor publishes anything.
The manifest includes declared dependency licenses and locally found notices
for review; this is not a release-signing or license approval. The candidate
remains unsigned. No Node, Tauri or WebView is intended in the native runtime.

Use the exact printed release directory to run the deliberate no-save smoke:

```powershell
powershell.exe -NoProfile -File scripts/gpui-smoke.ps1 -ReleaseDirectory "<candidate-directory>"
```

The original `node scripts/local-ci.mjs --profile release` retains every
existing web, Tauri and Rust stage and includes this GPUI build/smoke.
No hosted workflow is started. A missing Windows/MSVC/NSIS/UI Automation
environment is a blocker, not a pass.

After verifying the candidate hashes, install only in the disposable test
account. The new installation lives under
`%LOCALAPPDATA%\Programs\ManagerHub Native\current\` and has a distinct
Start menu shortcut/uninstall record. It shares the established application
data directory with the old app intentionally; do not run data migration or
upgrade acceptance on the user's only data copy. Close both desktop hosts
before upgrade. Uninstallation targets only known installed program files,
not any career or shared app data. There is no automatic default .fm file
association or forced process termination.

Repeat the smoke with `-Installed` after installing the exact package.
Measure original baseline versus candidate on the same reference machine;
check upgrade/uninstall with synthetic sentinel files, cold starts, UI
Automation, VI/EN, Dark/Light, 100/125/150% scaling, actual dialogs and
keyboard/pointer workflows. Verify Windows DLL availability on a clean
offline system, all 27 modules, actual career corpus/resource gates and D5
on independently authorized disposable save copies before production
promotion. Writer and actual CA/PA auto-calibration remain unavailable.
