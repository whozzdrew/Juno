# Step 0 Environment, Git/GitHub & Architecture Strategy Survey — Juno

**Summary:** The Linux dev VM (Ubuntu 24.04.5 LTS, x86_64, 4 CPU, 15 GiB RAM, 85 GiB free) already has Rust 1.100.0, Node v22.23.5/npm 12.2.2/pnpm 12.21.0, and **all Tauri 2 Ubuntu 24.04 system dev libraries pre-installed** (contradicting the `ORIGINAL_REQUEST.md` note that `webkit2gtk` is missing), and both `crates.io` and `registry.npmjs.org` are reachable. The GitHub repo `whozzdrew/Juno` is public, empty (unborn `main`), Actions-enabled, and authenticated via `gh` with admin/push access; we recommend a two-crate Cargo workspace (`crates/juno-core` + `src-tauri`) with `npm` (`package-lock.json`), strict `.gitignore` (including `.agents/`), and a 4-job `.github/workflows/ci.yml` targeting `macos-latest` (`macos-26` arm64) for `.app`/`.dmg` artifacts and tag-based draft releases.

---

## 1. Observation

### 1.1 Mandatory Documents Read
- `.agents/teamwork/ORIGINAL_REQUEST.md` (16 lines):
  - Line 4: build Juno (Tauri 2 + React/TS strict + Tailwind + Framer Motion + Rust + SQLite) across all 10 phases and build with GitHub Actions.
  - Line 9: "Target platform: **macOS only**. GitHub Actions must build the macOS app (`.app`/`.dmg`) on `macos-latest` runners. Native macOS code (`Fn` push-to-talk via `CGEventTap`/`flagsChanged`, Keychain, accessibility, screen capture, CoreAudio) must compile in CI. The dev VM is Linux (Rust 1.100, Node 22, without `webkit2gtk` preinstalled), so gate macOS code with `#[cfg(target_os = "macos")]` and keep local checks green where feasible..."
  - Line 10: unbuilt sections show honest "coming in phase N" empty states with no fake controls.
  - Line 11: no voice-pill screenshot provided; follow text ("small dark horizontal pill, subtle row of animated dots, reacting to real audio amplitude").
  - Line 13: repo `whozzdrew/Juno`, empty apart from `docs/SPEC.md`, no commits on `main`; `.agents/` MUST be in `.gitignore`; add `.github/workflows/` running lint/typecheck/tests, building macOS bundle, uploading `.dmg` artifact, draft release on tags, verified green via `gh run list` / `gh run view`.
- `docs/SPEC.md` (182 lines):
  - Line 35: 16 navigation areas — `Home, Chat, Agents, Swarms, Chains, Workflows, Computer, Browser, Communications, Research, Creative Studio, Projects, Skills & MCP, Memory, Analytics, Settings`.
  - Lines 143–144: Tauri 2; React + TS (strict) + Tailwind + Framer Motion; Rust native layer; SQLite + local indexing + file storage; 23 modular core services; "No giant components or monolithic backend files."
  - Lines 146–157: Phases 1–10.
  - Lines 159–168: Non-negotiable rules (§27) and 30 acceptance tests (§28).
  - Line 178: "`macos-latest` (universal or arm64 + x86_64). Fn push-to-talk targets macOS natively."

### 1.2 Local Linux VM Hardware & OS
Commands executed in `/home/antigravity/whozzdrew/Juno`:
- `uname -a`: `Linux devbox 6.18.65 #1-DevBox SMP PREEMPT_DYNAMIC @1795419406 x86_64 x86_64 x86_64 GNU/Linux`
- `/etc/os-release`: `PRETTY_NAME="Ubuntu 24.04.5 LTS"`, `VERSION_CODENAME=noble`
- `nproc`: `4`
- `free -h`: `Mem: 15Gi total, 681Mi used, 14Gi free/available`; `Swap: 8.0Gi total, 0B used`
- `df -h`: `/dev/vda` / `/` (`overlay`): `98G Size, 8.6G Used, 85G Avail, 10% Use%`
- `id`: `uid=1001(antigravity) gid=1001(antigravity) groups=1001(antigravity),27(sudo),990(docker)`
- `sudo -n true`: `PASSWORDLESS_OK`; `/usr/bin/apt-get` and `/usr/bin/sudo` exist (nothing installed during survey).
- Display/extras: `DISPLAY=:99`, `WAYLAND_DISPLAY=<unset>`, `/usr/bin/Xvfb`, `/usr/bin/xvfb-run`, `/usr/bin/google-chrome` (`Google Chrome 158.0.8127.36`), `/usr/bin/docker` (`Docker version 29.10.0, build fdd4b8e`, `docker daemon: RUNNING`).

### 1.3 Toolchains & Build Utilities
| Tool | Path | Version / Status |
|---|---|---|
| `rustc` | `/opt/cargo/bin/rustc` | `rustc 1.100.0 (0ef1bc386 2026-11-09)` |
| `cargo` | `/opt/cargo/bin/cargo` | `cargo 1.100.0 (3acc79c0c 2026-11-05)` |
| `rustup` | `/opt/cargo/bin/rustup` | `RUSTUP_HOME=/opt/rustup`, `CARGO_HOME=/opt/cargo` |
| Active toolchain | `rustup show` | `stable-x86_64-unknown-linux-gnu` |
| Installed Rust targets | `rustup target list --installed` | `x86_64-unknown-linux-gnu` only (no Apple targets installed; `aarch64-apple-darwin` & `x86_64-apple-darwin` are in `rustc --print target-list`) |
| Installed Rust components | `rustup component list --installed` | `cargo`, `clippy`, `rust-docs`, `rust-std`, `rustc`, `rustfmt` (`x86_64-unknown-linux-gnu`) |
| `cargo-tauri` | — | `NOT FOUND` (install via `@tauri-apps/cli` npm devDep instead) |
| `node` | `/opt/nvm/current/bin/node` | `v22.23.5` |
| `npm` / `npx` | `/opt/nvm/current/bin/npm` | `12.2.2` |
| `pnpm` | `/opt/nvm/current/bin/pnpm` | `12.21.0` |
| `yarn` | `/opt/nvm/current/bin/yarn` | `1.22.22` |
| `bun` | `/usr/local/bun/bin/bun` | `1.2.14` |
| `corepack` | `/opt/nvm/current/bin/corepack` | `0.36.0` |
| `python3` | `/opt/pyenv/shims/python3` | `Python 3.12.16` |
| `gcc` / `g++` / `cc` | `/usr/bin/gcc` | `gcc (Ubuntu 13.3.0-6ubuntu2~24.04.1) 13.3.0` |
| `clang` / `clang++` | `/usr/bin/clang` | `Ubuntu clang version 18.1.3 (1ubuntu1)` |
| `cmake` / `ninja` / `make` | `/usr/bin/*` | `cmake 3.28.3`, `ninja 1.11.1`, `GNU Make 4.3` |
| `pkg-config` / `ld` | `/usr/bin/*` | `pkg-config 1.8.1`, `GNU ld 2.42` (`lld` & `mold`: `NOT FOUND`) |
| `curl` / `wget` / `file` / `tar` / `gzip` / `unzip` | `/usr/bin/*` | All installed (`curl 8.5.0`) |
| `sqlite3` CLI | `/opt/android-sdk/platform-tools/sqlite3` | `3.50.6` (note: not `/usr/bin/sqlite3`) |
| `git` | `/usr/bin/git` | `git version 2.56.1` |

Registry HEAD checks (read-only, no downloads):
- `curl -sI --max-time 5 https://index.crates.io/config.json` → `HTTP/2 200`
- `curl -sI --max-time 5 https://registry.npmjs.org/vite` → `HTTP/2 200`
- Note: `read_url_content` failed DNS lookup (`dial tcp: lookup v2.tauri.app on [2001:4860:f802::9b]:53: no such host`).

### 1.4 Linux Dev Libraries (`pkg-config` & `dpkg -l`)
**FOUND (Tauri 2 Ubuntu 24.04 prerequisites are ALL pre-installed):**
- `webkit2gtk-4.1` (`2.52.6`, `libwebkit2gtk-4.1-dev` `2.52.6-0ubuntu0.24.04.2`, header `/usr/include/webkitgtk-4.1/webkit2/webkit2.h` confirmed)
- `gtk+-3.0` (`3.24.41`, `libgtk-3-dev`) & `gdk-3.0` (`3.24.41`)
- `javascriptcoregtk-4.1` (`2.52.6`, `libjavascriptcoregtk-4.1-dev`)
- `libsoup-3.0` (`3.4.4`, `libsoup-3.0-dev`)
- `ayatana-appindicator3-0.1` (`0.5.90`, `libayatana-appindicator3-dev` `0.5.93-1build3`)
- `librsvg-2.0` (`2.58.0`, `librsvg2-dev`)
- `openssl` (`3.0.13`, `libssl-dev`)
- `build-essential` (`12.10ubuntu1`), `libxdo-dev` (`1:3.20160805.1-5build1`), `patchelf` (`0.18.0-1.1build1`)
- `sqlite3` (`3.45.1`, `libsqlite3-dev`, `/usr/include/sqlite3.h`, `/usr/lib/x86_64-linux-gnu/libsqlite3.so`) — Python linked against `/lib/x86_64-linux-gnu/libsqlite3.so.0` verified `FTS5 OK` and compile options: `['ENABLE_FTS3', 'ENABLE_FTS3_PARENTHESIS', 'ENABLE_FTS3_TOKENIZER', 'ENABLE_FTS4', 'ENABLE_FTS5', 'ENABLE_MATH_FUNCTIONS', 'ENABLE_RTREE', 'THREADSAFE=1']`
- `alsa` (`1.2.11`, `libasound2-dev`)
- `dbus-1` (`1.14.10`, `libdbus-1-dev`)
- `glib-2.0` / `gio-2.0` (`2.80.0`), `cairo` (`1.18.0`), `pango` (`1.52.1`), `fontconfig` (`2.15.0`), `freetype2` (`26.1.20`)
- X11: `x11` (`1.8.7`), `xcb` (`1.15`), `xtst` (`1.2.3`), `xi` (`1.8.1`), `xrandr` (`1.5.2`), `xfixes` (`6.0.0`), `xinerama` (`1.1.4`)

**MISSING (avoid unconditional Linux dependencies on these):**
- `webkit2gtk-4.0` (expected — Ubuntu 24.04 only ships 4.1, which Tauri 2 requires)
- `appindicator3-0.1` (expected — Ubuntu 24.04 uses `ayatana-appindicator3-0.1`)
- `libpulse` (`libpulse0` runtime exists, `-dev` absent)
- `libsecret-1` (`libsecret-1-0` runtime exists, `-dev` absent)
- `gstreamer-1.0`, `gstreamer-app-1.0`, `libavcodec` (`-dev` headers absent; runtime libs exist)
- `xcb-randr` (`-dev` absent)
- Note: `pkg-config --exists libxdo` and `libxtst` returned MISSING because `.pc` names differ (`xtst` is FOUND; `libxdo-dev` IS installed in `dpkg -l`).

### 1.5 Local Git & GitHub Repository State
- Directory `/home/antigravity/whozzdrew/Juno` contains only: `.agents/`, `.git/`, `docs/SPEC.md` (19,447 bytes).
- `.gitignore`: **MISSING**.
- `.github/`: **does not exist**.
- `git symbolic-ref HEAD`: `refs/heads/main` (unborn branch — `git log -n 5`: `fatal: your current branch 'main' does not have any commits yet`).
- `git status`: untracked `.agents/` and `docs/`.
- `git remote -v`: `origin https://github.com/whozzdrew/Juno.git` (fetch/push).
- `git config --show-origin --list`:
  - `/etc/gitconfig`: `user.name=Antigravity`, `user.email=noreply@github.com`, system credential helper.
  - `/home/antigravity/.gitconfig`: overrides credential helper to `/opt/antigravity/plugins/github/skills/github/scripts/gh auth git-credential`, sets `user.name=drew`, `user.email=266613516+whozzdrew@users.noreply.github.com`.
  - `.git/config`: `remote.origin.url=https://github.com/whozzdrew/Juno.git`, `branch.main.remote=origin`, `branch.main.merge=refs/heads/main`.
- `gh auth status`: `✓ Logged in to github.com account whozzdrew (GH_TOKEN)`.
- `gh repo view whozzdrew/Juno`: `visibility: PUBLIC`, `isEmpty: true`, `hasIssuesEnabled: true`, `defaultBranchRef: ""`, `description: "Your own personal AI assistant, an actual one"`.
- `gh api repos/whozzdrew/Juno`: `permissions: {admin: true, maintain: true, pull: true, push: true, triage: true}`, squash/merge/rebase all allowed, `delete_branch_on_merge: false`.
- `gh api repos/whozzdrew/Juno/actions/permissions`: `{"enabled":true,"allowed_actions":"all","sha_pinning_required":false}`.
- `gh run list`, `gh workflow list`, `gh api repos/whozzdrew/Juno/tags`, `gh release list`: all empty.
- `gh api repos/whozzdrew/Juno/branches`: `[]`.

### 1.6 External Reference Checks (via `google_search`)
- Tauri 2 Ubuntu 24.04 official prerequisites (`v2.tauri.app/start/prerequisites/`): `libwebkit2gtk-4.1-dev`, `build-essential`, `curl`, `wget`, `file`, `libxdo-dev`, `libssl-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`. (Tauri 2 uses `webkit2gtk-4.1` / `libsoup-3.0`, not `4.0`.)
- Current Tauri ecosystem versions (as of Dec 2026): `tauri` `2.13.1`, `@tauri-apps/cli` `2.13.1`, `@tauri-apps/api` `2.13.0`, `wry` `0.58.2`, `tao` `0.38.0`.
- GitHub Actions `macos-latest` in late 2026: migrated to `macos-26` (Apple Silicon arm64, default Xcode 26.6) in June–July 2026; standard `macos-latest` runner is 3-core M1 / 7 GB RAM and free on public repositories. `macos-13` and `macos-14` images are retired.

---

## 2. Logic Chain

1. **Local Tauri 2 compilation feasibility (contradiction resolved):** `ORIGINAL_REQUEST.md:9` assumed `webkit2gtk` is missing, but Observation §1.4 proves `libwebkit2gtk-4.1-dev 2.52.6` and **every** official Tauri 2 Ubuntu 24.04 dev dependency (§1.6) are already installed (`status: install ok installed`, header verified). Therefore, `src-tauri` **can** be `cargo check`ed and even compiled/run on this Linux VM (with `DISPLAY=:99` / `Xvfb` if needed), provided macOS-only crates are strictly gated under `[target.'cfg(target_os = "macos")'.dependencies]` and Linux-missing `-dev` libs (`libsecret-1-dev`, `libpulse-dev`, `gstreamer-1.0`) are not required unconditionally.
2. **Why still use a 2-crate Cargo workspace (`crates/juno-core` + `src-tauri`):** Even though `src-tauri` can build on Linux, putting all 23 business-logic services (`SPEC.md:144`) in `crates/juno-core` keeps core unit/integration tests free of WebKitGTK/GTK/Tauri/AppKit compile and link overhead (critical with 4 local cores and 3-core/7 GB `macos-latest` runners), enforces clean modularity, and isolates `#[cfg(target_os = "macos")]` native code to `src-tauri/src/platform/macos/`.
3. **SQLite determinism:** Local `libsqlite3-dev 3.45.1` has FTS5 (§1.4), and `SPEC.md:110` requires SQLite + FTS5 memory indexing. Using `rusqlite` with `features = ["bundled"]` ensures identical SQLite + FTS5 behavior on Linux, macOS `arm64`, and macOS `x86_64` without relying on whatever system SQLite ships in macOS images.
4. **Package manager (`npm` vs `pnpm`):** Both `npm 12.2.2` and `pnpm 12.21.0` are pre-installed (§1.3). Because Juno has a single frontend package (not a JS monorepo), `npm` with `package-lock.json` and `npm ci` requires zero extra GitHub Actions setup (`actions/setup-node` supports `cache: 'npm'` natively), avoids `pnpm/action-setup` version drift with pnpm v12, and works cleanly with `tauri-apps/tauri-action` and `@tauri-apps/cli`.
5. **macOS target & CI architecture:** Because `whozzdrew/Juno` is public with Actions enabled (`allowed_actions: "all"`, §1.5), `macos-latest` (`macos-26` arm64, §1.6) is available at no cost. Using `contents: read` globally and `contents: write` only on the tag release job satisfies least privilege while allowing draft releases on `v*` tags. Building `.app`/`.dmg` once in `macos-build` and reusing the uploaded artifact in `release` (via `softprops/action-gh-release@v2`) avoids compiling twice on tag pushes.
6. **Git safety:** `.gitignore` does not exist yet and `.agents/` is currently untracked (§1.5). Creating `.gitignore` **before** the very first `git add` prevents committing teamwork metadata.

---

## 3. Caveats

- **No build/install was performed:** Per read-only scope, neither `cargo`, `npm`, nor `apt-get` writes were run. Actual crate resolution and `src-tauri` link success on Ubuntu 24.04 with `webkit2gtk-4.1 2.52.6` and `rustc 1.100.0` are not yet proven until Phase 1 compiles.
- **Registry download vs HEAD:** `curl -sI` confirmed HTTP 200 to `index.crates.io` and `registry.npmjs.org`; full tarball/crate downloads were not tested.
- **Tauri 2 `frontendDist` compile requirement:** `tauri::generate_context!()` expects `frontendDist` (e.g., `../dist`) to exist when compiling `src-tauri` (so run `npm run build` before `cargo check --workspace`).
- **No macOS hardware in dev VM:** Runtime execution of macOS `CGEventTap` / `NSEvent flagsChanged` (`Fn` key), Keychain, Accessibility/Input Monitoring TCC prompts, ScreenCaptureKit, CoreAudio, and `AVSpeechSynthesizer` cannot be tested on Linux. CI on `macos-latest` verifies compilation, linking, bundling, and unit tests only; interactive TCC/hardware acceptance tests require a physical Mac.
- **Universal vs split macOS builds:** `macos-latest` (`macos-26` arm64, 7 GB RAM) can cross-compile `x86_64-apple-darwin` or build `--target universal-apple-darwin`, but C/Obj-C `-sys` crates or memory limits may affect universal builds — recommend testing `aarch64-apple-darwin` first in Phase 1, then enabling `universal-apple-darwin` (or matrix `aarch64-apple-darwin` + `x86_64-apple-darwin`) and verifying early in CI.
- **Unsigned macOS bundles:** Without Apple Developer cert/notarization secrets, CI `.dmg` artifacts will be unsigned (or ad-hoc signed). Gatekeeper warnings and TCC permission resets on rebuild are expected; document honestly.
- **GitHub `macos-latest` spec details:** Runner specs (3-core M1, 7 GB RAM, macOS 26 / Xcode 26.6) come from third-party/GitHub changelog search snippets in §1.6; confirm exact image label and Xcode version from the first actual GitHub Actions run log (`gh run view`).
- **SQLite CLI path:** `/opt/android-sdk/platform-tools/sqlite3` is on `PATH` (3.50.6), while `libsqlite3-dev` is 3.45.1. If debugging local DB files manually via CLI, note the version difference vs `rusqlite` bundled.

---

## 4. Conclusion — Recommended Layout, `.gitignore`, Verification & CI Strategy

### 4.1 Recommended Repository Layout
```text
Juno/
├── Cargo.toml                  # Workspace: resolver = "2", members = ["crates/juno-core", "src-tauri"]
├── Cargo.lock                  # Committed (desktop application)
├── .gitignore                  # Created BEFORE first commit
├── .github/
│   └── workflows/
│       └── ci.yml              # 4-job workflow (frontend, rust-linux, macos-build, release)
├── docs/
│   └── SPEC.md                 # Existing authoritative spec
├── README.md                   # Honest setup, architecture, macOS TCC permissions, limits
├── package.json                # npm scripts + @tauri-apps/cli, @tauri-apps/api, React, Vite, etc.
├── package-lock.json           # Committed for deterministic `npm ci`
├── index.html
├── vite.config.ts              # devUrl port 1420 (strictPort: true), Vitest config
├── tsconfig.json               # strict: true, noUncheckedIndexedAccess, noUnusedLocals/Parameters
├── eslint.config.js            # ESLint 9+ flat config (TS + React hooks)
├── crates/
│   └── juno-core/              # Pure Rust business logic (ZERO Tauri/GTK/AppKit deps)
│       ├── Cargo.toml          # rusqlite (bundled + FTS5), tokio, serde, reqwest, tracing, etc.
│       ├── src/
│       │   ├── lib.rs
│       │   ├── error.rs        # Typed errors + retryable/category metadata
│       │   ├── events.rs       # Internal EventBus trait (decoupled from Tauri AppHandle)
│       │   ├── platform.rs     # Capability descriptors & traits (no OS impls here)
│       │   ├── db/             # SQLite wrapper, forward-only migrations, FTS5 helpers
│       │   ├── settings/       # Typed settings CRUD + validation
│       │   ├── permissions/    # Central policy engine, approval queue, audit log
│       │   ├── credentials/    # CredentialStore trait + InMemory impl for tests
│       │   ├── providers/      # OpenAI/Anthropic/Gemini/OpenRouter/NIM/Ollama/OpenAI-compat
│       │   ├── router/         # ModelRouter (capability/context/cost/fallback)
│       │   ├── chat/           # Conversations, folders, messages, branching, slash cmds
│       │   ├── voice/          # PTT & pill state machine, real RMS amplitude, VAD/STT/TTS traits
│       │   ├── agents/         # Agent CRUD, 7 templates, avatars, presence, runtime
│       │   ├── swarms/         # Planner, DAG runner, rooms, retries, budgets, cancel
│       │   ├── chains/         # Visual graph schema, validator, executor, NL builder interface
│       │   ├── mcp/            # STDIO + Streamable HTTP/SSE MCP client
│       │   ├── skills/         # SKILL.md parser, import, trust/review gating
│       │   ├── memory/         # FTS5 scoped memory + optional embeddings trait
│       │   ├── research/       # Multi-source synthesis + strict citation types
│       │   ├── docs/           # Real document/export generators
│       │   ├── secretary/      # Briefings, tasks, calendar, reminders, comms w/ approval gate
│       │   ├── automation/     # Workflows, schedules, triggers, run history
│       │   ├── projects/       # Workspaces linking conversations/agents/files/memory
│       │   └── analytics/      # Real usage/token/latency/cost (estimated vs confirmed)
│       └── tests/              # Real SQLite/persistence/mock-HTTP integration tests
├── src-tauri/                  # Thin Tauri 2 desktop shell
│   ├── Cargo.toml              # Depends on juno-core; macOS crates under [target.'cfg(target_os = "macos")'.dependencies]
│   ├── build.rs                # tauri_build::build()
│   ├── tauri.conf.json         # main + voice-pill (+ ai-cursor later); bundle: ["app", "dmg"]
│   ├── Info.plist              # Mic, ScreenCapture, AppleEvents usage strings
│   ├── entitlements.plist      # Minimal entitlements as needed
│   ├── capabilities/           # Least-privilege per-window JSON capabilities
│   ├── icons/                  # App icon set (.icns, .png, etc.)
│   └── src/
│       ├── main.rs
│       ├── lib.rs              # Builder, plugins, tray, global shortcuts, invoke handler
│       ├── state.rs            # Managed AppState holding Arc<JunoCore>
│       ├── events.rs           # Bridges juno-core EventBus -> Tauri emit
│       ├── windows.rs          # Main window, floating voice pill, AI cursor overlay, tray
│       ├── commands/           # Thin #[tauri::command] wrappers per domain
│       └── platform/
│           ├── mod.rs          # #[cfg(target_os = "macos")] macos; #[cfg(not(...))] stub;
│           ├── macos/          # Keychain, CGEventTap/flagsChanged Fn, Accessibility, ScreenCaptureKit, CoreAudio, AVSpeech
│           └── stub.rs         # Honest non-macOS unsupported capability responses
├── src/                        # React + TS strict + Tailwind + Framer Motion
│   ├── main.tsx
│   ├── App.tsx
│   ├── index.css               # Design tokens (dark/light themes, typography)
│   ├── lib/                    # Typed IPC wrapper (ipc.ts — honest error outside Tauri), utils
│   ├── stores/                 # State synced from Rust backend events
│   ├── types/                  # Strict TS DTOs mirroring Rust serde types
│   ├── components/
│   │   ├── ui/                 # Design system primitives
│   │   └── shell/              # Sidebar, Topbar, RightPanel, CommandLauncher, StatusBar
│   ├── features/               # 16 nav areas + voice-pill + ai-cursor windows
│   └── test/                   # Vitest setup + Testing Library helpers
└── tests/
    └── e2e/                    # Optional Playwright smoke tests against built dist/ (Chrome 158)
```
*(Optional later: add `crates/juno-cli` to workspace in Phase 10 / Developer Environment.)*

### 4.2 Package Manager Choice
- **Recommended: `npm`** (`package-lock.json`, `npm ci`). Pre-installed (`12.2.2` with Node `v22.23.5`), zero extra CI setup actions, native `actions/setup-node` caching, lowest risk with `tauri-apps/tauri-action`. (`pnpm 12.21.0` is also available if faster installs / smaller disk store is later preferred.)

### 4.3 Exact Recommended `.gitignore`
```gitignore
# Teamwork / agent metadata (NEVER commit)
.agents/

# Rust / Cargo / Tauri
/target/
/src-tauri/target/
**/*.rs.bk
*.pdb
# Note: keep Cargo.lock committed for this desktop app

# Node / Frontend / Vite / Tests
node_modules/
dist/
dist-ssr/
.vite/
*.tsbuildinfo
coverage/
playwright-report/
test-results/
npm-debug.log*
yarn-debug.log*
yarn-error.log*
pnpm-debug.log*

# Environment & secrets / signing keys
.env
.env.*
!.env.example
*.pem
*.p12
*.key
*.mobileprovision
*.certSigningRequest
tauri.key
tauri.key.pub

# Local runtime DBs, logs, scratch data
*.db
*.db-wal
*.db-shm
*.sqlite
*.sqlite3
*.log
.juno/
scratch/

# macOS / OS / Editors
.DS_Store
._*
.Spotlight-V100
.Trashes
Thumbs.db
.idea/
.vscode/*
!.vscode/extensions.json
*.swp
*.swo
*~
```

### 4.4 Local Linux vs CI Verification Commands
**Local Linux VM (fast inner loop — no GTK link needed):**
```bash
npm ci
npm run lint
npm run typecheck
npm run test          # Vitest (frontend unit/component tests)
npm run build         # Vite build -> dist/ (also required for tauri::generate_context!)
cargo fmt --all -- --check
cargo clippy -p juno-core --all-targets -- -D warnings
cargo test -p juno-core
```
**Local Linux VM (full workspace check — feasible because all Tauri 2 Ubuntu 24.04 deps are installed):**
```bash
# Requires dist/ from `npm run build`
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
# Optional headless UI smoke test: Playwright with installed Google Chrome 158 + Xvfb (`DISPLAY=:99`)
# Optional Linux binary smoke build (slow, ~5-15 GB target/): npx tauri build --debug --no-bundle
```
*(Verify `cargo clippy --workspace` does not pull `libsecret-1-dev`, `libpulse-dev`, or `gstreamer-1.0` dev headers on Linux. If a plugin ever does, keep it macOS-cfg'd or install nothing without flagging.)*

### 4.5 Recommended `.github/workflows/ci.yml` Structure
- **Triggers:** `push` (`branches: [main]`, `tags: ["v*"]`), `pull_request` (`branches: [main]`), `workflow_dispatch`.
- **Top-level permissions:** `contents: read`; **concurrency:** `${{ github.workflow }}-${{ github.ref }}` (`cancel-in-progress: true`).
- **Job 1 — `frontend` (`ubuntu-latest`):** checkout, `actions/setup-node@v4` (Node `22`, `cache: 'npm'`), `npm ci`, `npm run lint`, `npm run typecheck`, `npm run test`, `npm run build`.
- **Job 2 — `rust-linux` (`ubuntu-latest`):** checkout, install Ubuntu 24.04 Tauri 2 apt packages (`libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev libasound2-dev libsqlite3-dev`), setup Node `22` + `npm ci && npm run build` (for `frontendDist`), `dtolnay/rust-toolchain@stable` (`components: rustfmt, clippy`), `Swatinem/rust-cache@v2`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p juno-core`.
- **Job 3 — `macos-build` (`macos-latest`):** runs in parallel (or after lint/test on tags) — checkout, `actions/setup-node@v4` (Node `22`, `cache: 'npm'`), `dtolnay/rust-toolchain@stable` (`components: clippy`, `targets: aarch64-apple-darwin` — add `x86_64-apple-darwin` once universal build is enabled and validated), `Swatinem/rust-cache@v2`, `npm ci`, `npm run build`, `cargo clippy --workspace --all-targets -- -D warnings` (validates `#[cfg(target_os = "macos")]` modules!), `cargo test --workspace`, build `.app` + `.dmg` via `npx tauri build --bundles app,dmg` (unsigned by default; optional signing/notarization env vars wired from repo secrets if present), verify `.dmg` exists, upload `.dmg` via `actions/upload-artifact@v4`.
- **Job 4 — `release` (`ubuntu-latest`, `if: startsWith(github.ref, 'refs/tags/v')`, `needs: [frontend, rust-linux, macos-build]`, `permissions: { contents: write }`):** download `.dmg` artifact via `actions/download-artifact@v4` and publish a **draft** GitHub release via `softprops/action-gh-release@v2` (`draft: true`, `generate_release_notes: true`, attaching `*.dmg` and checksums). Avoids rebuilding macOS twice on tags.

### 4.6 Key Risks & Mitigations
| Risk | Impact | Mitigation |
|---|---|---|
| `ORIGINAL_REQUEST.md` wrongly assumes `webkit2gtk` absent | Wasted time or unnecessary `apt-get` | Already pre-installed (`2.52.6`); check workspace locally after `npm run build` |
| Missing `libsecret-1-dev`, `libpulse-dev`, `gstreamer-1.0` dev | Linux `cargo check` failure | Gate native audio/keychain crates under `[target.'cfg(target_os = "macos")'.dependencies]`; use `alsa` if Linux audio crate is ever needed |
| `macos-latest` = `macos-26` (arm64, 7 GB RAM, Xcode 26.6) | OOM, slow universal builds, SDK deprecation warnings under `-D warnings` | Start with `aarch64-apple-darwin` in Phase 1 CI, test `universal-apple-darwin` or split matrix early; set explicit `minimumSystemVersion` (`12.3`/`13.0` for ScreenCaptureKit); use `Swatinem/rust-cache@v2` |
| Disk usage (5–15 GB per Rust `target/`) | Disk exhaustion in CI or local VM | Local has 85 GB free (clean!); keep single workspace `target/`, don't build unneeded profiles |
| Slow compile times (4 cores local, `ld` only, no `lld`/`mold`) | Slower iteration | Put all business logic in `juno-core` so inner test loop skips Tauri/WebKitGTK |
| Unsigned `.dmg` & TCC resets on macOS | Gatekeeper warning; Accessibility/Mic prompts reset | Document clearly in README/release notes; wire optional signing/notarization secrets cleanly |
| `macos` runtime features untestable on Linux VM | Silent runtime bugs in `Fn` tap / Keychain / ScreenCaptureKit | Write pure unit tests for logic/parsing in `juno-core` and macOS-compiling unit tests in `src-tauri`; document manual Mac verification checklist honestly |
| `read_url_content` DNS failure vs working `curl` | Tool confusion | Direct VM HTTP (`curl`/`cargo`/`npm`) reaches `crates.io` & `npmjs.org` (`HTTP/2 200`) |
| Unborn `main` branch + untracked `.agents/` | Accidentally committing teamwork files | Commit `.gitignore` containing `.agents/` in the very first commit |

---

## 5. Verification Method

To independently verify every observation in this report (read-only):
1. **VM OS / hardware / disk:** `uname -a && nproc && free -h && df -h /`
2. **Toolchains:** `rustc --version && cargo --version && rustup component list --installed && node -v && npm -v && pnpm -v`
3. **Tauri 2 Linux deps:** `pkg-config --modversion webkit2gtk-4.1 gtk+-3.0 javascriptcoregtk-4.1 libsoup-3.0 ayatana-appindicator3-0.1 librsvg-2.0 openssl sqlite3 alsa dbus-1` and `dpkg -s libwebkit2gtk-4.1-dev libxdo-dev patchelf`
4. **SQLite FTS5:** `python3 -c "import sqlite3; c=sqlite3.connect(':memory:'); c.execute('CREATE VIRTUAL TABLE t USING fts5(x)'); print('FTS5 OK', sqlite3.sqlite_version)"`
5. **Local git state:** `ls -la /home/antigravity/whozzdrew/Juno && git status && git remote -v && git config --show-origin --list`
6. **GitHub state:** `gh auth status && gh repo view whozzdrew/Juno --json name,visibility,isEmpty,defaultBranchRef && gh api repos/whozzdrew/Juno/actions/permissions`
7. **After Phase 1 scaffold (invalidation check):** run `npm run build && cargo clippy --workspace --all-targets -- -D warnings && cargo test -p juno-core`. If `src-tauri` fails due to a missing `.pc` library, check which crate pulled it and either gate it to macOS or report the exact missing package. Once the first `.github/workflows/ci.yml` is pushed, verify actual `macos-latest` runner image/Xcode version via `gh run list` and `gh run view <id>`.
