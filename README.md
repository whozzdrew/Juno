# Juno

Juno is a local-first AI desktop assistant targeting **macOS** (`arm64`, macOS 14.0+), built with **Tauri 2**, **React 19 + strict TypeScript**, **Tailwind CSS v4**, **Framer Motion**, **Rust**, and bundled **SQLite + FTS5**.

> **Current status: v0.1.0 Complete (Phases 1–10) — all 16 navigation areas, all 17 settings sections, all 12 slash commands, loopback Local API, and `juno-cli` are live and verified.**

---

## Architecture

Juno is organized as a clean 3-crate Rust workspace (`juno-core`, `juno-cli`, `src-tauri`) paired with a strict React/TypeScript SPA:

```text
Juno/
├── crates/juno-core/       # Pure Rust core services (zero Tauri/GTK/AppKit deps)
│   ├── migrations/         # Forward-only checksummed SQLite + FTS5 schema (0001..0011)
│   ├── src/
│   │   ├── error.rs        # Structured AppError envelope
│   │   ├── events.rs       # Decoupled EventBus trait + broadcast impl (cap 1024)
│   │   ├── platform.rs     # Honest capability descriptors & PlatformBridge trait
│   │   ├── run_control.rs  # CancellationToken + pause/resume + user takeover registry
│   │   ├── security/       # frame_untrusted (nonce + taint), SecretRedactor, ChaCha20-Poly1305
│   │   ├── credentials/    # SecretStore trait (write-only over IPC, reserved DEK guard)
│   │   ├── db/             # Bundled SQLite WAL, VACUUM INTO pre-migration backup, FK checks
│   │   ├── permissions/    # 13-domain PermissionManager, atomic ApprovalQueue, anchored AuditLogger
│   │   ├── settings/       # Typed validated AppSettings persisted in SQLite
│   │   ├── notifications/  # Persistent inbox (in_app_enabled), quiet-hours & native alert gating
│   │   ├── files/          # Safe path normalization (blocks ../ & escaping symlinks), RAII atomic writes
│   │   ├── jobs/           # Tokio BackgroundJobRunner supervisor + panic Drop guard + SQLite state
│   │   ├── recovery/       # Startup scanner interrupting orphaned active/queued/paused jobs & expiring approvals
│   │   ├── analytics/      # Real SQL/UTC usage_events aggregations (confirmed / estimated / unknown)
│   │   ├── search/         # Safe FTS5 query sanitizer + memory index foundation
│   │   ├── providers/      # Real streaming HTTP/SSE clients (OpenAI, Anthropic, Gemini, OpenRouter, NIM, Ollama, Custom)
│   │   ├── router/         # Capability/context/budget/availability ModelRouter with fallback
│   │   ├── chat/           # Conversations, folders, branching, attachments, saved responses, exports
│   │   ├── memory/         # FTS5-backed editable/deletable memory service
│   │   ├── voice/          # 10-band Goertzel DSP, EnergyVad, WAV encoder, STT/TTS abstractions
│   │   ├── agents/         # Agent Studio, tool-calling AgentRuntime, 7 built-in templates, versioning
│   │   ├── swarms/         # DAG SwarmService, retries, approvals, Agent Rooms
│   │   ├── chains/         # 20-node visual ChainService + NL chain drafting
│   │   ├── computer/       # Isolated ComputerService, approval gates, panic stop/takeover
│   │   ├── browser/        # Isolated multi-tab BrowserService, DOM extraction, atomic downloads
│   │   ├── ecosystem/      # MCP (STDIO + Streamable HTTP), SKILL.md importer, REST/OpenAPI, DevEnv
│   │   ├── productivity/   # Secretary, Communications, Research, Creative Studio, Automation Studio
│   │   └── local_api/      # Opt-in 127.0.0.1-only HTTP/JSON API with Keychain Bearer auth
│   └── tests/              # Real temp-file SQLite persistence, concurrency & M1–M10 acceptance tests
├── crates/juno-cli/        # Local-first `juno` CLI (`status`, `agents`, `tasks`, `audit-verify`, `export`)
├── src-tauri/              # Thin Tauri 2 desktop shell (main, voice-pill, ai-cursor, zero-IPC browser windows)
│   ├── Info.plist          # macOS 14.0+ usage strings
│   ├── Entitlements.plist  # Hardened Runtime (audio-input, apple-events, allow-jit; no App Sandbox)
│   ├── capabilities/       # Least-privilege capability scoped strictly to window "main"
│   ├── icons/              # Generated from docs/assets/juno-mascot.png (icns, PNGs, tray template)
│   └── src/
│       ├── platform/       # #[cfg(target_os = "macos")] atomic SecItemUpdate Keychain & TCC preflights + stub
│       ├── commands/       # Async spawn_blocking #[tauri::command] wrappers + native save dialog
│       ├── logging.rs      # Rotating secret-redacted reload::Layer log + capped panic hook
│       ├── tray.rs         # macOS template menu bar tray icon with live job/approval status
│       └── events.rs       # Lag-resilient bridge (juno://domain-event, juno://events-lagged, OS alerts)
├── src/                    # React 19 + strict TS + Tailwind v4 + Framer Motion + Zustand
└── scripts/generate_icons.py
```

---

## Development & Verification

### Prerequisites
- **Node.js 22+** and **npm**
- **Rust stable** (`rustfmt`, `clippy`)
- **macOS 14+** (for native Keychain, tray template icon, TCC checks, and `.app`/`.dmg` bundling) or Ubuntu 24.04 with Tauri 2 system libraries for local Linux verification (`libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev libasound2-dev libsqlite3-dev`)

### Commands
```bash
npm ci
npm run lint
npm run typecheck
npm run test
npm run build

cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Run desktop app in development
npm run tauri dev

# Build macOS .app + .dmg bundle (on macOS)
npx tauri build --target aarch64-apple-darwin --bundles app,dmg
```

---

## macOS TCC Permissions

Juno is **macOS-only** and runs with Hardened Runtime enabled (no App Sandbox, which is incompatible with global `CGEventTap`, `AXUIElement`, PTY sessions, and MCP STDIO servers).

| Permission | Info.plist / Entitlement / API | When Needed | Status in v0.1.0 |
|---|---|---|---|
| Keychain | `Security.framework` generic passwords (`app.juno.desktop` for user keys; `app.juno.desktop.crypto` for internal DEK) | API keys, tokens, column DEK | Active on macOS (atomic `SecItemUpdate`) |
| Launch at Login | `~/Library/LaunchAgents` plist (`tauri_plugin_autostart::MacosLauncher::LaunchAgent`) | Optional startup launch | Active on macOS (plist, not `SMAppService`) |
| Notifications | `tauri-plugin-notification 2.8.1` (`NSUserNotificationCenter`) | Native desktop alerts & quiet hours | Active on macOS (OS controls delivery/sound) |
| Microphone | `NSMicrophoneUsageDescription` + `com.apple.security.device.audio-input` | Voice push-to-talk & continuous mode | Active on macOS (`cpal` CoreAudio) |
| Speech Recognition | `NSSpeechRecognitionUsageDescription` | Optional Apple `SFSpeechRecognizer` STT | Cloud STT active; local `whisper-rs` behind `local-whisper` flag |
| Input Monitoring | `CGPreflightListenEventAccess` (bool; cannot separate Not Determined vs Denied) | Global `Fn` key push-to-talk (`CGEventTap`) | Active on macOS (`CGRequestListenEventAccess`) |
| Accessibility | `AXIsProcessTrusted` (bool; cannot separate Not Determined vs Denied) | UI element inspection & input synthesis | Active on macOS (`CGEvent` / `osascript`) |
| Screen Recording | `NSScreenCaptureUsageDescription` + `CGPreflightScreenCaptureAccess` (bool) | Screen captures | Active on macOS (`screencapture`) |
| Apple Events | `NSAppleEventsUsageDescription` + `com.apple.security.automation.apple-events` | Explicit app automation | Active on macOS (`osascript`) |

---

## Opening Unsigned / Ad-Hoc CI `.dmg` Builds on macOS 15+ / 26

GitHub Actions builds ad-hoc signed `.app`/`.dmg` bundles (`signingIdentity: "-"`) when Apple Developer signing/notarization secrets are not configured. Because macOS 15 Sequoia removed the right-click → Open Gatekeeper bypass:

1. Drag **Juno.app** from the mounted `.dmg` into `/Applications`.
2. Attempt to open Juno once so macOS registers the quarantine block.
3. Open **System Settings → Privacy & Security**, scroll to **Security**, and click **Open Anyway** next to Juno.
4. *(Alternative CLI)*: `xattr -dr com.apple.quarantine /Applications/Juno.app`

Note: Rebuilding an ad-hoc signed app can reset macOS TCC permissions (Accessibility, Input Monitoring, Screen Recording).

---

## Honest Runtime Limitations

- **Linux dev VM vs. physical Mac:** Pure Rust core services, SQLite/FTS5 persistence, frontend UI, Vitest, Clippy, and Tauri compilation run on Linux, but OS Keychain storage, native menu bar template icons, `LaunchAgent` startup, `Fn` push-to-talk, CoreAudio capture/playback, Accessibility, and `ScreenCaptureKit` are macOS-only and report `Unsupported` / `UnavailableSecretStore` honestly on Linux.
- **Headless macOS CI (`arm64` only today):** GitHub Actions `macos-latest` builds Apple Silicon (`aarch64-apple-darwin`) `.app`/`.dmg` bundles + `SHA256SUMS.txt`, runs workspace tests, `codesign --verify --deep --strict`, and `plutil`. Intel `x86_64`/universal builds are tracked for Phase 10. Interactive TCC grants, Keychain prompts, `LaunchAgent` registration, native `NSSavePanel` sheets, physical `Fn` key behavior, real microphone/speaker audio, and ScreenCaptureKit window compositing require verification on a physical Mac.
- **Notifications plugin limits:** `tauri-plugin-notification 2.8.1` unconditionally reports `PermissionState::Granted` on desktop without querying macOS, dispatches asynchronously via legacy `NSUserNotificationCenter`, and ignores `.silent()`/`.schedule()`. Juno enforces `native_enabled`, local-clock quiet hours, and optional default sound in Rust before calling `.show()`, and macOS System Settings → Notifications → Juno governs real delivery/sound.
- **Privacy invariants:** Log/audit/export secret redaction (`redact_logs`) is an always-on non-disableable security invariant. `local_only_mode` is shown honestly as a read-only `Phase 2` status row because Phase 1 makes zero outbound network requests.
- **Audit chain threat model:** In-DB `audit_chain_head` anchoring and `BEFORE UPDATE`/`DELETE` triggers detect edits, tail truncation, full deletion, and `seq` shifting inside SQLite. An OS-level attacker who drops triggers and rewrites both tables consistently can still forge local history; external anchoring is tracked for Phase 10.
- **Native exports:** Settings and Diagnostics JSON exports use the native OS Save dialog (`save_export_file`) rather than browser `blob:` downloads for `WKWebView` reliability.
- **Supply-chain note:** CI workflow actions currently reference major tags (`@v7`, `@v8`, `@v2`, `@stable`); commit-SHA pinning is tracked for Phase 10 hardening.

---

## Phase 1 Foundation Checklist

- [x] `.gitignore` excluding `.agents/`, build targets, `node_modules/`, `dist/`, SQLite files, and secrets
- [x] App icons (`.icns`, PNG sizes, `.ico`), 22×22/44×44 monochrome menu bar template icons, and ringing-free transparent UI mascot assets generated from `docs/assets/juno-mascot.png`
- [x] 2-crate Cargo workspace (`crates/juno-core`, `src-tauri`) + strict TypeScript `~6.0.2` / ESLint / Vitest / Vite / Tailwind v4 (with class-based `@custom-variant dark`)
- [x] Bundled SQLite + WAL + foreign keys + checksummed forward-only migrations (`0001`, `0002`) + temp-then-rename `VACUUM INTO` backups
- [x] 13-domain `PermissionManager` (strictly dominating `Ask` precedence, RFC3339 expiry, glob/URL matcher), atomic scoped `ApprovalQueue`, anchored append-only SHA-256 `AuditLogger`
- [x] `frame_untrusted` (random nonce + null strip + opening/closing-tag escape + taint), hardened `SecretRedactor`, `ChaCha20-Poly1305` column cipher with isolated DEK namespace
- [x] `RunControlRegistry`, `BackgroundJobRunner` (panic `Drop` guard + cancel-preserving transitions), startup recovery scanner (incl. `queued`/`paused`), RAII `FileService`, `NotificationService`, UTC-accurate `AnalyticsService`, safe FTS5 `SearchService`
- [x] Desktop shell with matte Dark/Light/System themes (WCAG AA tokens), all 16 §2 navigation areas, all 17 §24 settings sections (8 built & runtime-wired with 2 honest read-only Privacy status rows; 9 honest Phase N views), dynamic user-remappable in-app shortcuts, dynamic `reload::Layer` log level (`RUST_LOG` precedence disclosed), `GlobalSearchModal`, focus-trapped modals, `NotificationDrawer`, `RightPanel`, `ErrorBoundary`, and `AsyncView`
- [x] GitHub Actions CI (`frontend`, `rust-linux`, `macos-build` `.dmg` + `SHA256SUMS.txt` artifact, draft tag `release` with `sha256sum -c`)
