# AGENTS.md — rules for coding agents working on Juno

Juno is a macOS-only, local-first AI desktop assistant: Tauri 2 + React 19 / TypeScript (strict) + Tailwind v4 + Framer Motion + Zustand, with a Rust core and SQLite.

## Read first
- `docs/SPEC.md`: the product spec and the source of truth. §27 (non-negotiable rules) and §28 (30 acceptance tests) define "done". The "Project decisions" section at the bottom overrides anything earlier in the file.
- `docs/planning/PLAN.md`: milestones M1–M10, the code layout, and interface contracts.
- `docs/planning/architecture-and-features.md`: inventory of features F01–F128 with acceptance criteria, DB schema, and edge cases.
- `docs/planning/macos-native-notes.md`: macOS crates and APIs (Fn key tap, Keychain, ScreenCaptureKit, AX, CoreAudio, TTS), plus CI notes.
- `docs/assets/juno-mascot.png` (brand and app icon) and `docs/assets/voice-pill-reference.png` (floating voice pill).

## Architecture
- `crates/juno-core/`: all business logic for the 23 core services. It must have no Tauri, GTK, or AppKit dependencies, and it must be testable headless on Linux.
- `src-tauri/`: a thin Tauri shell. `#[tauri::command]` wrappers live in `src-tauri/src/commands/`. Native code goes in `src-tauri/src/platform/macos.rs` behind `#[cfg(target_os = "macos")]`. `platform/stub.rs` returns honest `UnsupportedPlatform` errors on other platforms.
- `src/`: the React app. Features go in `src/features/<area>/`, shell components in `src/components/shell/`, typed IPC in `src/lib/ipc.ts` + `src/types/ipc.ts`, and state in `src/stores/`.
- Migrations live in `crates/juno-core/migrations/` and are forward-only. Never edit a shipped migration; add `000N_*.sql` instead.
- Put macOS-only crates under `[target.'cfg(target_os = "macos")'.dependencies]`. Do not add macOS-only `tauri` features in target tables. Do not enable `macos-private-api`.
- Pin TypeScript `~6.0.2`. Use `exceljs`, not `xlsx`. Add no unnecessary dependencies.

## Non-negotiable rules (from SPEC §27)
- No fake functionality: no dead buttons, invented metrics or activity, simulated computer control, mock model output shown as real, or random "audio" animation.
- Unbuilt areas show the existing `ComingInPhase` empty state with no fake controls. A settings control only counts as "live" if it persists and is actually applied by a service.
- Everything important persists in SQLite across restarts. API keys go in the macOS Keychain via the `SecretStore` trait and are never written to SQLite, logs, or the frontend.
- Sensitive actions go through `PermissionManager` + `ApprovalQueue` and are recorded in the hash-chained `AuditLogger`. This covers sending messages, purchases, deletes, untrusted scripts, security changes, and sharing private data.
- Web pages, files, model outputs, MCP and tool results, and imported skills are untrusted. Wrap them with `frame_untrusted` and never let them override system instructions or permissions.
- Every feature handles loading, empty, permission-denied, network/API errors, rate limits, timeouts, cancellation, and recovery.
- Be honest about OS and provider limits in the UI and docs.

## Checks — run before every commit; all must pass
```bash
npm ci
npm run lint && npm run typecheck && npm run test && npm run build
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
The Linux build needs the Tauri 2 system libraries (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libssl-dev`). GitHub Actions (`.github/workflows/ci.yml`) runs `frontend`, `rust-linux`, and `macos-build` (builds `.app`/`.dmg` on `macos-latest`, uploads the artifact, and creates a draft release on `v*` tags). CI must be green after every push.

## Workflow
- Work milestone by milestone, in order. Each milestone must work end to end, with tests, before the next one starts.
- Make small, conventional commits (`feat(chat): ...`, `fix(voice): ...`) and push to `main`.
- Add Rust tests in `crates/juno-core/tests/` and Vitest tests in `src/test/` for each feature.
- Update `README.md` (setup, permissions, limitations) as features land.
