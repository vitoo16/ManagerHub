# ManagerHub — Agent Skills installed in Git

**Installed in this repository on 2026-10-27**, under `.agents/skills/`, with pinned upstream commit IDs recorded in [skills-lock.json](skills-lock.json). This is **actual checked-in SKILL.md content and support files**, not merely an installer script. The project also has four original ManagerHub skills.

## Installed third-party skills

| Skill folder | Upstream | Content included |
|---|---|---|
| web-design-guidelines | Vercel | Official SKILL.md; fresh Web Interface Guidelines are fetched by the skill when used |
| vercel-react-best-practices | Vercel | Official SKILL.md, compiled AGENTS.md rules, directly referenced rule files |
| vercel-composition-patterns | Vercel | Official SKILL.md, compiled AGENTS.md rules, directly referenced rule files |
| design-taste-frontend | Taste v2 | Official SKILL.md, **app-screens.md**, relevant reference files, app design library/assets, draw, inspect and lint scripts |
| impeccable | Impeccable | Official SKILL.md, core reference Markdown files, CLI launcher and basic metadata; **native CLI engine and its full live-browser helpers are not bundled** |
| gsap-core | GreenSock | Official SKILL.md |
| gsap-react | GreenSock | Official SKILL.md |
| gsap-timeline | GreenSock | Official SKILL.md |
| gsap-plugins | GreenSock | Official SKILL.md |
| gsap-performance | GreenSock | Official SKILL.md |
| gsap-scrolltrigger | GreenSock | Official SKILL.md; optional for teaching/tutorial scroll interactions |

Original and project-specific skills: `managerhub-architecture`, `managerhub-performance`, `gpui-desktop-design`, `managerhub-computer-use`, `fm2013-data-parity`, `managerhub-save-safety`, `managerhub-release-qa`, `managerhub-football-intelligence`, `managerhub-data-ux`, `managerhub-motion-glass`.

## Where to find them

```text
ManagerHub/
├── .agents/
│   ├── README.md
│   ├── skills-lock.json
│   ├── licenses/
│   │   ├── GSAP-SKILLS-MIT.txt
│   │   ├── TASTE-SKILL-MIT.txt
│   │   └── IMPECCABLE-APACHE-2.0.txt
│   └── skills/
│       ├── web-design-guidelines/
│       ├── vercel-react-best-practices/
│       ├── vercel-composition-patterns/
│       ├── design-taste-frontend/
│       ├── impeccable/
│       ├── gsap-core/
│       ├── gsap-react/
│       ├── gsap-timeline/
│       ├── gsap-plugins/
│       ├── gsap-performance/
│       ├── gsap-scrolltrigger/
│       ├── managerhub-architecture/
│       ├── managerhub-performance/
│       ├── gpui-desktop-design/
│       ├── managerhub-computer-use/
│       ├── fm2013-data-parity/
│       ├── managerhub-save-safety/
│       ├── managerhub-release-qa/
│       ├── managerhub-football-intelligence/
│       ├── managerhub-data-ux/
│       └── managerhub-motion-glass/
└── AGENTS.md
```

## Skill activation: smallest relevant set

These 15 vendored skills are **optional task-specific references**, not 15 global instructions. Their files and libraries are not meant to be loaded into every coding session.

1. Start with the root [AGENTS.md](../AGENTS.md), relevant source and tests. Read the applicable project contract before looking up vendor skill advice.
2. Select a **primary skill** matching the actual task: `managerhub-architecture` for Rust workspace/GPUI boundaries, `managerhub-performance` for resource/memory/profiling work, `gpui-desktop-design` for native GPUI UI/UX/a11y, `managerhub-computer-use` for CUA GUI QA, `fm2013-data-parity` for FM2013 live/offline entity & stats parity, `managerhub-save-safety` for save/live reader/writer safety, `managerhub-release-qa` for Local CI/release gates, `managerhub-football-intelligence` for scoring/tactics, `managerhub-data-ux` for charts, `managerhub-motion-glass` for glass/motion, or the relevant Vercel React skill for legacy web parity.
3. Add complementary third-party skills **only where their particular rules apply**. For example, Taste's app-screen guidance may complement a UI composition task; GSAP guidance is irrelevant to binary parser work.
4. Read the selected `SKILL.md` and only the necessary referenced sections. Do **not** recursively preload Taste galleries, Impeccable reference libraries, or compiled vendor `AGENTS.md` files.
5. If guidance overlaps or conflicts, product/data/safety contracts and the [engineering charter](../docs/implementation/00-execution-charter.md) take precedence. The [seven-phase plan](../docs/implementation/01-full-delivery-plan.md) controls scope, and the [acceptance ledger](../docs/implementation/05-feature-acceptance-ledger.md) tracks verified status.
6. Do not execute vendored scripts, installers, downloads or network-capable engines merely because a skill recommends them. Review commands and permissions before use.

Skill routing changes must not silently alter the product roadmap, source architecture or installed skill versions.

## Using the skills

For agents recognizing project-local `.agents/skills/` (including Codex), clone the repo and use the skill via the agent's skill selector or its name. For coding agents that read other locations (`.claude/skills/`, `.cursor/skills/`, `.github/skills/`), configure the agent to scan `.agents/skills/` or create **links** rather than duplicating source; verify your agent's current project-scope skill search paths. Always start with root `AGENTS.md`.

- Dashboard screens: Taste v2 **app-screen mode** in `design-taste-frontend/references/app-screens.md`, Impeccable Operate/Shape/Audit, Vercel guidelines and ManagerHub Data UX.
- Apple-inspired Liquid Glass navigation, GSAP animation: `managerhub-motion-glass`, GreenSock official skill family, Vercel and Impeccable Animate.
- React tables/performance: Vercel React Best Practices and Composition Patterns.
- Save and scoring: our dedicated football/save skills, not unrelated styling skills.

## Important runtime differences

- **Vendored SKILL.md ≠ installed npm runtime.** The app will still need `gsap` and `@gsap/react` added in the actual application phase.
- **Impeccable**: the included official launchers can bootstrap/download the external Impeccable engine on first use; this repository does not ship that engine, extensive live-browser helpers or provider hooks. Review the launchers, network behavior, privacy/telemetry settings and [official docs](https://github.com/pbakaus/impeccable) before enabling these features. The core design skill and its Markdown references are present.
- **Taste**: the selected app-screen workflow is included; site-gallery reference libraries and app-specific resources are now vendored. For site-generation beyond ManagerHub's app screens, review/install the full upstream distribution.
- **Vercel**: compiled guidance is included, but the individual `rules/` collections are now fully vendored (72 React and 10 composition files). SKILL.md-linked rule examples are present. The Web Interface Guidelines skill fetches its latest rulebook when invoked.
- **Security**: external scripts are checked into the repo but **have not been executed** during this GitHub installation. Neither a developer machine nor a coding agent's runtime is magically initialized by a Git commit. Read source before running scripts, especially network/browser automation.
- **Licensing**: see `licenses/` and [upstream provenance](skills-lock.json). Vercel React/Composition SKILL.md declare MIT; Web Guidelines SKILL.md does not carry an explicit license field and should be reviewed before redistributing outside intended installation use.

## Updates

Keep sources pinned. To update: inspect upstream diffs, security behavior and licenses, replace sources from a specific commit, update `skills-lock.json`, run file-integrity/skill-reference checks and commit together. **Do not run the old installer blindly over vendored files**: it may replace pinned copies. For local provider-specific Impeccable hooks or full upstream engines, follow official installation guidance separately.

The correct project plan is [7-phase full delivery](../docs/implementation/01-full-delivery-plan.md); all functionality (not MVP) uses these installed skills as relevant.

## Native GPUI renderer (owner decision 2026-12-04)

For changes under `apps/desktop-native`, use the project save-safety, football-intelligence and data-UX conventions plus the pinned official [GPUI coding skill](https://github.com/longbridge/gpui-kit/tree/v0.12.0/skills/gpui-kit) and [design guides](https://github.com/longbridge/gpui-kit/tree/v0.12.0/skills/gpui-kit-design-guides). These are upstream references at the exact dependency release, not additional locally installed skills. React/GSAP/Taste browser-specific implementation instructions apply to the preserved web baseline only; preserve their relevant UX semantics in the native renderer, and do not add a JS browser or motion runtime for GPUI. Refer to [native acceptance evidence](../docs/implementation/36-gpui-native-renderer.md).
