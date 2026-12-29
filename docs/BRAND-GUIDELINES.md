# ManagerHub — Brand Identity Guidelines (`v1.0`)

> **Positioning:** *Football Tactical & Live Studio* — A native Rust + GPUI Windows workstation built with the precision of European football broadcast telemetry and modern desktop engineering (**Linear × Premier League Broadcast**).

---

## 1. Brand Essence & Voice

- **Product Name:** `ManagerHub` (one word, capital `M` and `H`; never `Manager Hub` or `managerhub` in UI copy).
- **Tagline (EN):** *Tactical & Live Studio for Football Managers.*
- **Tagline (VI):** *Studio Chiến thuật & Live Editor cho HLV Bóng đá.*
- **Core Brand Pillars:**
  1. **Surgical Precision** — Every number comes from real game memory or explainable football engines; never invented, never inflated.
  2. **100% Local-First Safety** — Compare-And-Swap verification, bit-exact undo, immutable original saves, zero cloud upload or background telemetry.
  3. **Native Studio Craft** — 120 FPS GPUI vector surfaces, ~75 MiB footprint, crisp bilingual EN/VI typography (`Be Vietnam Pro`), zero Electron/WebView bloat.
- **Voice & Tone:** Calm, authoritative, direct, football-literate. Speak like a Premier League Chief Analyst — never like a noisy cheat trainer or generic SaaS marketing copy.

---

## 2. Official Brand Mark — *Tactical Radar Crest*

- **Canonical Vector Source:** [managerhub-crest.svg](../apps/desktop-native/assets/brand/managerhub-crest.svg)
- **Windows App Icon (Multi-Res 16..256px):** [icon.ico](../apps/desktop-native/assets/brand/icon.ico) (embedded into `managerhub-desktop-native.exe` via [build.rs](../apps/desktop-native/build.rs) & [app.rc](../apps/desktop-native/assets/brand/app.rc))
- **GPU Live Renderer:** [brand.rs](../apps/desktop-native/src/ui/brand.rs) (`gpui::canvas` + `PathBuilder`, crisp at 100%–200% DPI)
- **Symbol Anatomy:**
  1. **Pointed Obsidian Shield** (`#0F131A` → `#0A0D13`) framed by a diagonal **Signal Emerald → Championship Gold** gradient stroke (`#34D399` → `#10B981` → `#EAB308`).
  2. **Architectural Emerald "M" Monogram** (`#34D399` → `#059669`) evoking both `ManagerHub` and angled tactical pitch lanes.
  3. **Championship-Gold Radar Ring & Kick-Off Node** (`#EAB308` / `#FDE047`) symbolizing precision data telemetry intersecting the center circle of a football pitch.
- **Clearspace & Minimum Size:** Maintain at least `20%` of crest width around all sides. Minimum UI vector size `18×18px` (topbar), minimum OS icon frame `16×16px` (taskbar). Never stretch, add drop-shadow glow smears, or recolor the monogram red/neon-purple.

---

## 3. Studio Color System (4 WCAG AA Certified Themes)

Every ManagerHub theme enforces `>= 4.5:1` WCAG AA contrast on foreground, muted labels, primary CTA, and danger buttons (automatically tested in `apps/desktop-native/src/theme.rs`).

| Theme Preset | Mode | Canvas | Surface | Primary Accent | Signature Role |
| --- | --- | --- | --- | --- | --- |
| **Obsidian Pitch** *(Default)* | Dark | `#090B10` | `#0F131A` | `#34D399` *(Signal Emerald)* | Primary signature identity (Pitch × Carbon Studio) |
| **Touchline Gold** | Dark | `#0B0B0E` | `#131318` | `#F59E0B` *(Championship Gold)* | Prestige championship dark workstation |
| **European Night** | Dark | `#070D19` | `#0E1729` | `#38BDF8` *(Broadcast Sky)* | Champions League night-match telemetry palette |
| **Editorial Slate** | Light | `#F5F6F8` | `#FFFFFF` | `#047857` *(Deep Pitch Emerald)* | Daylight analytical paper-slate workstation |

### Semantic Status & Football Department Colors
- **Management (Manager / Assistant):** Emerald (`#34D399` dark / `#059669` light)
- **Coaching / Youth:** Broadcast Sky (`#38BDF8` dark / `#0284C7` light)
- **Scouting:** Championship Amber (`#FBBF24` dark / `#D97706` light)
- **Medical / Physio:** Signal Rose (`#FB7185` dark / `#E11D48` light)
- **Board / Director of Football:** Executive Violet (`#C084FC` dark / `#7C3AED` light)

---

## 4. Typography — `Be Vietnam Pro`

Bundled locally (`SIL OFL 1.1`, zero CDN): Regular `400`, Medium `500`, SemiBold `600`, Bold `700` covering full English + Vietnamese diacritics natively in GPUI.
- **Hierarchy:** Window titles/entity headers `20px Bold`, card headers `11–12px Bold uppercase primary`, body & dense tables `12–13.5px Regular/Medium`, KPI numbers `Bold` tabular alignment.

---

## 5. Distribution & Installer Brand Assets

| Asset | Path | Spec |
| --- | --- | --- |
| Master SVG | `apps/desktop-native/assets/brand/managerhub-crest.svg` | `256×256` vector |
| Windows Icon | `apps/desktop-native/assets/brand/icon.ico` | Multi-res RGBA (`16, 24, 32, 48, 64, 128, 256`) |
| 256px Raster | `apps/desktop-native/assets/brand/icon-256.png` | `256×256` transparent PNG |
| NSIS Welcome Banner | `apps/desktop-native/assets/brand/nsis-welcome.bmp` | `164×314` 24-bit RGB BMP |
| NSIS Header Banner | `apps/desktop-native/assets/brand/nsis-header.bmp` | `150×57` 24-bit RGB BMP |
| Windows PE Resource | `apps/desktop-native/assets/brand/app.rc` | `IDI_APP_ICON` + `VS_VERSION_INFO` |

---

## 6. Legal & Attribution Standards

- Always state clearly in About / Installer / Storefront: *"ManagerHub is an independent, unofficial third-party companion tool and is not affiliated with, endorsed by, or sponsored by Sports Interactive or SEGA."*
- Always preserve `THIRD-PARTY-NOTICES.txt` and `BeVietnamPro-OFL.txt` in every staged Windows release.
