---
name: managerhub-computer-use
description: Use when launching, visually inspecting, interacting with, or running GUI QA and defect detection on the ManagerHub Windows desktop application using CUA (`cua-driver`) and Windows QA tools.
---

# ManagerHub Computer Use & Desktop GUI QA

## Toolchain

- **CUA Driver (`cua-driver`)**: `%LOCALAPPDATA%\Programs\Cua\cua-driver\bin\cua-driver.exe` (installed via `trycua/cua` pinned Windows release, telemetry disabled). Pairs with global `cua-driver` skill (`~/.agents/skills/cua-driver/SKILL.md` and `WINDOWS.md`).
- **Accessibility Insights for Windows**: `%LOCALAPPDATA%\Programs\AccessibilityInsights\1.1\AccessibilityInsights.exe` for Windows UIA tree, focus order, contrast, and screen-reader verification.
- **Windows Performance Recorder / Analyzer**: `wpr.exe` (`C:\WINDOWS\system32\wpr.exe`) and Windows Performance Analyzer (`wpa`) for CPU/memory/GPU/UI-thread profiling during GUI flows.

## Safe GUI QA loop

1. **Preflight**: Run `cua-driver doctor` to confirm interactive Windows Session 1 desktop and `CUIAutomation` readiness. Confirm target binary path and exact git SHA before launching.
2. **Scoped session**: Pass an explicit session label across multi-step CLI calls (`cua-driver call ...`) so snapshots and element tokens stay scoped, and end the session cleanly when done.
3. **Observe before acting**: Start with targeted `list_windows` and `get_window_state` (using `query` or bounded `max_elements`/`max_depth`) before clicking or typing. Capture fresh screenshots for visual verification of GPUI surfaces (GPUI custom-rendered widgets may expose sparse UIA trees; use fresh target-window screenshots + window-relative coordinates only when element tokens are absent).
4. **Delivery discipline**: Default to `delivery_mode:"background"` first. Escalate to `delivery_mode:"foreground"` only when `cua-driver` returns `background_unavailable` and visible control is authorized for the QA run.
5. **Visual & functional defect checks**:
   - Startup with no save/game: verify clean window render, no error toast, no Node/WebView2 child processes, stable/peak RAM within PERF-01 limits.
   - Navigation & modes: exercise EN/VI toggle, Dark/Light theme, Realism default (no Editor-only fields leaked), Explorer tabs, and Load Game disconnected recovery state.
   - Layout & DPI: check text truncation, overlapping controls, clipping, contrast, and focus rings across window sizes and DPI scales.
6. **Safety boundaries**:
   - Never attach to or mutate a user's active real FM2013 career save without explicit operation-specific authorization and disposable copies.
   - Never commit raw screenshots containing private career/user data to git; store raw QA artifacts in excluded local evidence folders and summarize redacted findings in acceptance reports.
   - Never report PASS without direct observed tool output / fresh post-action verification.
