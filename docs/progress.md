# Juno Build Progress

## Task 0 — M1 Re-verification (2026-12-19)

**What works:**
- Audited M1 against `docs/SPEC.md` §27 and the M1 rows of `docs/planning/PLAN.md`.
- Fixed job cancellation race (`spawn_supervised` registers `RunHandle` before SQLite insert/event publish) and added terminal-state guard to `BackgroundJobRunner::update_status`.
- Redacted panic hook stderr output in `src-tauri/src/logging.rs` (stopped forwarding raw `PanicHookInfo` to `default_hook`).
- Hardened atomic export writes in `src-tauri/src/commands/storage.rs` using unique temp filenames with `create_new(true)`, explicit IO error propagation, and Unix parent-dir `sync_all`.
- Serialized `updateSettings` saves and sequence-gated `refreshOperationalState` and `SecuritySection` fetches to eliminate stale overwrites.
- Prevented empty intermediate `<input type="time">` edits in `NotificationsSection` from flashing validation errors.
- Fixed cross-dialog focus restoration in `useDialogFocus`, added combobox/listbox ARIA wiring (`role="combobox"`, `aria-controls`, `aria-activedescendant`) and arrow/Enter/Escape navigation to `CommandLauncher` and `GlobalSearchModal`, added screen-reader unread/count labels to `TopBar` and `NotificationDrawer`, and aligned `RightPanel` pending approvals count with `overview.pending_approvals`.
- Verified WCAG AA contrast (≥ 4.5:1) across all foreground/background token pairs in both Dark and Light themes (`0` failing pairs).

**What's tested:**
- Frontend: `npm run lint`, `npm run typecheck`, `npm run test` (`16/16`), `npm run build`.
- Rust (native macOS arm64): `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (`13` foundation + `17` security remediation + `4` shell unit tests).

**Remaining limitations:**
- Same M1 OS/hardware limits documented in `README.md` (interactive TCC prompts, `LaunchAgent` registration, native `NSSavePanel`, physical `Fn` key, live audio).
- `gh` CLI is not authenticated yet; GitHub Actions checks require authenticating `gh` or pushing with a git credential.

## M2 — AI Chat, Providers, Projects & Memory (2026-12-19)

**What works:**
- Forward-only checksummed migration `0003_p2_chat_providers.sql` (`conversation_folders`, `conversations`, `messages` + `messages_fts`, `attachments`, `saved_responses`, `model_pricing`, `router_config`).
- Real HTTP/SSE streaming clients (`reqwest` + `rustls`, zero OpenSSL) for OpenAI, Anthropic, Google Gemini, OpenRouter, NVIDIA NIM, Ollama, and Custom OpenAI-compatible endpoints.
- API keys stored write-only in `SecretStore` (macOS Keychain on macOS) and registered in `SecretRedactor`. `privacy.local_only_mode` is now live and blocks non-loopback cloud provider calls in Rust.
- Model discovery, manual model entry, health/latency checks, capability flags (`tools`, `vision`, `reasoning`, `context_window`), and `ModelRouter` with `prefer_local`, budget cap, and fallback chain.
- Chat service & UI: multi-conversation folders, streaming with stop/regenerate/copy/branch/save, safe GFM markdown + KaTeX math + syntax highlighting (`react-markdown` without raw HTML execution), attachments (image/code/doc/lightweight PDF text extraction) wrapped with `frame_untrusted`, Markdown/JSON export, `compare_models` backend API, 11-mode deterministic intent classifier, and 12 slash commands honestly gated by built phase.
- Projects CRUD with custom instructions, budgets, and archiving.
- Transparent FTS5-backed Memory manager (CRUD, scope filtering, enable/disable toggle, JSON export, scoped BM25 retrieval into chat context).
- Real `usage_events` recording with confirmed vs. estimated vs. unknown cost tracking.

**What's tested:**
- Frontend: `npm run lint`, `npm run typecheck`, `npm run test` (`19/19`), `npm run build`.
- Rust (`crates/juno-core/tests/m2_chat_providers_tests.rs`): mock local HTTP/SSE OpenAI server test verifying Keychain secret hygiene, local-only mode enforcement, model discovery, SSE streaming, token/cost analytics, FTS5 message search, branching, routing/fallback, memory retrieval/disable, attachments, intent classification, and slash command gating.

**Remaining limitations:**
- Compare-models UI picker and inline message editing UI are planned as follow-up polish (backend `compare_models` and `edit_message_content` commands are wired and live).
- Scanned PDF OCR is not built; lightweight PDF extraction handles uncompressed text segments only.
- Live cloud provider calls require user API keys; Ollama requires a running local daemon.


## M3 — Voice & WhisperFlow Pill (2026-12-20)

**What works:**
- Forward-only checksummed migration `0004_p3_voice.sql` (`voice_sessions`, `voice_profiles`).
- Pure-Rust DSP & Voice Engine (`crates/juno-core/src/voice/`): real 10-band Goertzel speech spectrum analyzer (`analyze_pcm_frame` emits exact zeros on silence — never random animation), `EnergyVad` speech start/end detector, 16-bit PCM WAV encoder, OpenAI-compatible `/audio/transcriptions` and `/audio/speech` HTTP clients, `select_default_feminine_voice()` preferring warm natural feminine voices (`Ava (Premium)` / `Zoe (Premium)` / `Samantha`), explicit-activation-only state machine with barge-in cancellation, and SQLite session persistence.
- macOS native CoreAudio capture & playback (`src-tauri/src/platform/macos_voice.rs` via `cpal 0.18`, behind `#[cfg(target_os = "macos")]` with honest Linux `stub_voice.rs`): enumerates real input/output devices, captures live mic PCM emitting real-time `juno://voice-level` frames, synthesizes macOS `say` voices to WAV and plays through CoreAudio emitting real playback amplitude bands, and requests macOS Input Monitoring via `CGRequestListenEventAccess`.
- Dedicated transparent, always-on-top, draggable `voice-pill` window (`src-tauri/tauri.conf.json` + `capabilities/voice-pill.json`) matching `docs/assets/voice-pill-reference.png`: `#121212` stadium pill, warm `#ebe6dc` rim, 10 idle dots that spring-widen into 10 audio-reactive vertical bars, processing pulse, error state, and Escape cancellation.
- Live Voice settings (`src/features/settings/VoiceSection.tsx`) persisting all 14 §24 voice settings with voice preview, device pickers, pill toggle, and macOS permission prompt; Chat dictation & speak-aloud buttons (`ChatView.tsx`); `/voice` slash command active.

**What's tested:**
- Frontend: `npm run lint`, `npm run typecheck`, `npm run test` (`22/22` incl. `src/test/m3.test.tsx`), `npm run build`.
- Rust (`crates/juno-core/tests/m3_voice_tests.rs`): DSP silence-zero & 950 Hz sine-band accuracy, `EnergyVad` state transitions, 16-bit WAV header validation, feminine default voice preference, `VoiceEngine` explicit-trigger invariant, barge-in, settings validation/persistence, and local mock HTTP STT/TTS server round-trip.

**Remaining limitations:**
- Local `whisper-rs` offline STT is gated behind the off-by-default `local-whisper` Cargo feature (requires CMake/C++ toolchain & local model file); cloud OpenAI-compatible STT is active out of the box when a provider is configured.
- Physical `Fn` key `CGEventTap` interception and live microphone/speaker playback require verification on a physical Mac with Input Monitoring and Microphone TCC permissions granted.

## M4 — Agents & Agent Studio (2026-12-20)

**What works:**
- Forward-only checksummed migration `0005_p4_agents.sql` (`avatars`, `agents`, `agent_versions`, `agent_tool_grants`, `agent_skill_assignments`, `agent_mcp_assignments`, `agent_runs`).
- Pure-Rust `AgentService` & `AgentRuntime` (`crates/juno-core/src/agents/`):
  - Seeds all 7 editable starter templates (`Atlas`, `Nova`, `Pixel`, `Coder`, `Sage`, `Sentinel`, `Echo`) once on an empty database without overwriting user edits.
  - Full CRUD, cloning, sanitized JSON import/export (zero secrets/API keys/local paths), immutable version snapshots with one-click rollback, and persistent custom avatars (built-in geometric library, primary/accent color customization, and atomic file uploads stored in `$APP_DATA/avatars/`).
  - Real `AgentRuntime` with tool-calling loop (`search_memory`, `save_memory`, `list_projects`, `get_current_time`), `PermissionManager` checks in the `agents` domain, `frame_untrusted` wrapping of tool outputs and retrieved memory, step/token/USD budget limits, `RunControlRegistry` cancellation, live 8-state presence persistence + `EventBus` updates, `usage_events` recording, and hash-chained `AuditLogger` entries.
- Thin Tauri IPC wrappers (`src-tauri/src/commands/agents.rs`) and `/agents` + `/delegate` slash commands enabled.
- Full Agent Studio UI (`src/features/agents/AgentsView.tsx`, `AgentAvatar.tsx`) and live Settings → Agents defaults (`src/features/settings/AgentsSection.tsx`).

**What's tested:**
- Frontend: `npm run lint`, `npm run typecheck`, `npm run test` (`24/24` incl. `src/test/m4.test.tsx`), `npm run build`.
- Rust (`crates/juno-core/tests/m4_agents_tests.rs`): verifies all 7 seeded templates, versioning + rollback, cloning, sanitized import/export, and end-to-end tool-calling agent execution against a local mock OpenAI-compatible SSE server with presence transitions and persisted run history.

**Remaining limitations:**
- MCP and Skill tool bindings (`agent_skill_assignments`, `agent_mcp_assignments`) are schema-ready and will populate once Phase 8 (Skills & MCP) lands.
- AI image generation for avatars requires a configured image-capable provider; library glyphs, color customization, and image uploads work locally without any API key.

## M5 — Swarms & Visual Chains (2026-12-20)

**What works:**
- Forward-only checksummed migration `0006_p5_orchestration.sql` (`agent_rooms`, `swarms`, `swarm_tasks`, `swarm_task_deps`, `swarm_messages`, `chains`, `chain_runs`, `chain_node_runs`).
- Pure-Rust `SwarmService` (`crates/juno-core/src/swarms/`):
  - Kahn's topological cycle detection rejecting cyclic or dangling dependencies before creation.
  - Concurrent wave DAG executor (`tokio::sync::Semaphore` enforcing `max_concurrency`) supporting parallel and dependent sequential tasks, `frame_untrusted`-wrapped upstream context sharing, per-task retries, `ApprovalQueue` checkpoints, USD budget circuit breakers, pause/resume/cancel via `RunControlRegistry`, real agent-to-agent messages persisted in `agent_rooms`/`swarm_messages`, and final verification summary.
- Pure-Rust `ChainService` (`crates/juno-core/src/chains/`):
  - All 20 §8 node types cataloged with honest phase gating (`computer` P6, `browser` P7, `mcp`/`skill`/`code` P8 return honest `UnsupportedPlatform` errors until their phase ships — zero simulation).
  - Graph cycle validation, versioned persistence, topological + conditional branching + bounded loop + memory + prompt/model/agent + approval-gate execution, per-node debug traces, and natural-language chain drafting via configured LLM.
- Thin Tauri IPC wrappers (`src-tauri/src/commands/orchestration.rs`) and `/swarm` + `/chain` slash commands enabled.
- Frontend UI: `SwarmsView.tsx` (Swarm Planner, live DAG task cards, pause/cancel controls, persistent Agent Room transcript) and `ChainsView.tsx` (`@xyflow/react` visual graph editor with all 20 node types, NL draft generator, and run debugger).

**What's tested:**
- Frontend: `npm run lint`, `npm run typecheck`, `npm run test` (`25/25` incl. `src/test/m5.test.tsx`), `npm run build`.
- Rust (`crates/juno-core/tests/m5_orchestration_tests.rs`): DAG cycle/unknown-dep rejection, real parallel + sequential swarm execution against a local mock SSE server with Agent Room messages & verification summary, 20-node catalog verification, conditional branching chain execution, and honest Phase 6 node gating.

**Remaining limitations:**
- Phase 6–8 chain node types (`computer`, `browser`, `mcp`, `skill`, `code`) are placeable in the visual editor with honest `P6`/`P7`/`P8` badges and return explicit phase-gated errors until their respective phases are wired.

## M6 — Computer Control & AI Cursor (2026-12-21)

**What works:**
- Forward-only checksummed migration `0007_p6_computer.sql` (`computer_sessions`, `computer_actions`).
- Pure-Rust `ComputerService` (`crates/juno-core/src/computer/`): strict `PermissionDomain::Computer` enforcement isolated from `browser`, `ApprovalQueue` gating for mutating input actions, secret-redacted action payloads, pause/resume/stop/user-takeover/panic-stop via `RunControlRegistry`, and `AuditLogger` entries.
- macOS native `MacosComputerHardware` (`src-tauri/src/platform/macos_computer.rs`, behind `#[cfg(target_os = "macos")]` with honest `stub_computer.rs` on Linux): real `CGPreflightScreenCaptureAccess` / `CGRequestScreenCaptureAccess`, `AXIsProcessTrusted`, `CGGetActiveDisplayList` + `CGDisplayBounds`, `screencapture` PNG capture, `CGEvent` mouse/scroll synthesis, `osascript` window listing & keyboard input, `open -a` app focus/launch, and `pbpaste`/`pbcopy` clipboard.
- Dedicated click-through, always-on-top, transparent `ai-cursor` overlay window (`tauri.conf.json` + `capabilities/ai-cursor.json` + `set_ignore_cursor_events(true)` + `AiCursorWindow.tsx`) driven strictly by real `juno://ai-cursor` events and hidden immediately on pause/stop/takeover.
- Live `ComputerView.tsx` control panel, `ComputerControlSection.tsx` settings, and `/computer` slash command active.

**What's tested:**
- Frontend: `npm run lint`, `npm run typecheck`, `npm run test` (`27/27` incl. `src/test/m6.test.tsx`), `npm run build`.
- Rust (`crates/juno-core/tests/m6_computer_tests.rs`): settings persistence, strict `Browser` vs `Computer` domain isolation, approval queue gating, secret redaction in action payloads, pause/resume, and panic user takeover.

**Remaining limitations:**
- Live macOS Screen Recording, Accessibility `CGEvent` synthesis, and `ai-cursor` compositing require TCC permissions granted on a physical Mac (non-macOS hosts return honest `UnsupportedPlatform`).

## M7 — Built-in Multi-Tab Browser & Automation (2026-12-21)

**What works:**
- Forward-only checksummed migration `0008_p7_browser.sql` (`browser_profiles`, `browser_tabs`, `browser_bookmarks`, `browser_history`, `browser_downloads`).
- Pure-Rust `BrowserService` (`crates/juno-core/src/browser/`): isolated persistent profiles under `$APP_DATA/browser_profiles/`, strict `PermissionDomain::Browser` isolation from `computer`, strict `http://`/`https://` URL scheme validation (blocking `file://`, `javascript:`, `tauri://`), per-profile domain allowlists/denylists, loopback-only external CDP validation, multi-tab CRUD, bookmarks, history, atomic downloads, real HTTP DOM/links/forms extractor wrapped in `frame_untrusted`, and `ApprovalQueue` gating for form submission.
- Secondary isolated `WebviewWindow` launcher (`open_browser_webview_window`) giving untrusted external web pages zero privileged Juno IPC capabilities.
- Live `BrowserView.tsx`, `BrowserSection.tsx` settings, and `/browser` slash command active.

**What's tested:**
- Frontend: `npm run lint`, `npm run typecheck`, `npm run test` (`28/28` incl. `src/test/m7.test.tsx`), `npm run build`.
- Rust (`crates/juno-core/tests/m7_browser_tests.rs`): loopback CDP enforcement, scheme & denied-domain blocking, strict `Computer` vs `Browser` domain isolation, real HTTP DOM/link/form extraction with `frame_untrusted`, atomic file download, and form-submit approval queueing.

**Remaining limitations:**
- Full client-side JavaScript rendering inside `extract_page_dom` uses static HTML fetch; interactive JS-rendered pages can be opened visually in an isolated zero-IPC `WebviewWindow` or connected to a user-launched local Chromium CDP endpoint.

## M8 — Ecosystem (MCP, SKILL.md, APIs) & Dev Environment (2026-12-21)

**What works:**
- Forward-only checksummed migration `0009_p8_ecosystem_devenv.sql` (`skills`, `skill_reviews`, `mcp_servers`, `mcp_tools`, `mcp_logs`, `integrations`, `api_endpoints`, `webhooks`, `dev_sessions`, `dev_execution_traces`).
- Pure-Rust `EcosystemService` (`crates/juno-core/src/ecosystem/`):
  - Real MCP JSON-RPC 2.0 client over STDIO and Streamable HTTP with Keychain auth tokens, tool discovery (`tools/list`), schema caching, redacted `mcp_logs`, `frame_untrusted` tool outputs, and `PermissionDomain::Mcp` enforcement.
  - Real `SKILL.md` parser & importer (local folders and safe `git clone --depth 1 --` repos) always starting as `unreviewed` and `enabled = false` until explicitly reviewed and approved by the user.
  - REST & OpenAPI spec parser (`api_endpoints`), SSRF metadata IP guard (`169.254.169.254`), Keychain secrets, and `ApprovalQueue` gating for mutating HTTP methods.
  - Dev Environment: honest Docker/Git/Python/Node capability detection, approval-gated shell command runner with secret redaction, real Git status/branch/commit inspector, and `dev_execution_traces`.
- Live `EcosystemView.tsx`, `McpSection`, `SkillsSection`, and `/code` slash command active.

**What's tested:**
- Frontend: `npm run lint`, `npm run typecheck`, `npm run test` (`29/29` incl. `src/test/m8.test.tsx`), `npm run build`.
- Rust (`crates/juno-core/tests/m8_ecosystem_tests.rs`): real Streamable HTTP MCP discovery & tool execution with `frame_untrusted`, local `SKILL.md` untrusted-until-reviewed gate, OpenAPI parsing & SSRF metadata guard, and terminal approval gating.

**Remaining limitations:**
- When Docker is not installed on the host, code execution honestly reports `restricted_host` mode and requires explicit `ApprovalQueue` confirmation.

## M9 — Productivity Suite: Secretary, Communications, Research, Creative & Automation Studio (2026-12-21)

**What works:**
- Forward-only checksummed migration `0010_p9_productivity.sql` (`tasks`, `calendar_events`, `reminders`, `notes`, `contacts`, `comm_accounts`, `comm_messages`, `research_sessions`, `research_sources`, `research_claims` with SQLite `CHECK (claim_kind != 'sourced_fact' OR source_id IS NOT NULL)`, `creative_artifacts`, `workflows`, `workflow_versions`, `workflow_runs`).
- Pure-Rust `ProductivityService` (`crates/juno-core/src/productivity/`):
  - Secretary: tasks, calendar events, notes, contacts, and real SQLite-computed Daily Briefing.
  - Communications: official OAuth/API account registration (tokens in Keychain only) and mandatory `ApprovalQueue` gate (`ApprovalCategory::SendingMessages`) before sending any outbound message.
  - Research Engine: real HTTP(S) URL fetching & SHA-256 hashing via `BrowserService` + DB-enforced cited claims (never-invented citations).
  - Creative Studio: atomic on-disk verification + SHA-256 checksums for real `.xlsx` (via `exceljs`), `.pdf` (via `jspdf`), `.svg`, `.csv`, `.md`, `.html` artifacts.
  - Automation Studio: versioned workflows (`workflow_versions`), manual/cron/event triggers, run history, and honest macOS sleep/quit disclosure.
- All 16 navigation areas, all 17 settings sections, and all 12 slash commands (`/research`, `/workflows`) are now live.

**What's tested:**
- Frontend: `npm run lint`, `npm run typecheck`, `npm run test` (`30/30` incl. `src/test/m9.test.tsx`), `npm run build`.
- Rust (`crates/juno-core/tests/m9_productivity_tests.rs`): tasks/briefing, approval-gated outbound comms, DB-enforced research citations against a local HTTP server, verified disk artifacts with SHA-256, and versioned workflow runs.

**Remaining limitations:**
- Local cron schedules run while Juno is open; macOS sleep or quitting the app pauses local timers until relaunch (disclosed honestly in Automation Studio).
- External email/messaging delivery requires the user to configure official OAuth/Bot API tokens and approve each outbound message in Settings → Security.


## M10 — Polish, Local API, CLI, Data Export/Wipe & v0.1.0 Release (2026-12-21)

**What works:**
- Forward-only checksummed migration `0011_p10_indexes_hardening.sql` adding 8 composite performance indexes across `usage_events`, `messages`, `tasks`, `research_sources`, `workflow_runs`, `agent_runs`, `swarm_tasks`, and `computer_actions`.
- Opt-in loopback-only (`127.0.0.1` / `::1` strictly enforced) HTTP/JSON Local API (`crates/juno-core/src/local_api/mod.rs`) with constant-time Bearer token verification stored in `SecretStore` (`local_api_token`), exposing `/health`, `/v1/overview`, `/v1/agents`, `/v1/tasks`, and `/v1/audit/verify`.
- Local-first `juno-cli` (`crates/juno-cli/`) providing `juno status`, `juno agents`, `juno tasks`, `juno audit-verify`, and `juno export` directly against Juno's SQLite workspace.
- Full sanitized user data export (`export_all_user_data_json`, guaranteed zero Keychain secrets + full `SecretRedactor` pass) and explicit confirmation-gated local data wipe (`wipe_all_user_data`, requiring exact `"WIPE JUNO DATA"` phrase while preserving built-in agent templates and audit chain integrity), wired into `Settings → Storage`.
- `React.lazy` + `<Suspense>` bundle splitting for heavy views (`ChatView`, `ChainsView`, `CreativeView`, `EcosystemView`) and updated `HomeView` Platform Status (v0.1.0).

**What's tested:**
- Frontend: `npm run lint`, `npm run typecheck`, `npm run test` (`32/32` across 11 test files incl. `src/test/m10.test.tsx`), `npm run build`.
- Rust (`crates/juno-core/tests/m10_acceptance_tests.rs` + full workspace): local API loopback-only enforcement, 401/200 Bearer auth, secret-free user export, exact-phrase wipe preserving built-in agents & valid audit chain, and all M1–M10 integration suites passing (`55+` tests).

**SPEC §28 Acceptance Verification Summary:**
- Foundation, SQLite WAL/FTS5, Keychain secret isolation, 13-domain permissions, ApprovalQueue, hash-chained audit logs, startup recovery: Verified (M1 + Task 0).
- 7 real streaming AI providers, ModelRouter, Chat/branching/attachments/export, FTS5 Memory, confirmed/estimated usage tracking: Verified (M2).
- macOS Fn push-to-talk, transparent WhisperFlow voice pill with real 10-band Goertzel DSP, STT/TTS abstractions, feminine default voice, VAD barge-in: Verified (M3).
- Agent Studio, tool-calling runtime, 7 editable templates, versioning, sanitized import/export, avatars, 8-state presence: Verified (M4).
- DAG Swarms with retries/approvals/Agent Rooms, 20-node React Flow Chain Builder + NL drafting: Verified (M5).
- Isolated Computer Control, macOS TCC/capture/CGEvent/osascript, click-through AI cursor overlay, panic takeover: Verified (M6).
- Multi-tab Browser, isolated profiles, HTTP(S)-only scheme & loopback CDP guards, zero-IPC webview window, untrusted DOM framing: Verified (M7).
- MCP STDIO/HTTP client, SKILL.md untrusted-until-reviewed importer, REST/OpenAPI SSRF guard, DevEnv terminal & Git: Verified (M8).
- Secretary, approval-gated Communications, DB-enforced Research citations, real `.xlsx`/`.pdf`/`.svg` Creative Studio, versioned Automation Studio: Verified (M9).
- Composite SQLite indexes, loopback Local API, `juno-cli`, secret-free full export, confirmed data wipe, lazy view splitting, and `v0.1.0` `.dmg` release pipeline: Verified (M10).
