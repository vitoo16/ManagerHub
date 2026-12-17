---
name: gpui-desktop-design
description: Use when building, auditing, or polishing ManagerHub's GPUI Kit native Windows desktop UI, object detail profiles, data tables, EN/VI localization, DPI scaling, keyboard navigation, or accessibility.
---

# ManagerHub GPUI Desktop Design & UX

## Canonical references

- [P05 — Live Object Profiles & Public Stats UX](../../../docs/product/05-live-object-profiles-ux.md)
- [GPUI Native Renderer 36](../../../docs/implementation/36-gpui-native-renderer.md)
- [Design System 02](../../../docs/product/02-design-system.md)
- [Live Acceptance UI-01..UI-04](../../../docs/implementation/44-live-editor-acceptance.md)
- Upstream pinned GPUI Kit `=0.12.0` (`default-features = false`, features: `gpui-pre`, `component`, `assets`). Use `ctx7 docs /longbridge/gpui-kit/v0.12.0 "<topic>"` for version-exact API lookup.

## Mandatory native desktop UI/UX standards

1. **GPUI-native only**: Implement views with GPUI Kit `0.12.0` native primitives, tables, buttons, inputs, and layouts. Do not introduce WebView, terminal, JS/React, or GSAP browser runtimes into `apps/desktop-native`.
2. **Primary navigation & session chrome**: Global **Load Game / Kết nối game** button (never opens a file picker for the primary live flow) with persistent connected/disconnected/stale status, verified edition/build, active career, in-game date, and last refresh timestamp. Status indicators must never be color-only.
3. **Distinct object profiles (P05 / UI-01)**: Player, Staff, Club, and Stadium (plus Team, Nation, Competition) must use distinct, object-appropriate tabs, compact identity headers, and dense two-column key/value groups or virtualized tables — never one flat universal property dump. Preserve back-navigation, filters, scroll, and focus when following typed entity links. Browsing must never change the managed club.
4. **Public stats & customization (P05 / UI-02)**: Show verified public season stats (Apps, Minutes, Goals, Assists, Avg Rating, etc.) in **both** Realism and Editor modes. Distinguish observed `0` from unavailable/unknown/restricted/stale. Support per-object-type customizable columns (search, add/remove, reorder with keyboard, reset, apply/cancel) persisting only stable column IDs and layout preferences, never hidden values.
5. **Typography, palette & EN/VI localization (UI-03)**: Use bundled `Be Vietnam Pro` weights (`apps/desktop-native/assets/fonts/`), consistent dark/light semantic tokens, and the seven-tier attribute color scale with numeric values. Keep all labels, units, and states clear in both English and Vietnamese.
6. **DPI, keyboard & accessibility (UI-03 / L6)**: Verify crisp layout at 100%, 125%, 150%, and 200% Windows DPI, narrow and wide inspector widths, long entity names, full keyboard focus/table navigation, and Windows UI Automation inspection via Accessibility Insights for Windows.
7. **Honesty & mode isolation**: Hide Editor-only controls and restricted fields (CA/PA/hidden attributes) in Realism mode. Never display fabricated placeholder data or enable write controls on uncertified fields.
