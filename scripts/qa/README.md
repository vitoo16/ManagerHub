# Windows desktop UAT

## Native release smoke

Set `MANAGERHUB_SMOKE_POWERSHELL` to the absolute path of an installed Windows PowerShell 5.1 or stable PowerShell 7 executable (7.4 or later in the 7.x series). Without an override, native staging selects Windows PowerShell 5.1 from the Windows system directory. The invoked host must allow the repository smoke script under its existing policy. Before packaging, staging verifies that the script can run and that the required CIM, TCP inventory and Windows UI Automation facilities are available. Both smoke modes use the verified executable and record its effective policy and scope settings in their receipts. The selected host initializes its own module path.

Run `node scripts/local-ci.mjs --profile release-native` on the clean committed candidate. The installed smoke also requires `MANAGERHUB_QA_INSTALL=1` on a QA-owned account.

## Interactive desktop checks

Use an unlocked Windows desktop, the actual release executable and disposable copies of the approved careers. Run the automation module from Codex `node_repl` with the Windows Computer Use plugin. Screenshot and action-log output belongs in a private directory outside the checkout. The app's native memory access and save behavior are outside this driver's scope.

```js
const { sky } = await import('@oai/sky');
const { desktopQa } = await import('file:///C:/src/ManagerHub/scripts/qa/windows-desktop.mjs');
const executablePaths = {
  managerHub: 'C:/src/ManagerHub/target/release/managerhub-desktop-native.exe',
  fm2013: 'C:/Program Files (x86)/Football Manager 2013/fm.exe',
};
const qa = await desktopQa({
  sky,
  checkout: 'C:/src/ManagerHub',
  evidenceDir: 'C:/private-qa/managerhub/run-01',
  executablePaths,
});
await sky.launch_app({ app: executablePaths.managerHub.replaceAll('/', '\\') });
const managerHub = await qa.window('managerHub');
await qa.focus(managerHub);
```

Check the screenshot and accessibility tree before each input. The following smoke demonstrates the button selector, state assertion and screenshot recording. Adapt the button names to the current language and theme and restore the original theme afterward.

```js
const original = await qa.capture(managerHub, 'theme-before');
const result = await qa.step({
  id: 'theme-light',
  target: managerHub,
  action: () => qa.button(original, 'Light'),
  verify: (tree) => /button Dark\s*$/mu.test(tree),
  screenshot: true,
});
await qa.step({
  id: 'theme-restored',
  target: managerHub,
  action: () => qa.button(result.state, 'Dark'),
  verify: (tree) => /button Light\s*$/mu.test(tree),
  screenshot: true,
});
```

FM2013 normally exposes only its window frame to UI Automation. Bring the target to the foreground before capturing it, especially when switching between apps. Locate the intended control in the latest target image, pass its window-relative coordinates to `qa.click` or `qa.scroll`, and capture again before choosing the next action. Use `qa.key` for shortcuts and `qa.drag` for observed window borders or panes. Record verified visual outcomes with `qa.log`. If a crash dialog, session switch, other process or user input interrupts a run, rediscover the target and capture the actual state before retrying. In the Codex transport, use a separate tool call for steps involving several desktop actions. Longer `until` deadlines spread observations across the deadline to leave room for input and evidence capture in the same call.

Collect process telemetry in a separate PowerShell session. The sampler checks the executable path against the selected process ID and holds the process identity across the sample. `cpuSeconds` is cumulative process CPU time. Subtract successive samples to compute utilization over each wall-clock interval. `privateBytes` and `workingSetBytes` measure the ManagerHub process. The ManagerHub UI separately reports the number of bytes scanned from FM2013.

```powershell
$process = Get-Process managerhub-desktop-native
./scripts/qa/sample-windows-process.ps1 -ProcessId $process.Id `
    -Executable 'C:/src/ManagerHub/target/release/managerhub-desktop-native.exe' `
    -OutputFile 'C:/private-qa/managerhub/run-01/active.jsonl' -Seconds 120
```

## Bounded reader lifecycle diagnostics

Use a disposable career on the supported FM2013 build. The opt-in Windows test records elapsed times, ManagerHub-local generation, batch counts, cancellation and heartbeat outcomes. It traces the reader process. Use the installed desktop and its separately recorded actions for GPUI publication and cleanup.

```powershell
$env:MANAGERHUB_QA_LIFECYCLE = '1'
try {
    cargo test --release --locked -p managerhub-fm-live --test windows_lifecycle_probe observe_bounded_lifecycle_during_local_qa -- --ignored --nocapture --test-threads=1
} finally {
    Remove-Item Env:MANAGERHUB_QA_LIFECYCLE -ErrorAction Ignore
}
```

To sample rejection, switch to the next disposable save after the first matching heartbeat, during the bounded heartbeat window. Check the logged outcome. An unchanged source can complete the stationary trace without a rejection. Store the trace and accompanying desktop timestamps outside the checkout.

For a reload between field batches, use the same opt-in with the test name `reload_rejects_an_in_flight_field_fold`. Prepare the FM file picker for a different disposable snapshot before starting. Select it when the trace marks `reload-window-open`. The test holds the completed first batch for up to 50 seconds and requires a source rejection with the second batch unprocessed and no aggregate returned.
