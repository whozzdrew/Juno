# Step 0 Survey Handoff — macOS Native, Tauri 2, Frontend & CI (`spec_miner_survey_macos`)

**Date:** 2026-12-19  
**Role:** Read-only Specification Miner  
**Target Platform:** macOS only (`macos-latest` CI; dev VM is Linux x86_64 with `rustc 1.100.0`, `cargo 1.100.0`, `node v22.23.5`, `npm 12.2.2`, no `webkit2gtk`)  
**Scope:** Exact verified versions, APIs, configuration schemas, constraints, and CI strategy for **Juno** (`docs/SPEC.md`).

> **Note on verification method:** `read_url_content` failed with DNS lookup error inside the sandbox, so all external verification used `google_search` against live December 2026 sources (crates.io, docs.rs, npmjs, Snyk, GitHub Issues/Releases/Changelogs, v2.tauri.app, Apple Developer Docs, lib.rs). Items whose exact patch version could not be confirmed from snippets are explicitly marked **Unverified** under Caveats and in the tables.

---

## 1. Observation

### 1.1 Local Dev VM Environment
Executed `rustc --version && cargo --version && node --version && npm --version` in `/home/antigravity/whozzdrew/Juno`:
- `rustc 1.100.0 (0ef1bc386 2026-11-09)`
- `cargo 1.100.0 (3acc79c0c 2026-11-05)`
- `node v22.23.5`
- `npm 12.2.2`
- Repo root currently contains only `.agents/`, `.git/`, and `docs/SPEC.md`.

### 1.2 Authoritative Inputs Read
- `.agents/teamwork/ORIGINAL_REQUEST.md` (16 lines)
- `docs/SPEC.md` (182 lines; sections 1–29 + Project decisions)

### 1.3 Verified Tauri 2 Core, Plugins & Config (Dec 2026)
- `tauri`: **`2.13.1`** (`v2.tauri.app/release/`, Dec 12, 2026; `tauri v2.13.0` also on crates.io dependencies page). Note `3.0.0-alpha.*` exists — stay on `2.x` stable.
- `tauri-build`: **`2.8.1`** (crates.io, Dec 12, 2026; `tauri 2.13.0` depends on `^2.8.0`).
- `@tauri-apps/api`: **`2.13.0`** (npmjs, Nov 28, 2026). Tauri CLI rejects builds if `tauri` (Rust) and `@tauri-apps/api` (JS) have mismatched major/minor versions (`tauri-apps/tauri#14875`).
- `@tauri-apps/cli`: **`2.13.0` / `2.13.1`** (`tauri.app/release/@tauri-apps/cli/v2.13.0/`, `@tauri-apps/cli-linux-x64-musl@2.13.1` Dec 12, 2026; `3.0.0-alpha.7` exists — do not use).
- **`macos-private-api` change in Tauri 2.12+**: Per `tauri/packages/api/CHANGELOG.md` and `v2.tauri.app/release/tauri/v2.12.1/` (Sep 30, 2026, `#16166`): *"The macos-private-api feature flag / macOSPrivateAPI tauri.conf.json value is no longer required to use transparency or fullscreen on macOS."*
- **Tauri 2.12.0 new APIs**: Added `exit()` to `@tauri-apps/api/app` (`core:app:allow-exit`) and `Window::set_fullscreen_on_monitor` / `WebviewWindow::set_fullscreen_on_monitor` (`core:window:allow-set-fullscreen-on-monitor`).
- **Tauri Cargo features**: `tray-icon` (`tray-icon = ["dep:tray-icon"]` in `tauri/crates/tauri/Cargo.toml`), plus `image-png` (needed for PNG tray icon / `icon_as_template(true)`). Note `tauri-apps/tauri#16250` (Oct 2026): CLI 2.12 merges `tauri` features from every target table, so avoid putting macOS-only `tauri` features expecting Linux to ignore them.
- **Official Tauri v2 plugins** (crates.io):
  - `tauri-plugin-dialog`: **`2.9.0`** (npm `@tauri-apps/plugin-dialog` **`2.9.0`**, Nov 30, 2026)
  - `tauri-plugin-fs`: **`2.8.0`** (Nov 30, 2026; **MSRV Rust 1.94**)
  - `tauri-plugin-shell`: **`2.6.0`** (Oct 27, 2026; **MSRV Rust 1.90**)
  - `tauri-plugin-notification`: **`2.8.1`** (Nov 10, 2026; **MSRV Rust 1.90**)
  - `tauri-plugin-global-shortcut`: **`2.4.1`** (Oct 10, 2026; **MSRV Rust 1.90**; desktop-only)
  - `tauri-plugin-clipboard-manager`: **`2.5.0`** (crates.io search, Dec 4, 2026; ACL prefix is `clipboard-manager:*`, not `clipboard:*`)
  - `tauri-plugin-autostart`: **`2.5.1`** (Oct 27, 2025; desktop-only)
  - `tauri-plugin-opener`: **`2.7.3`** (MSRV Rust 1.90)
  - `tauri-plugin-updater`: **`2.14.1`** (Oct 27, 2026; note `tauri#12799` historic macOS temp unpack bug in 2.2.x)
  - (`@tauri-apps/plugin-os`: **`2.4.0`**, Sep 26, 2026; `tauri-plugin-process`: **`2.4.0`**, Sep 26, 2026; `tauri-plugin-single-instance` must be registered FIRST on `tauri::Builder`.)
- **`tauri.conf.json` `bundle.macOS` schema** (`v2.tauri.app/reference/config/`): `dmg`, `entitlements`, `exceptionDomain`, `files`, `frameworks`, `hardenedRuntime`, `infoPlist`, `minimumSystemVersion`, `providerShortName`, `signingIdentity`. Note `identifier` cannot remain `com.tauri.dev`. Custom `Info.plist` is supported via both `src-tauri/Info.plist` and `bundle.macOS.infoPlist` (`#14108`, `v2.tauri.app/release/core/`).
- **Capabilities & ACL** (`v2.tauri.app/security/capabilities/`, `v2.tauri.app/reference/acl/core-permissions/`):
  - Windows matching multiple capability files merge their permissions.
  - `core:window:allow-set-ignore-cursor-events` is **NOT** included in `core:window:default` and must be granted explicitly if called from JS (or call `set_ignore_cursor_events(true)` from Rust `setup`).
  - `core:window:allow-start-dragging` is required for `data-tauri-drag-region`.
  - `shell:allow-execute` requires explicit command + arg scopes. Use `opener` instead of `shell` for opening files in Finder / URLs in browser.
  - `fs` scopes use placeholders (`$HOME`, `$APPDATA`, `$DOCUMENT`, `$DOWNLOAD`, `$RESOURCE`, `$TEMP`) with `**` globbing.

### 1.4 Verified macOS Native Rust Crates & APIs
- **Apple / `objc2` ecosystem** (aligned with Tauri 2.13's `objc2-foundation 0.3.2`):
  - `objc2`: `0.6.5`; `objc2-app-kit`: `0.3.2`; `objc2-core-graphics`: `0.3.2`; `objc2-core-foundation`: `0.3.2`; `objc2-avf-audio`: `^0.3.2`; `objc2-av-foundation`: `^0.3.2`; `objc2-screen-capture-kit`: `^0.3.2`; `objc2-speech`: `^0.3.2`; `objc2-core-media`: `^0.3.2`; `block2`: `0.6.2`.
  - Classic CoreFoundation/CoreGraphics crates: `core-graphics`: `0.25.0` (May 26, 2025, has `event.rs`, `display.rs`, `window.rs`); `core-foundation`: `0.10.1`.
- **Fn key / Input Monitoring / Accessibility**:
  - `kCGEventFlagMaskSecondaryFn` = `0x800000` (verified in `objc2-core-graphics` `CGEventTypes.rs:187` and `rustdesk/rustdesk#16953`, Nov 10, 2026: real `Ctrl+Right` carries `0xA40101` containing `SecondaryFn`, macOS Spaces bindings mask `0x840000 = Control | SecondaryFn`).
  - Input Monitoring TCC (`kTCCServiceListenEvent`, macOS 10.15+): `CGPreflightListenEventAccess() -> Bool` (silent check) and `CGRequestListenEventAccess() -> Bool` (prompts user). Accessibility TCC: `AXIsProcessTrusted` / `AXIsProcessTrustedWithOptions`.
  - Fn/Globe key conflicts: macOS System Settings maps Globe/Fn to Dictation, Emoji & Symbols, or Input Source switching; `Fn+E` opens Emoji picker, `Fn+D` starts Dictation. See also `ghostty-org/ghostty#11893` (Mar 2026) reporting Fn/Globe quirks.
- **Keychain**:
  - `security-framework`: **`3.7.0`** (Feb 19, 2026).
  - `keyring`: **`3.6.2`** (Mar 2025; wrapper evolved to `keyring-core` + store crates in 2026).
  - `apple-native-keyring-store`: **`1.0.0`** (Nov 22, 2026; depends on `security-framework ^3.7`, `keyring-core >=0.7`). Two features: `keychain` (legacy macOS keychain — works for non-provisioned / ad-hoc signed / CLI apps) and `protected` (Apple Protected Data / iCloud / biometrics — **returns `PlatformError -34018 A required entitlement isn't present` on apps without a provisioning profile**).
- **Audio capture & playback**:
  - `cpal`: **`0.18.2`** (Aug 16, 2026). On Linux, links `libasound.so.2` by default (so gate behind `#[cfg(target_os = "macos")]` or feature flag!).
  - `rodio`: **`0.22.2`** (Mar 5, 2026; uses `cpal` + `symphonia`/`hound`). Companion crates: `rodio_tap` `0.3.0` (Oct 8, 2026), `rodio_playback_position` `0.2.0` (Mar 26, 2026).
- **STT**:
  - Apple Speech framework: `objc2-speech` (`^0.3.2`) or `speech` (`0.10.0`, lib.rs `SFSpeechRecognizer` safe bindings).
  - `whisper-rs`: **`0.16.0`** (`whisper-rs-sys 0.15.0`, Rust 1.88+, requires C++ toolchain + `cmake` to compile vendored `whisper.cpp`; Metal auto-enabled on Apple Silicon arm64; Intel `x86_64-apple-darwin` needs Metal disabled).
- **TTS**:
  - `avspeechsynthesizer-rs`: **`0.2.0`** (docs.rs: safe macOS bindings for `AVSpeechSynthesizer`, voices, utterances, lifecycle, `write(_:toBufferCallback:)`, synthesis markers).
  - Historic macOS caveat noted on SO#25965601: `AVSpeechSynthesizer` buffer writes / voice lookup had quirks on older macOS (Ventura) requiring fallback testing against `NSSpeechSynthesizer` / `say`.
  - GitHub Actions `macos-15`/`macos-latest` runners **do NOT include optional Enhanced/Premium macOS voices** (e.g. Ava, Zoe, Samantha Enhanced, Karen Premium, Moira Enhanced, Tessa Enhanced) — `actions/runner-images#12320` (Jun 2025) confirmed they won't be preinstalled (>10 GB + licensing restrictions).
- **Screen Capture & Computer Control**:
  - **`CGWindowListCreateImage` is deprecated in macOS 15.0+** and reported broken/returning gray images on macOS 27 beta 4 (Apple Developer Forums, `trycua/cua#870`).
  - `screencapturekit`: **`12.0.2`** (Dec 9, 2026; MSRV 1.82; uses `apple-cf 0.12`; cumulative features `macos_13_0`, `macos_14_0` for `SCScreenshotManager::capture_image` + picker, `macos_14_2`, `macos_14_4`, `macos_15_0` for recording/HDR/mic, `macos_15_2`). Purely TCC-gated: no code-signing entitlement grants screen capture access.
  - `xcap`: **`0.9.11`** (Nov 28, 2026; uses ScreenCaptureKit on macOS; supports `captures_cursor`, `excludes_own_windows`, `OutputSize::Logical`).
  - macOS 26 (Tahoe) caveats (`trycua/cua#870`): (a) requires a proper `.app` bundle (not a plain executable) to appear in System Settings → Privacy & Security → Screen & System Audio Recording; (b) `NSWindow.sharingType = .none` no longer excludes a window from ScreenCaptureKit on macOS 15+ (Apple Developer Forums); (c) Apple Virtualization Framework VMs running macOS 26 Tahoe fail to composite app windows into captured framebuffers (host hardware Macs work properly).
  - `accessibility-sys`: **`0.2.0`** (Mar 22, 2025).
  - `enigo`: **`0.6.1`**. Known bug (`rustdesk/rustdesk#16953`, Nov 2026): Enigo strips `kCGEventFlagMaskSecondaryFn` (`0x800000`) and `NumericPad` from injected arrow keys, breaking `Ctrl+Left/Right` Space switching on macOS.
  - `NSWorkspace.sharedWorkspace.runningApplications` / `NSRunningApplication.activateWithOptions`: `NSApplicationActivateIgnoringOtherApps` was deprecated in macOS 14 and is a no-op; use `activateWithOptions(0)` (SO#80023281, Dec 16, 2026), noting macOS 14+ restricts forcibly stealing focus from the frontmost app.
- **Floating Windows & Panels**:
  - `tauri-nspanel`: **`2.1`** (`github.com/ahkohd/tauri-nspanel`, branch `v2.1`, `tauri_panel!`, `PanelBuilder`, `PanelLevel::Floating`, `is_floating_panel`, `can_become_key_window`). Used in production by Handy, screenpipe, Vibe, Cap, Openless, Coco, Overlayed.
  - `ActivationPolicy::Accessory` hides Dock icon, but **can cause `tauri-plugin-dialog` alerts to open behind other windows** (r/tauri, Oct 17, 2026). Template menu bar tray icons: 22×22 px white + transparent PNG with `icon_as_template(true)`.
  - `set_ignore_cursor_events(true)` works natively on Tauri v2 windows (no plugin required); irreversible via mouse clicks, so always keep a shortcut/tray/timeout escape hatch.
- **Built-in Browser**:
  - Tauri 2 multi-webview (`window.add_child` / `WebviewBuilder`) is **still `unstable`** (`tauri = { features = ["unstable"] }`; `v2.tauri.app/reference/javascript/api/namespacewebview/`) with open issues around drag-drop (`#9973`), white load (`#10011`), positioning (`#10420`, `#11170`), overlap (`#9798`).
  - `new WebviewWindow(...)` (one `WKWebView` per window) is **stable** without `unstable`.
  - **CDP / Playwright**: `WKWebView` does **NOT** expose Chrome DevTools Protocol (only Windows WebView2 does; `srsholmes/tauri-playwright`, `Haprog/tauri-cdp`). Embedding CEF costs ~170 MB+ (`getatrium.dev`, May 2026). Third-party `tauri-plugin-playwright` `0.3.0` (Jun 2026) embeds a custom control server for E2E testing, not real CDP.
- **Developer Environment & DB**:
  - `portable-pty`: **`0.9.0`** (Feb 11, 2025; POSIX `openpty` on macOS). Only known issue (`wezterm#8338`, Nov 2026) is Windows `WinChildKiller::kill()` inversion — does not affect macOS.
  - `rusqlite`: **`0.43.0`** (Nov 15, 2026; edition 2024, `libsqlite3-sys ^0.40.0`; `bundled` feature compiles SQLite with FTS5 + JSON1; use WAL mode).
- **Core Backend Crates**:
  - `reqwest`: **`0.13.5`** (default TLS switched from OpenSSL/`native-tls` to **`rustls` (`aws-lc-rs`)**; feature `rustls-tls` renamed to `rustls`).
  - `tokio`: **`1.54`** (cited Dec 8, 2026).
  - `thiserror`: **`2.0.20`** (Aug 2026).

### 1.5 Verified Frontend Packages (Dec 2026)
- `react` / `react-dom`: **`19.2.8`** (also `19.3.0`/`19.3.1` noted Oct–Nov 2026; `@types/react` `^19.3.0`, `@types/react-dom` `^19.3.0`).
- `vite`: **`8.4.2`** (Rolldown bundler replaces esbuild/rollup in Vite 8); `@vitejs/plugin-react`: **`6.1.1`**.
- `typescript`: **`7.0.2`** (native Go compiler, GA Jul 8, 2026; `7.1` beta). **CRITICAL:** `typescript` 7.0 ships **no programmatic compiler API**, so **`typescript-eslint` fails `npm install` with `ERESOLVE` on TS 7.0!** (`zenn.dev/finatext`, Oct 22, 2026; `iws.io`, Nov 18, 2026). `typescript-eslint` requires **`typescript ~6.0.2`**; alternatively **Biome** or **Oxlint** (Vite 8 template default) work with TS 7.
- `tailwindcss`: **v4** (Oxide Rust engine) + `@tailwindcss/vite` (note CVE-2026-112947 entry referencing `tailwindcss-vite 4.3.4` — verify latest patched 4.x patch).
- `framer-motion`: **`15.0.3`** (Dec 15, 2026; rebranded `motion`, import `motion/react` or `framer-motion`).
- `@xyflow/react`: **React Flow 13** major release shipped Nov 16, 2026 (layered CSS; exact patch unverified — check on install).
- `recharts`: **`3.10.1`**.
- `zustand`: **`5.0.15`**.
- `lucide-react`: **`1.94.0`** (Dec 17, 2026).
- `react-markdown`: **`10.1.0`**; `remark-gfm`: **`4.0.1`**; `remark-math`: **`6.0.0`**; `rehype-katex`: **`7.0.1`**.
- `shiki`: **`4.6.1`** (Dec 7, 2026).
- Document generation:
  - `docx`: **`9.16.2`** (Nov 29, 2026)
  - `jspdf`: **`4.2.1`** (Mar 17, 2026); `pdf-lib`: **`1.17.1`**
  - **`exceljs`**: **`4.4.0`** — **AVOID `xlsx` (SheetJS on npm)**, frozen at `0.18.5` (2022-03-24) with two unpatched high-severity advisories (`CVE-2023-30533`, `CVE-2024-22363`).
  - `pptxgenjs`: **`4.0.1`**
- `@xterm/xterm`: **`6.0.0`** (stable; `6.1.0-beta.*` are prerelease).

### 1.6 Verified GitHub Actions CI Details (Dec 2026)
- **`macos-latest` IS `macos-26` (Tahoe, `arm64`)** as of June 2026 (`actions/runner-images#14167`, `blog.github.com/changelog/2026-10-01-github-actions-macos-14-runner-image-retirement/`). `macos-15` (Sequoia, `arm64`, Xcode 16.x) remains available until proposed retirement **Nov 29, 2027** (`actions/runner-images#15456`). `macos-14` is retired.
- **macOS Gatekeeper & signing**: Apple Silicon refuses to execute completely unsigned binaries. Setting `bundle.macOS.signingIdentity: "-"` in `tauri.conf.json` produces ad-hoc signatures when `APPLE_SIGNING_IDENTITY` env var is absent, and is overridden automatically when `APPLE_SIGNING_IDENTITY` is set in CI (`ytyng.com`, Jul 2026). **macOS 15 Sequoia removed the right-click → Open Gatekeeper bypass**; ad-hoc/unsigned downloads require System Settings → Privacy & Security → Open Anyway (or `xattr -dr com.apple.quarantine /Applications/Juno.app`). Full notarization uses `xcrun notarytool` (`altool` retired Nov 2023), Hardened Runtime enabled, and 6 individual secrets (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`) — never combine secrets into one blob.
- **Entitlements required under Hardened Runtime**:
  - `com.apple.security.device.audio-input = true` (without it, macOS silently prevents mic permission prompts — `openchamber#669`, `deepseek-harness#8078`).
  - `com.apple.security.automation.apple-events = true` (required for AppleScript / `osascript` / System Events under Hardened Runtime — `claude-code#52712`).
  - `com.apple.security.cs.allow-jit = true` (minimal exception only if embedded JIT/scripting or arm64 runtime requires it; test with Hardened Runtime on).
  - Do **NOT** enable App Sandbox (`com.apple.security.app-sandbox`) — incompatible with global `CGEventTap`, `AXUIElement`, arbitrary PTY, `osascript`, and MCP stdio servers.
- **Action versions (late 2026)**:
  - `actions/checkout@v6` (Jun 2026 tutorial; `v7` also referenced Jul 2026)
  - `actions/setup-node@v6` (`node-version: '22'`, `cache: 'npm'`)
  - `dtolnay/rust-toolchain@stable` (prefer commit SHA + explicit `toolchain` when job holds signing secrets)
  - `Swatinem/rust-cache@v2`
  - `actions/upload-artifact@v7` / `actions/download-artifact@v8` (note `v4` is older)
  - `softprops/action-gh-release@v3` (**v2 is EOL** — final v2 release no longer maintained; `v3` current, or use `gh release create --draft` with `permissions: contents: write`)
  - `tauri-apps/tauri-action@v0` (pin full commit SHA if passing Apple signing secrets)

---

## Features Discovered

| # | Category | Feature | Description | Inputs | Outputs | Error Behavior | Discovered Via |
|---|---|---|---|---|---|---|---|
| 1 | Tauri 2 Core | Core runtime + CLI parity | `tauri 2.13.1`, `tauri-build 2.8.1`, `@tauri-apps/api 2.13.0`, `@tauri-apps/cli 2.13.0/2.13.1` | Cargo.toml + package.json | Native WKWebView app + `.app`/`.dmg` | CLI fails build on major/minor mismatch (`tauri#14875`) | crates.io, npmjs, `v2.tauri.app/release/` |
| 2 | Tauri 2 Core | Native macOS transparency & fullscreen (no private API) | As of Tauri 2.12.0/2.12.1 (`#16166`), `macos-private-api` / `macOSPrivateApi` is no longer required for window transparency or fullscreen | Window config `transparent: true`, `decorations: false` | Transparent `NSWindow` + `WKWebView` | Historic pre-2.12 builds lost transparency after bundling (`#13415`) | `v2.tauri.app/release/tauri/v2.12.1/` |
| 3 | Tauri 2 Core | Multi-monitor fullscreen & built-in app exit | Tauri 2.12.0 adds `set_fullscreen_on_monitor` and `@tauri-apps/api/app` `exit()` | Physical position / exit call | Fullscreen on target monitor / clean exit | Needs `core:window:allow-set-fullscreen-on-monitor` / `core:app:allow-exit` | `tauri/packages/api/CHANGELOG.md` |
| 4 | Tauri 2 Core | Menu bar tray icon | `tauri` Cargo features `tray-icon` + `image-png`; template icon 22×22 white+alpha with `icon_as_template(true)` | PNG bytes, menu items | Native macOS status item | Avoid target-specific `tauri` features (`#16250` merges across tables) | `v2.tauri.app/learn/system-tray/`, `tauri/Cargo.toml` |
| 5 | Tauri 2 Plugins | Official plugin suite | `dialog 2.9.0`, `fs 2.8.0` (MSRV 1.94), `shell 2.6.0` (1.90), `notification 2.8.1` (1.90), `global-shortcut 2.4.1` (1.90), `clipboard-manager 2.5.0`, `autostart 2.5.1`, `opener 2.7.3` (1.90), `updater 2.14.1` | Rust crate + matching npm package + ACL capability grant | Native OS dialogs, scoped FS, notifications, hotkeys, clipboard, login item, open-in-app, updates | Runtime `Command ... not allowed by ACL` if capability missing; `shell:allow-execute` silent/rejected without arg scope | crates.io, npmjs, `skillsdirectory.com/stuffbucket-tauri-plugins` |
| 6 | Tauri 2 Bundle | `bundle.macOS` & `Info.plist` | Supports `dmg`, `entitlements`, `exceptionDomain`, `files`, `frameworks`, `hardenedRuntime`, `infoPlist`, `minimumSystemVersion`, `providerShortName`, `signingIdentity` | `src-tauri/tauri.conf.json`, `Info.plist`, `Entitlements.plist` | Signed/ad-hoc `.app` + `.dmg` | Default `com.tauri.dev` identifier rejected by `tauri build`; `minimumSystemVersion` defaults to `10.13` (set `"14.0"` for `SCScreenshotManager`) | `v2.tauri.app/reference/config/`, `v2.tauri.app/release/core/` |
| 7 | Tauri 2 Bundle | Ad-hoc + optional Developer ID signing | `signingIdentity: "-"` enables ad-hoc signing; `APPLE_SIGNING_IDENTITY` env var overrides it in CI | `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | Ad-hoc `.dmg` (no secrets) or signed+notarized+stapled `.dmg` | Unsigned fails to launch on Apple Silicon; ad-hoc hits macOS 15 Gatekeeper (no right-click Open bypass) | `ytyng.com`, `docs.librephotos.com` |
| 8 | Tauri 2 Security | Per-window ACL capabilities | Separate capability JSONs for `main`, `voice-pill`, `ai-cursor`, `browser` | `src-tauri/capabilities/*.json` | Least-privilege IPC isolation | Windows matching >1 capability merge permissions; `set_ignore_cursor_events` not in `core:window:default` | `v2.tauri.app/security/capabilities/`, `core-permissions/` |
| 9 | macOS Voice / PTT | `Fn` key global push-to-talk | `CGEventTapCreate` on `CGEventType::FlagsChanged` detecting `kCGEventFlagMaskSecondaryFn` (`0x800000`); `CGPreflightListenEventAccess` / `CGRequestListenEventAccess` + `AXIsProcessTrustedWithOptions` | Global key/flag events | Press/release PTT state events | Fails silently without Input Monitoring (`kTCCServiceListenEvent`) / Accessibility TCC; conflicts with macOS Globe key (Emoji/Dictation/Input Source) | `objc2-core-graphics`, `rustdesk#16953`, Apple Docs |
| 10 | macOS Keychain | Secret storage | `security-framework 3.7.0` or `apple-native-keyring-store 1.0.0` (`features = ["keychain"]`) | service, account, secret string/bytes | Persisted macOS Keychain item | `protected` feature fails with `-34018` on ad-hoc/non-provisioned apps! Use `keychain` feature | crates.io `apple-native-keyring-store`, `security-framework` |
| 11 | macOS Audio | CoreAudio capture + real RMS | `cpal 0.18.2` input device enum + sample callback calculating real RMS normalized `[0,1]` | Selected mic device, sample buffer | PCM audio chunks + throttled RMS levels (30–60 Hz) | Fails without `NSMicrophoneUsageDescription` + `com.apple.security.device.audio-input` (hardened runtime); Linux builds link `libasound` | docs.rs `cpal 0.18.2`, `openchamber#669` |
| 12 | macOS STT | Pluggable `SttProvider` | (1) Cloud OpenAI-compatible `/v1/audio/transcriptions` via `reqwest 0.13.5`; (2) Apple `SFSpeechRecognizer` (`objc2-speech`/`speech 0.10.0`); (3) Optional `whisper-rs 0.16.0` behind feature flag (vendored `whisper.cpp`, Metal on arm64) | Recorded PCM/WAV + language hint | Partial/final transcripts | `whisper-rs` requires `cmake` + C++ toolchain + Rust 1.88+ and disables Metal on `x86_64`; `SFSpeechRecognizer` requires `NSSpeechRecognitionUsageDescription` | docs.rs `whisper-rs`, lib.rs `speech`, `reqwest 0.13.5` |
| 13 | macOS TTS | Feminine voice + real playback amplitude | `avspeechsynthesizer-rs 0.2.0` (`write(_:toBufferCallback:)`) / `say -v ?` + `-o` WAV fallback + `rodio 0.22.2` (`cpal` output device select + RMS-tapping `Source` wrapper) | Text, voice ID, speed, volume, output device | Audio playback + real RMS level stream for Voice Pill | CI runners lack Enhanced/Premium voices (`runner-images#12320`); verify `write(_:toBufferCallback:)` on macOS 15/26 vs `say -o` + `rodio` fallback | docs.rs `avspeechsynthesizer-rs`, `rodio 0.22.2`, `runner-images#12320` |
| 14 | macOS Floating UI | Voice Pill (`NSPanel`) | `tauri-nspanel 2.1` (`github.com/ahkohd/tauri-nspanel`, branch `v2.1`) non-activating floating panel (`is_floating_panel: true`, `PanelLevel::Floating`) | State enum, real RMS amplitude | Always-on-top dark pill that never steals focus | `ActivationPolicy::Accessory` can place `tauri-plugin-dialog` alerts behind windows | `github.com/ahkohd/tauri-nspanel`, r/tauri Oct 2026 |
| 15 | macOS Overlay | AI Cursor click-through overlay | Transparent fullscreen `WebviewWindow` (`set_fullscreen_on_monitor`) with `set_ignore_cursor_events(true)` called from Rust `setup` | Cursor target coordinates, click/highlight events | Visual cursor/highlight overlay passing all mouse/scroll input through | Cannot click overlay to disable; must expose shortcut/tray/stop kill-switch | `v2.tauri.app/reference/acl/core-permissions/`, `tauri.ninja` |
| 16 | macOS Computer Control | Screen capture (`ScreenCaptureKit`) | `screencapturekit 12.0.2` (`async`, `macos_14_0`/`macos_15_0`, `SCScreenshotManager::capture_image`) OR `xcap 0.9.11` | Display / window / app filter | PNG/RGBA framebuffer | `CGWindowListCreateImage` deprecated macOS 15 & broken in macOS 27 beta 4; TCC-only (no entitlement); macOS 26 requires `.app` bundle; `sharingType = .none` ignored on macOS 15+ | crates.io `screencapturekit 12.0.2`, `xcap 0.9.11`, `trycua/cua#870` |
| 17 | macOS Computer Control | Accessibility + Input + App/Window mgmt | `accessibility-sys 0.2.0` (`AXUIElement`), `enigo 0.6.1` / `CGEvent`, `NSWorkspace` (`objc2-app-kit 0.3.2`), `osascript` (System Events) | AX queries, mouse/key/scroll/drag, app bundle ID / bounds | UI tree, synthetic events, launched/resized windows | `enigo` omits `SecondaryFn`/`NumericPad` on arrow keys (`rustdesk#16953`); `NSApplicationActivateIgnoringOtherApps` deprecated macOS 14; AppleEvents requires entitlement + `NSAppleEventsUsageDescription` | docs.rs `enigo 0.6.1`, `accessibility-sys`, SO#80023281, `claude-code#52712` |
| 18 | Built-in Browser | Secondary `WebviewWindow` + optional external CDP | Stable `WKWebView` window (separate from `unstable` `add_child` multi-webview) + optional user-connected Chromium CDP / Playwright | URL, navigation, profile dir, permission grants | Real browser rendering, tab mgmt, `eval`/IPC extraction | `WKWebView` lacks CDP; `iframe` blocked by `X-Frame-Options`/CSP; multi-webview `add_child` still `unstable` with layout/white-load bugs; CEF adds 170 MB+ | `v2.tauri.app/reference/javascript/api/namespacewebview/`, `tauri-plugin-playwright`, `getatrium.dev` |
| 19 | Dev Environment | PTY terminal + SQLite/FTS5 | `portable-pty 0.9.0` + `@xterm/xterm 6.0.0`; `rusqlite 0.43.0` (`bundled` feature) | Shell commands, SQL/FTS5 queries | Interactive terminal, WAL-mode DB + full-text index | `portable-pty 0.9.0` Windows `kill()` bug does not affect macOS | docs.rs `portable-pty`, `rusqlite 0.43.0`, npmjs `@xterm/xterm` |
| 20 | Backend Networking | HTTP/SSE client | `reqwest 0.13.5` (default TLS = `rustls` via `aws-lc-rs`, zero OpenSSL dep) + `tokio 1.54` | HTTP/SSE/multipart requests | Streamed LLM/STT/TTS/MCP responses | Breaking change from 0.12: `rustls-tls` feature renamed to `rustls` | docs.rs `reqwest 0.13.5`, `ramosbugs/oauth2-rs#333` |
| 21 | Frontend Stack | React 19 + Vite 8 + Tailwind v4 + TS/Linter | React `19.2.8`+, Vite `8.4.2` (Rolldown), Tailwind v4 + `@tailwindcss/vite`, `framer-motion 15.0.3`, `@xyflow/react` v13, `recharts 3.10.1`, `zustand 5.0.15`, `lucide-react 1.94.0`, `react-markdown 10.1.0`, `remark-gfm 4.0.1`, `remark-math 6.0.0`, `rehype-katex 7.0.1`, `shiki 4.6.1`, `docx 9.16.2`, `jspdf 4.2.1`, `exceljs 4.4.0`, `pptxgenjs 4.0.1` | `package.json` | Compiled SPA assets (`dist/`) | `typescript 7.0.2` breaks `typescript-eslint` (`ERESOLVE`) — use TS `~6.0.2` with ESLint OR Biome/Oxlint with TS 7; avoid `xlsx` (unpatched CVEs) | npmjs, Snyk, `xyflow.com`, `zenn.dev/finatext` |
| 22 | CI / Release | GitHub Actions `macos-latest` pipeline | `macos-latest` = `macos-26` (Tahoe, `arm64`); `macos-15` (Sequoia, `arm64`) available until Nov 2027. `checkout@v6`, `setup-node@v6`, `Swatinem/rust-cache@v2`, `upload-artifact@v7`, `softprops/action-gh-release@v3` (or `gh release create --draft`) | Push/PR/tag `v*`, optional Apple secrets | Lint/test checks, `.dmg` artifact, draft GitHub Release | `macos-14` retired; `action-gh-release@v2` EOL; pin third-party actions to full commit SHA if using signing secrets | GitHub Changelog Oct 2026, `runner-images#14167/#15456`, `releasepad.io` |

---

## Edge Cases

| # | Feature | Input | Observed Behavior |
|---|---|---|---|
| 1 | `Fn` key PTT (`CGEventTap`) | User presses `Ctrl+Right Arrow` (Spaces shortcut) or Home/End/F-keys | macOS sets `kCGEventFlagMaskSecondaryFn` (`0x800000`) on arrow/nav keys too (`0xA40101`). Must verify `flagsChanged` event + Fn keycode (`63`) and cancel/ignore if paired with another key press (combo guard). |
| 2 | `Fn` key PTT (`CGEventTap`) | Default macOS "Press 🌐 key to" = Emoji / Dictation / Input Source | OS fires Emoji picker or Dictation alongside `flagsChanged`. Must detect/warn in onboarding and provide configurable fallback shortcut via `tauri-plugin-global-shortcut`. |
| 3 | Keychain (`apple-native-keyring-store`) | Using `protected` feature on ad-hoc / unsigned build | Fails with `PlatformError -34018 A required entitlement isn't present`. Must use `keychain` feature instead; use mock store in CI unit tests. |
| 4 | Hardened Runtime + Mic | Signed with Hardened Runtime, missing `com.apple.security.device.audio-input` | macOS silently prevents requesting microphone permission even when `NSMicrophoneUsageDescription` is present. |
| 5 | Hardened Runtime + AppleScript | Signed with Hardened Runtime, missing `com.apple.security.automation.apple-events` | Apple Events / `osascript` to System Events blocked even with `NSAppleEventsUsageDescription`. |
| 6 | ScreenCaptureKit on macOS 26 | Running a bare binary (unbundled) | Prompts for permission and captures if allowed, but never appears in System Settings → Privacy & Security → Screen & System Audio Recording UI (`trycua/cua#870`). Must test inside `.app` bundle. |
| 7 | ScreenCaptureKit on macOS 26 VM | Capturing inside Apple Virtualization Framework VM | Screenshot shows only desktop wallpaper + menu bar; app windows are not composited (`trycua/cua#870`). Real hardware Macs work correctly. |
| 8 | ScreenCaptureKit self-exclusion | Setting `NSWindow.sharingType = .none` on macOS 15+ | Ignored by ScreenCaptureKit on macOS 15+ (Apple Forums). Exclude Juno's windows via `SCContentFilter` instead. |
| 9 | `enigo` arrow keys | Injecting `Ctrl+Left/Right` on macOS | `enigo` strips `kCGEventFlagMaskSecondaryFn` + `NumericPad`, causing macOS to beep instead of switching Spaces (`rustdesk#16953`). Use direct `CGEvent` preserving those flags for arrow shortcuts. |
| 10 | `NSRunningApplication.activate` | Calling deprecated `NSApplicationActivateIgnoringOtherApps` on macOS 14+ | Deprecated no-op; macOS 14+ restricts forcible focus stealing (`SO#80023281`). |
| 11 | `ActivationPolicy::Accessory` | Opening `tauri-plugin-dialog` alert in menu-bar-only mode | Alerts can open behind other apps' windows (r/tauri Oct 2026). Prefer `Regular` Dock mode by default; activate app before showing dialogs in `Accessory` mode. |
| 12 | `universal-apple-darwin` + `whisper-rs` | Building `x86_64-apple-darwin` with Metal auto-enabled | Metal fails/doesn't apply on Intel slice; compile time doubles for universal vs `aarch64-apple-darwin`. Prefer `aarch64-apple-darwin` on PR CI; gate `whisper-rs` behind optional Cargo feature. |
| 13 | Unverified Enhanced voices on CI | Calling `say -v Ava` / `Samantha (Enhanced)` on `macos-latest` | Fails/falls back because GitHub Actions macOS runners only ship minimal default voices (`runner-images#12320`). Dynamically enumerate installed voices at runtime. |
| 14 | `tauri` CLI version skew | `tauri 2.13.x` + `@tauri-apps/api 2.12.x` | Build fails with mismatched major/minor version error (`tauri#14875`). Keep `tauri` and `@tauri-apps/api` (and each plugin pair) on identical major.minor. |
| 15 | `tauri` target-table feature merge | Putting macOS-only `tauri` features in `[target.'cfg(target_os = "macos")'.dependencies]` | Tauri CLI 2.12 merges `tauri` features from every target table (`tauri#16250`). Keep `tauri` features cross-platform clean; isolate native deps (`cpal`, `objc2-*`, `screencapturekit`, `tauri-nspanel`) in `[target.'cfg(target_os = "macos")'.dependencies]`. |
| 16 | `typescript 7.0.2` + `typescript-eslint` | Running `npm install` with TS 7.0 and `typescript-eslint` | Fails with `ERESOLVE` (TS 7.0 Go compiler lacks programmatic API). Pin `typescript ~6.0.2` with ESLint, or use Oxlint/Biome with TS 7. |
| 17 | `xlsx` npm package | Installing `xlsx` for Creative Studio spreadsheets | Pulls `0.18.5` (frozen since 2022) with unpatched `CVE-2023-30533` & `CVE-2024-22363`. Use `exceljs 4.4.0` instead (with file-size guardrails). |
| 18 | macOS 15 Gatekeeper + ad-hoc DMG | User double-clicks downloaded ad-hoc `.dmg` app on Sequoia/Tahoe | Right-click → Open bypass was removed in macOS 15. Users must go to System Settings → Privacy & Security → Open Anyway (or run `xattr -dr com.apple.quarantine`). Document honestly in README/Release notes. |
| 19 | `AVSpeechSynthesizer` offline buffer | Calling `write(_:toBufferCallback:)` on macOS | Historic macOS quirks reported (SO#25965601) — verify in Phase 3 on real macOS/CI; keep `say -o <temp.wav>` → `rodio 0.22.2` RMS-tapping fallback ready. |
| 20 | `browser` webview ACL | Putting `windows: ["*"]` in `default.json` | Grants untrusted remote URLs access to `fs`, `dialog`, `opener`, etc.! Explicitly restrict `default.json` to `["main"]` (and separate minimal capabilities for `voice-pill`, `ai-cursor`). |

---

## 2. Logic Chain

1. **Why macOS-only Cargo gating is mandatory on Linux dev VM:** Observation 1.1 confirms dev VM is Linux with `rustc 1.100.0` (satisfying all plugin MSRVs up to `1.94`) and no `webkit2gtk`. Observation 1.4 confirms `cpal 0.18.2` links `libasound` on Linux and `objc2-*` / `screencapturekit` / `tauri-nspanel` are macOS-only. Therefore: split pure logic (domain models, SQLite via `rusqlite bundled`, HTTP providers via `reqwest 0.13.5 rustls`, orchestration, tests) into a pure Rust core crate (or `#[cfg(not(target_os = "macos"))]` traits/stubs) so `cargo test` passes on Linux, while putting macOS crates under `[target.'cfg(target_os = "macos")'.dependencies]` — keeping `tauri` crate features itself identical across targets (Edge Case 15).
2. **Why `signingIdentity: "-"` + `keychain` feature + `minimumSystemVersion: "14.0"`:** Observation 1.6 shows Apple Silicon rejects completely unsigned binaries and `APPLE_SIGNING_IDENTITY` overrides `"-"`. Observation 1.4 shows `apple-native-keyring-store`'s `protected` feature fails with `-34018` without a provisioning profile, while `keychain` works with ad-hoc signing. `SCScreenshotManager::capture_image` requires macOS 14.0+, so setting `minimumSystemVersion: "14.0"` prevents silent launch crashes on macOS <14.
3. **Why `macos-private-api` can be omitted:** Observation 1.3 proves Tauri `2.12.0+` (`#16166`) dropped the requirement for `macos-private-api` / `macOSPrivateApi` for transparent and fullscreen windows on macOS. Omitting it avoids private-API review/breakage risk.
4. **Why `screencapturekit 12.0.2` (or `xcap 0.9.11`) over `CGWindowListCreateImage`:** Observation 1.4 shows `CGWindowListCreateImage` is deprecated in macOS 15+ and broken (gray output) in macOS 27 beta 4, whereas `screencapturekit 12.0.2` is actively maintained (Dec 9, 2026) and supported on `macos-15`/`macos-26` SDKs.
5. **Why `say -o` + `rodio` fallback alongside `avspeechsynthesizer-rs`:** Observation 1.4 verifies both `avspeechsynthesizer-rs 0.2.0` (`write(_:toBufferCallback:)`) and `rodio 0.22.2`, plus the historic macOS caveat with `AVSpeechSynthesizer` buffer writes and CI runners lacking Enhanced/Premium voices. Routing synthesized audio buffers (from local `AVSpeechSynthesizer` or `say -o` or cloud TTS HTTP stream) through a `rodio` RMS-tapping `Source` gives **100% genuine playback amplitude** AND honors spec §5.4 output-device selection and instant barge-in cancellation.
6. **Why secondary `WebviewWindow` + optional external CDP over `iframe` or `unstable` multi-webview or CEF:** Observation 1.4 confirms `iframe` fails on `X-Frame-Options`, `add_child` multi-webview is still `unstable` with open layout bugs, `WKWebView` lacks CDP, and CEF adds 170 MB+. Secondary `WebviewWindow` delivers a real stable `WKWebView` browser window with zero extra binary bloat; optional user-attached Chrome/Chromium CDP enables full Playwright/DevTools automation without silently accessing private sessions.
7. **Why `typescript ~6.0.2` (with ESLint) OR Biome/Oxlint (with TS 7.0.2):** Observation 1.5 shows `typescript 7.0.2` breaks `typescript-eslint` on `npm install` (`ERESOLVE`). Choosing TS `~6.0.2` with ESLint (or Biome/Oxlint with TS 7.0.2) prevents immediate CI breakage.
8. **Why `exceljs 4.4.0` over `xlsx`:** Observation 1.5 confirms npm `xlsx` is frozen at `0.18.5` with two unpatched high-severity CVEs.
9. **Why `macos-latest` CI note matters:** Observation 1.6 proves `macos-latest` now maps to `macos-26` (Tahoe, `arm64`), NOT `macos-15`! Workflows should either test explicitly on `macos-latest` (and fix any Tahoe SDK issues early) or pin `macos-15` (supported until Nov 2027) if Xcode 16 is needed. Using `softprops/action-gh-release@v3` (or `gh release create --draft`) avoids EOL `v2`.

---

## 3. Caveats

The following exact items could **not** be directly confirmed from December 2026 search snippets and must be checked via `cargo add` / `npm view` / `tauri info` when scaffolding:
1. **Unverified exact npm patch versions** (Rust crates verified, npm mirrors follow same minor): `@tauri-apps/plugin-fs`, `@tauri-apps/plugin-shell`, `@tauri-apps/plugin-notification`, `@tauri-apps/plugin-global-shortcut`, `@tauri-apps/plugin-clipboard-manager`, `@tauri-apps/plugin-autostart`, `@tauri-apps/plugin-opener`, `@tauri-apps/plugin-updater`. (Only `plugin-dialog 2.9.0` and `plugin-os 2.4.0` were directly seen.)
2. **Unverified exact latest crate patch versions**: `serde`, `serde_json`, `uuid`, `chrono`, `anyhow`, `tracing`, `tracing-subscriber`, `macos-accessibility-client`, `keyring-core`, `tokio` exact patch (`1.54` cited from Medium blog, confirm on crates.io).
3. **Unverified exact latest npm versions**: `vitest`, `eslint`, `typescript-eslint`, `katex`, `@xterm/addon-fit`, `@xyflow/react` exact v13.x patch, `tailwindcss` / `@tailwindcss/vite` exact 4.x patch (note CVE-2026-112947 references `4.3.4`), `tailwind-merge` (v3+ needed for Tailwind v4).
4. **Unverified macOS runtime behaviors** (cannot test on Linux dev VM):
   - Whether `AVSpeechSynthesizer::write(_:toBufferCallback:)` works reliably on macOS 15/26 without the Ventura-era quirk from SO#25965601.
   - Exact `kVK_Function` virtual keycode (`63` / `0x3F`) in `CGEventTap` `flagsChanged` events on macOS 26 Tahoe Apple Silicon keyboards (from Apple Carbon `Events.h` prior knowledge; verify on real Mac or log raw keycode!).
   - Exact `WKWebsiteDataStore` profile isolation behavior in Tauri `2.13` `WebviewWindowBuilder` (note: separate `data_directory` works on WebView2/WebKitGTK; macOS `WKWebView` persistent profile API requires `WKWebsiteDataStore(forIdentifier:)` on macOS 14+ — verify how `wry 0.55+` exposes it!).
   - Exact Xcode version preinstalled on `macos-26` (Tahoe) runner image (snippets confirmed `macos-26.0/26.1` SDKs and Xcode 26.x, and Xcode 27.3 on newer `xcode-27` images).
   - `actions/checkout@v6` vs `@v7` and `actions/upload-artifact@v7` exact latest tag stability (`@v6` confirmed in Jun 2026 tutorial; `@v7` observed in Jul 2026 repo audit).
5. **macOS `CGEventTap` / `ScreenCaptureKit` in CI**: GitHub Actions runners are headless and lack interactive TCC grants; CI proves compilation and unit tests, NOT interactive TCC prompts, Fn push-to-talk hardware events, or live screen capture.
6. **Non-verified search result skipped**: An unrelated `offensive-advanced-redteam` result appeared for one query and was discarded.

---

## 4. Conclusion

Juno's macOS + Tauri 2 stack is **ready to scaffold cleanly** with the following recommended, verified baseline:

- **Tauri 2 Core & Plugins (2.x stable, matched major.minor):** `tauri = { version = "2.13", features = ["tray-icon", "image-png"] }` (NO `macos-private-api` needed!), `tauri-build = "2.8"`, `@tauri-apps/api = "~2.13.0"`, `@tauri-apps/cli = "~2.13.0"`. Plugins: `dialog 2.9`, `fs 2.8`, `shell 2.6`, `notification 2.8`, `global-shortcut 2.4`, `clipboard-manager 2.5`, `autostart 2.5`, `opener 2.7` (add `updater 2.14` only when signing keys/endpoint exist).
- **Bundle & Security:** `bundle.targets: ["app", "dmg"]`, `bundle.macOS.minimumSystemVersion: "14.0"`, `bundle.macOS.signingIdentity: "-"`, `bundle.macOS.hardenedRuntime: true`, `Info.plist` with `NSMicrophoneUsageDescription`, `NSSpeechRecognitionUsageDescription`, `NSAppleEventsUsageDescription`, `NSScreenCaptureUsageDescription`, `ITSAppUsesNonExemptEncryption = false`; `Entitlements.plist` with `device.audio-input`, `automation.apple-events`, and minimal `cs.allow-jit` (NO App Sandbox). Strict per-window capabilities (`main`, `voice-pill`, `ai-cursor`; untrusted `browser` URLs get zero privileged capabilities).
- **macOS Native Crates (`[target.'cfg(target_os = "macos")'.dependencies]`):** `objc2 0.6.5`, `objc2-app-kit 0.3.2`, `objc2-core-graphics 0.3.2` (or `core-graphics 0.25.0` + `core-foundation 0.10.1`), `objc2-avf-audio ^0.3.2`, `objc2-speech ^0.3.2`, `screencapturekit 12.0.2` (or `xcap 0.9.11`), `accessibility-sys 0.2.0`, `enigo 0.6.1` (+ direct `CGEvent` for arrow+modifier shortcuts), `cpal 0.18.2`, `rodio 0.22.2`, `apple-native-keyring-store 1.0.0` (`features = ["keychain"]`) or `security-framework 3.7.0`, `tauri-nspanel` (branch `v2.1`), `avspeechsynthesizer-rs 0.2.0` (+ `say -o` fallback). Gate `whisper-rs 0.16.0` behind an off-by-default Cargo feature.
- **Cross-Platform Rust Core:** `rusqlite 0.43.0` (`features = ["bundled"]`), `reqwest 0.13.5` (default `rustls`, zero OpenSSL), `tokio 1.54`, `portable-pty 0.9.0`, `thiserror 2.0.20`, `anyhow`, `serde`, `serde_json`, `chrono`, `uuid`, `tracing`. Keep core services in a pure Rust workspace crate testable on Linux!
- **Frontend:** React `19.2.8`/`19.3.x`, Vite `8.4.2`, `@vitejs/plugin-react 6.1.1`, Tailwind v4 + `@tailwindcss/vite` (latest patched), **either `typescript ~6.0.2` + ESLint + `typescript-eslint` OR `typescript 7.0.2` + Oxlint/Biome**, `framer-motion 15.0.3`, `@xyflow/react` v13, `recharts 3.10.1`, `zustand 5.0.15`, `lucide-react 1.94.0`, `react-markdown 10.1.0`, `remark-gfm 4.0.1`, `remark-math 6.0.0`, `rehype-katex 7.0.1`, `shiki 4.6.1`, `docx 9.16.2`, `jspdf 4.2.1`, **`exceljs 4.4.0`** (NOT `xlsx`), `pptxgenjs 4.0.1`, `@xterm/xterm 6.0.0`.
- **CI:** Separate `lint+typecheck+test` (`ubuntu-latest`, fast/cheap) and `build-macos` (`macos-latest` = `macos-26` arm64; fallback `macos-15` if Tahoe SDK breaks anything). Target `aarch64-apple-darwin` first (add `universal-apple-darwin` on release tags if Intel Mac support is desired). Cache with `actions/setup-node@v6` (`cache: 'npm'`) + `Swatinem/rust-cache@v2`. Upload `.dmg` via `actions/upload-artifact@v7` (or `@v4`). Publish draft releases on `v*` tags via `gh release create --draft` or `softprops/action-gh-release@v3` (NOT v2). Gate Developer ID certificate import + notarization env vars on presence of the 6 individual Apple secrets.

---

## 5. Verification Method

To independently verify every claim once scaffolding starts:
1. **Local Linux checks (no `webkit2gtk` needed):**
   - `rustc --version && cargo --version && node --version && npm --version`
   - `cargo test -p juno-core` (for pure Rust DB/orchestration/provider/FTS5 tests)
   - `npm run lint && npm run typecheck && npm run test`
   - `npm ls --depth=0` (confirm no `ERESOLVE` and no `xlsx` package installed; confirm `@tauri-apps/api` and `tauri` match major.minor)
2. **macOS CI verification (authoritative build check):**
   - Push `.github/workflows/ci.yml` and inspect with `gh run list` and `gh run view <id> --log`
   - Confirm `tauri info` prints matching major.minor for `tauri`, `@tauri-apps/api`, and all plugins
   - Confirm `sw_vers` and `xcodebuild -version` in CI log match expected `macos-26` (or pinned `macos-15`) runner image
   - Confirm `npx tauri build --target aarch64-apple-darwin --bundles app,dmg` emits `.app` and `.dmg`, `codesign --verify --deep --strict` succeeds on ad-hoc/signed `.app`, and `codesign -d --entitlements - <app>` shows expected entitlements (`device.audio-input`, `automation.apple-events`)
   - Confirm `plutil -p <app>/Contents/Info.plist` contains `NSMicrophoneUsageDescription`, `NSSpeechRecognitionUsageDescription`, `NSAppleEventsUsageDescription`, `NSScreenCaptureUsageDescription`, `LSMinimumSystemVersion >= 14.0`
3. **Invalidation conditions:**
   - Any major bump on `tauri` (e.g., 3.0 GA), `typescript-eslint` adding TS 7.1 support, GitHub retiring `macos-15` (proposed Nov 29, 2027) or promoting `macos-27` to `macos-latest`, or runtime tests on real macOS 15/26 hardware contradicting `AVSpeechSynthesizer::write(_:toBufferCallback:)` / `WKWebsiteDataStore` profile assumptions.
