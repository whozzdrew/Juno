# Project: Juno — Local-First AI Desktop Assistant

> Milestone plan for the Juno build (moved out of internal agent state so other tools can use it).
> Authoritative spec: `docs/SPEC.md` (read with `ORIGINAL_REQUEST.md`).
> Reused Step 0 surveys: `docs/planning/{dev-environment,architecture-and-features,macos-native-notes}.md`.

## Architecture
- **Target platform**: **macOS only** (`macos-latest` = `macos-26` arm64 in GitHub Actions producing `.app`/`.dmg`; optional universal/x86_64 validated in CI; draft GitHub Release on `v*` tags). Dev VM is Linux (`x86_64-unknown-linux-gnu`) with `rustc 1.100.0`, `node v22.23.5`, and all Tauri 2 Ubuntu 24.04 dev libs (`libwebkit2gtk-4.1-dev` 2.52.6, etc.) pre-installed.
- **2-crate Rust workspace + React/TS strict SPA**:
  - `crates/juno-core/` — Pure Rust business logic for all 23 core services (zero Tauri/GTK/AppKit deps). Bundled SQLite + WAL + FTS5 (`rusqlite` `bundled`), `reqwest` (`rustls`), `tokio`, `chacha20poly1305`, `secrecy`, forward-only embedded SQL migrations.
  - `src-tauri/` — Thin Tauri 2.13 desktop shell, per-window least-privilege capabilities (`main`, `voice-pill`, `ai-cursor`; zero privileged IPC to untrusted browser URLs), `Info.plist`, `Entitlements.plist` (Hardened Runtime, `device.audio-input`, `automation.apple-events`, minimal `cs.allow-jit`, NO App Sandbox), `minimumSystemVersion: "14.0"`, `signingIdentity: "-"`, thin `#[tauri::command]` wrappers, `src-tauri/src/platform/macos/` (`#[cfg(target_os = "macos")]`) + `stub.rs` (honest `UnsupportedPlatform` errors).
  - `src/` — React 19 + TypeScript `~6.0.2` (`strict: true`, `noUncheckedIndexedAccess`, `noUnusedLocals/Parameters`) + Vite + Tailwind v4 + Framer Motion + Zustand + Vitest + ESLint. (Pin TS `~6.0.2` so `typescript-eslint` installs cleanly without `ERESOLVE`; use `exceljs`, NOT `xlsx`.)
- **Visual identity (inspected directly from `docs/assets/`)**:
  - `docs/assets/juno-mascot.png` (1024×1024 matte-black 6-lobe tilted cloud sprite with two tilted white pill eyes): generate Tauri `.icns`/PNG icon set, transparent emblem PNG, 22×22 white template menu bar icon; use in branding, sidebar emblem, loading/empty marks, and Chat assistant avatar.
  - `docs/assets/voice-pill-reference.png` (224×84 horizontal dark stadium pill `#121212`, crisp warm off-white rim border `~1.5–2px`, 10 muted-gray circular dots in idle): floating `voice-pill` window matches exact aesthetic; smoothly widens horizontally with spring physics and morphs the 10 dots into 10 animated vertical wave bars driven ONLY by real mic/TTS PCM amplitude & frequency bands when listening/speaking/responding, then smoothly contracts back to 10 dots when quiet/idle.
- **No `macos-private-api` needed**: Tauri 2.12+ supports native macOS transparency & fullscreen without it.
- **Keep `tauri` crate features cross-platform clean** (do NOT put macOS-only `tauri` features in target tables — `tauri#16250` merges across tables). Gate native crates (`objc2-*`, `cpal`, `rodio`, `screencapturekit`, `accessibility-sys`, `enigo`, `apple-native-keyring-store` with `keychain` feature — NOT `protected`!, `tauri-nspanel`, `avspeechsynthesizer-rs`) under `[target.'cfg(target_os = "macos")'.dependencies]`.
- **Optional `whisper-rs`**: Gate behind an off-by-default Cargo feature so default CI builds stay fast and clean across targets.

## Code Layout
```text
Juno/
├── .gitignore                  # MUST include `.agents/` before first commit
├── .github/workflows/ci.yml    # frontend, rust-linux, macos-build, release (draft on v* tags)
├── Cargo.toml                  # Workspace: crates/juno-core, src-tauri (+ crates/juno-cli in M10)
├── Cargo.lock                  # Committed
├── package.json                # npm (package-lock.json committed)
├── vite.config.ts / tsconfig.json / eslint.config.js / index.html
├── README.md                   # Honest setup, architecture, TCC, Gatekeeper, limits
├── docs/                       # SPEC.md + assets/{juno-mascot.png,voice-pill-reference.png}
├── crates/juno-core/
│   ├── Cargo.toml
│   ├── migrations/             # 0001_p1_foundation.sql .. 0010_p10_indexes_hardening.sql
│   ├── src/
│   │   ├── lib.rs, error.rs, events.rs, platform.rs, security/, run_control.rs
│   │   ├── db/, settings/, permissions/, credentials/, notifications/, files/, jobs/, analytics/
│   │   ├── providers/, router/, chat/, projects/, memory/
│   │   ├── voice/
│   │   ├── agents/, swarms/, chains/
│   │   ├── computer/, browser/
│   │   ├── skills/, mcp/, integrations/, devenv/
│   │   ├── secretary/, comms/, research/, creative/, automation/
│   └── tests/                  # Real SQLite persistence, restart recovery, mock HTTP/SSE tests
├── src-tauri/
│   ├── Cargo.toml, build.rs, tauri.conf.json, Info.plist, Entitlements.plist
│   ├── capabilities/           # main.json, voice-pill.json, ai-cursor.json
│   ├── icons/                  # Generated from docs/assets/juno-mascot.png
│   └── src/
│       ├── main.rs, lib.rs, state.rs, events.rs, windows.rs, tray.rs
│       ├── commands/           # Thin #[tauri::command] modules per domain
│       └── platform/           # mod.rs, stub.rs, macos/{mod,keychain,tcc,ptt,audio,tts,stt,panel,screen,ax,input,cursor,browser}.rs
└── src/
    ├── main.tsx, App.tsx, index.css
    ├── lib/ (ipc.ts, utils.ts, ...)
    ├── types/ (strict DTOs mirroring Rust serde)
    ├── stores/
    ├── assets/ (mascot PNGs bundled for UI)
    ├── components/{ui,shell}/
    ├── features/               # 16 nav areas + voice-pill + ai-cursor + devenv
    └── test/
```

## Milestones (All 10 Spec Phases)
| # | Name | Spec Features (from `arch.md` F01–F128) | §28 Tests | Dependencies | Status |
|---|------|------------------------------------------|-----------|--------------|--------|
| M1 | Phase 1: Foundation | F02–F10, F12, F70, F72–F76, F78, F80, F81, F89, F100, F101, F103, F106, F107, F110, F112–F116, F122, F123, F128 | T25, T26, T27, T29, T30 (foundation) | none | IN_PROGRESS |
| M2 | Phase 2: AI Chat, Providers & Memory | F01, F14–F20, F22, F23, F56–F58, F61, F65, F79, F87, F89, F97, F99, F124 | T01–T04, T25, T27, T28 | M1 | PLANNED |
| M3 | Phase 3: Voice & WhisperFlow Pill | F21, F24–F29, F77, F101, F111, F119–F121 | T18–T23, T25 | M2 | PLANNED |
| M4 | Phase 4: Agents & Agent Studio | F30–F35, F109, F117 | T05–T07, T25, T26, T28–T30 | M2 | PLANNED |
| M5 | Phase 5: Orchestration (Swarms & Chains) | F36–F42 | T08–T10, T25, T29, T30 | M4 | PLANNED |
| M6 | Phase 6: Computer Control & AI Cursor | F43–F48, F71 | T15–T17, T26, T29, T30 | M4 | PLANNED |
| M7 | Phase 7: Built-in Browser & Automation | F49–F51, F90, F118 | T14, T25, T26, T30 | M4 | PLANNED |
| M8 | Phase 8: Ecosystem (Skills/MCP/APIs) & DevEnv | F52–F55, F66, F67, F69, F98, F108, F125–F127 | T12, T13, T25–T27, T30 | M4 | PLANNED |
| M9 | Phase 9: Productivity (Secretary/Comms/Research/Creative/Automation/Projects/Hybrid Memory) | F11, F13, F59, F60, F62–F64, F82–F86, F88, F91–F96 | T11, T24–T26, T29, T30 | M5, M7, M8 | PLANNED |
| M10 | Phase 10: Polish, Local API/CLI, Security, A11y, Docs & §27/§28 Acceptance | F68, F69, F102–F105 | ALL T01–T30 | M1–M9 | PLANNED |

## Feature Inventory Cross-Check
Every feature `F01`–`F128` from `docs/planning/architecture-and-features.md` is assigned to exactly one primary milestone (M1–M10) above; progressive integrations (e.g., slash commands, chain nodes, project tabs, settings sections, analytics counters) activate honestly as their owning milestone lands. Zero unassigned features.
- 16 §2 Nav Areas: `Home`, `Chat`, `Agents`, `Swarms`, `Chains`, `Workflows`, `Computer`, `Browser`, `Communications`, `Research`, `Creative Studio`, `Projects`, `Skills & MCP`, `Memory`, `Analytics`, `Settings` (+ DevEnv surfaced cleanly via Projects/Skills & MCP/CmdLauncher/subnav so all 16 §2 nav areas remain crisp and uncrowded).
- 23 §25 Core Services: all assigned across `crates/juno-core` modules.

## Interface Contracts
- **Error Envelope (`juno_core::error::AppError`)**: `{ code, message, category, recoverable, details? }` — includes `ProviderNotConfigured`, `SecretMissing`, `PermissionDenied`, `ApprovalRequired`, `UnsupportedPlatform`, `Validation`, `NotFound`, `Network`, `RateLimited`, `Cancelled`, `Timeout`, `Internal`.
- **IPC (`src/lib/ipc.ts`)**: Typed wrapper around `@tauri-apps/api/core` `invoke` & `Channel` + `@tauri-apps/api/event` `listen`. Outside Tauri (e.g., headless browser smoke tests / unit tests), returns honest `NotInDesktopRuntime` typed error — NEVER fakes backend responses.
- **SecretStore trait**: write-only over IPC (`set_secret`, `delete_secret`, `secret_info -> { exists, last4 }`); raw secrets never cross Rust → JS IPC or appear in SQLite/logs.
- **PermissionManager**: `check(actor, domain, resource, action) -> Allow | Deny | RequireApproval(category)` enforced in Rust before any side effect. `Browser` and `Computer` domains are strictly separate.
- **Untrusted Data**: `frame_untrusted(origin, source_id, content)` wraps external text with per-call nonce boundary + taint bit propagated into execution frame.
- **Platform Capabilities**: `PlatformCapabilities` DTO returned to UI describing which macOS features are supported/permitted on the current OS so Linux/CI/ungranted-TCC states always show honest UI.
- **CI/CD Contract**: Every milestone pushes incremental commits to `origin main` and checks `gh run list` / `gh run view` until `frontend`, `rust-linux`, and `macos-build` (`.app`/`.dmg` artifact) are GREEN.

## Verification Strategy
- Local Linux inner loop: `npm run lint && npm run typecheck && npm run test && npm run build && cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` (note: check both `juno-core` and full workspace since `env.md` verified all Tauri 2 Linux dev deps exist).
- GitHub Actions CI: `ubuntu-latest` (`frontend`, `rust-linux`) + `macos-latest` (`macos-build` verifying `#[cfg(target_os = "macos")]` compilation, workspace tests, `.app`/`.dmg` bundle, `codesign --verify --deep --strict`, `plutil -p Info.plist`, uploading `.dmg` artifact) + `release` (draft release on `v*` tags via `gh release create --draft`).
- Honest hardware caveat: Interactive macOS TCC grants, `Fn` physical key events, live CoreAudio mic/speaker hardware, ScreenCaptureKit window compositing, and real Apple Enhanced voices require a physical Mac and are tracked in the manual verification checklist.
