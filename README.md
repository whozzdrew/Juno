# Juno

Juno is a local-first AI desktop assistant targeting **macOS** (`arm64`, macOS 14.0+), built with **Tauri 2**, **React 19 + strict TypeScript**, **Tailwind CSS v4**, **Framer Motion**, **Rust**, and bundled **SQLite + FTS5**.

> **Current status: Phase 1 (Foundation) complete.**
> Unbuilt sections (Phases 2–9) appear in navigation with honest `Available in Phase N` views and **no fake controls, mock chats, or simulated metrics**.

---

## Architecture

Juno is organized as a clean 2-crate Rust workspace paired with a strict React/TypeScript SPA:

```text
Juno/
├── crates/juno-core/       # Pure Rust core services (zero Tauri/GTK/AppKit deps)
│   ├── migrations/         # Forward-only checksummed SQLite + FTS5 schema (0001_p1_foundation.sql)
│   ├── src/
│   │   ├── error.rs        # Structured AppError envelope
│   │   ├── events.rs       # Decoupled EventBus trait + broadcast impl
│   │   ├── platform.rs     # Honest capability descriptors & PlatformBridge trait
│   │   ├── run_control.rs  # CancellationToken + pause/resume + user takeover registry
│   │   ├── security/       # frame_untrusted (nonce + taint), SecretRedactor, ChaCha20-Poly1305
│   │   ├── credentials/    # SecretStore trait (write-only over IPC) + honest fallbacks
│   │   ├── db/             # Bundled SQLite WAL, VACUUM INTO pre-migration backup, FK checks
│   │   ├── permissions/    # 13-domain PermissionManager, 7-category ApprovalQueue, hash-chained AuditLogger
│   │   ├── settings/       # Typed validated AppSettings persisted in SQLite
│   │   ├── notifications/  # Persistent inbox, unread count, read/dismiss
│   │   ├── files/          # Safe path normalization (blocks ../ & escaping symlinks), atomic writes
│   │   ├── jobs/           # Tokio BackgroundJobRunner supervisor + SQLite state
│   │   ├── recovery/       # Startup scanner resetting orphaned active jobs & expiring approvals
│   │   ├── analytics/      # Real SQL usage_events aggregations (confirmed / estimated / unknown)
│   │   └── search/         # Safe FTS5 query sanitizer + memory index foundation
│   └── tests/              # Real temp-file SQLite persistence & security tests
├── src-tauri/              # Thin Tauri 2 desktop shell
│   ├── Info.plist          # macOS 14.0+ usage strings
│   ├── Entitlements.plist  # Hardened Runtime (audio-input, apple-events, allow-jit; no App Sandbox)
│   ├── capabilities/       # Least-privilege capability scoped strictly to window "main"
│   ├── icons/              # Generated from docs/assets/juno-mascot.png (icns, PNGs, tray template)
│   └── src/
│       ├── platform/       # #[cfg(target_os = "macos")] Keychain & TCC preflights + non-macOS stub
│       ├── commands/       # Thin #[tauri::command] wrappers per domain
│       ├── logging.rs      # Rotating secret-redacted tracing log + panic hook
│       ├── tray.rs         # macOS template menu bar tray icon with live job/approval status
│       └── events.rs       # Bridges juno-core EventBus -> Tauri emit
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

| Permission | Info.plist / Entitlement | When Needed | Status in Phase 1 |
|---|---|---|---|
| Keychain | `Security.framework` generic passwords (`app.juno.desktop`) | API keys, tokens, column DEK | Active on macOS |
| Microphone | `NSMicrophoneUsageDescription` + `com.apple.security.device.audio-input` | Voice push-to-talk & continuous mode | Planned (Phase 3) |
| Speech Recognition | `NSSpeechRecognitionUsageDescription` | Optional Apple `SFSpeechRecognizer` STT | Planned (Phase 3) |
| Input Monitoring | `CGPreflightListenEventAccess` | Global `Fn` key push-to-talk (`CGEventTap`) | Preflight only (Phase 3) |
| Accessibility | `AXIsProcessTrusted` | UI element inspection & input synthesis | Preflight only (Phase 6) |
| Screen Recording | `NSScreenCaptureUsageDescription` | `ScreenCaptureKit` captures | Preflight only (Phase 6) |
| Apple Events | `NSAppleEventsUsageDescription` + `com.apple.security.automation.apple-events` | Explicit app automation | Entitlement ready (Phase 6) |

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

- **Linux dev VM vs. physical Mac:** Pure Rust core services, SQLite/FTS5 persistence, frontend UI, Vitest, Clippy, and Tauri compilation run on Linux, but OS Keychain storage, native menu bar template icons, `Fn` push-to-talk, CoreAudio capture/playback, Accessibility, and `ScreenCaptureKit` are macOS-only and report `Unsupported` / `UnavailableSecretStore` honestly on Linux.
- **Headless macOS CI:** GitHub Actions `macos-latest` verifies compilation of `#[cfg(target_os = "macos")]` code, unit tests, `.app`/`.dmg` bundling, `codesign --verify --deep --strict`, and `Info.plist` validity. Interactive TCC grants, physical `Fn` key behavior, real microphone/speaker audio, and ScreenCaptureKit window compositing require verification on a physical Mac.

---

## Phase 1 Foundation Checklist

- [x] `.gitignore` excluding `.agents/`, build targets, `node_modules/`, `dist/`, SQLite files, and secrets
- [x] App icons (`.icns`, PNG sizes, `.ico`), 22×22/44×44 monochrome menu bar template icons, and transparent UI mascot assets generated from `docs/assets/juno-mascot.png`
- [x] 2-crate Cargo workspace (`crates/juno-core`, `src-tauri`) + strict TypeScript `~6.0.2` / ESLint / Vitest / Vite / Tailwind v4
- [x] Bundled SQLite + WAL + foreign keys + checksummed forward-only migrations + `VACUUM INTO` pre-migration backup
- [x] 13-domain `PermissionManager`, 7-category fail-closed `ApprovalQueue`, SHA-256 hash-chained `AuditLogger`
- [x] `frame_untrusted` (random nonce + closing-tag escape + taint), `SecretRedactor`, `ChaCha20-Poly1305` column cipher
- [x] `RunControlRegistry`, `BackgroundJobRunner`, startup recovery scanner, `FileService`, `NotificationService`, `AnalyticsService`, safe FTS5 `SearchService`
- [x] Desktop shell with matte Dark/Light/System themes, all 16 §2 navigation areas, all 17 §24 settings sections (8 live, 9 honest Phase N), `Cmd+K` Command Launcher, `Cmd+Shift+F` FTS5 Global Search, Notification Center, Right Inspector, ErrorBoundary, and `AsyncView`
- [x] GitHub Actions CI (`frontend`, `rust-linux`, `macos-build` `.dmg` artifact, draft tag `release`)
