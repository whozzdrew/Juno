# Prompt for Codex — finish building Juno

Paste everything below the line into Codex, with the `whozzdrew/Juno` repository selected.

---

You are finishing **Juno**, a premium, macOS-only, local-first AI desktop assistant in this repository (Tauri 2 + React 19/TypeScript strict + Tailwind v4 + Framer Motion + Zustand + Rust + SQLite).

## Before writing any code
1. Read `AGENTS.md` in full and follow it. It covers architecture, rules, and the checks that must pass.
2. Read `docs/SPEC.md` in full, including the "Project decisions" section at the bottom. It is the source of truth. §27 (non-negotiable rules) and §28 (30 acceptance tests) define "done".
3. Read `docs/planning/PLAN.md` for milestones M1–M10, then use `docs/planning/architecture-and-features.md` (features F01–F128, each with acceptance criteria) and `docs/planning/macos-native-notes.md` (macOS APIs and crates) as references.
4. Look at `docs/assets/juno-mascot.png` and `docs/assets/voice-pill-reference.png`.
5. Explore the existing code. Run every check in `AGENTS.md` to confirm the baseline is green before you change anything.

## Current state
**Milestone M1 (Phase 1: Foundation) is implemented and pushed, and GitHub Actions is green**: `frontend`, `rust-linux`, and `macos-build`, which builds `Juno.app` and `Juno_0.1.0_aarch64.dmg`. M1 contains:
- A Cargo workspace with `crates/juno-core` (SQLite WAL + FTS5, forward-only migrations `0001`/`0002`, settings, ChaCha20-Poly1305 encryption, `SecretStore`, secret redaction, `frame_untrusted`, a 13-domain `PermissionManager`, `ApprovalQueue`, hash-chained `AuditLogger`, `BackgroundJobRunner`, `EventBus`, recovery, search, analytics schema) and `src-tauri` (commands, tray/menu bar, autostart, macOS platform module + stub).
- A React shell: collapsible sidebar with all 16 nav areas, top bar, command launcher, global search, notification drawer, right panel, status bar, keyboard shortcuts, light/dark themes, Settings (General, Appearance, Keyboard Shortcuts, Notifications, Privacy, Security, Storage, Advanced), Home with real zero states, and honest `ComingInPhase` placeholders for everything else.
- Icons generated from the mascot (`scripts/generate_icons.py`).

M1 got a first review, and its findings were fixed (commits `b924cf8`, `05dc82b`). The **second review never finished.** So your first task is:

### Task 0: Re-verify M1
Audit M1 against `docs/SPEC.md` §27 and the M1 rows of `docs/planning/PLAN.md`. Pay particular attention to:
- Any setting shown as "live" that isn't persisted *and* applied by a service.
- Secrets that could reach SQLite, logs, or the frontend.
- Race conditions in jobs or events.
- Focus traps, ARIA, and WCAG AA contrast in both themes.

Fix everything you find, add regression tests, and keep CI green.

## Then build M2 → M10 in order
Each milestone must work end to end, with tests, a green CI run, and a pushed commit, before you start the next. Read the matching features in `architecture-and-features.md` for every milestone.

**M2 — AI Chat, Providers & Memory (§4, §13, §15):**
- Providers: real streaming clients for OpenAI, Anthropic, Google Gemini, OpenRouter, NVIDIA NIM, Ollama, and custom OpenAI-compatible endpoints. Keys stored in the macOS Keychain. Model discovery and manual models, connection test, health and latency checks.
- Model router: picks a model by capability, context size, tools, multimodal support, budget, and availability, with fallback.
- Chat: streaming with stop and regenerate, editing messages, branching, comparing models, markdown/code/tables/math rendering, attachments (image/PDF/doc/code), conversation folders, search, export, saved responses, custom instructions, projects.
- Memory and usage: memory foundations (FTS retrieval, editable and deletable), and real token/cost tracking marked as estimated vs confirmed.
- Slash commands only do something once their feature exists.

**M3 — Voice (§5):**
- Global push-to-talk on macOS: `Fn` via a CGEventTap / flagsChanged listener, with Input Monitoring and Accessibility permission flows. Configurable fallback shortcuts with conflict detection. Hold or toggle mode, Escape to cancel, mic selection.
- Floating voice pill: a separate transparent, always-on-top, draggable window that matches `voice-pill-reference.png`. A `#121212` stadium shape with a warm off-white rim and **10 gray dots** when idle.
- **WhisperFlow-style animation:** while the user speaks, or while Juno speaks, the pill widens horizontally with spring physics and the 10 dots morph into vertical wave bars. The bars are driven **only** by real microphone or TTS playback amplitude and frequency bands. When it goes quiet, the pill shrinks back to 10 dots. It also needs processing and error states.
- Speech-to-text: streaming recognition with partial transcripts, behind a provider abstraction (local `whisper-rs` behind a feature flag, plus cloud STT).
- Text-to-speech: a provider abstraction with a feminine default voice that is warm and natural (macOS AVSpeechSynthesizer premium voices plus cloud providers). Voice preview, speed, volume, and output device.
- Conversation: barge-in to interrupt Juno while she speaks, and a continuous voice mode with voice activity detection that never activates silently.
- Voice history syncs with chat. Every voice setting persists and is applied.

**M4 — Agents & Agent Studio (§6):** an agent runtime with tool calling. Agent Studio covers create, edit, clone, delete, import/export, test, and versioning. Avatars can be uploaded, picked from a built-in library, AI-generated, or color-customized. Each agent has its own tools, skills, memory, permissions, budgets, and limits. Presence states reflect what the agent is actually doing. Ship editable templates: Atlas, Nova, Pixel, Coder, Sage, Sentinel, Echo.

**M5 — Swarms & Chains (§7, §8):**
- A swarm planner with parallel and sequential execution, dependencies, agent-to-agent messages, shared context, retries, approvals, verification, concurrency limits, budgets, cancel, and pause/resume.
- A live swarm visualization driven by real events. Agent Rooms.
- A visual chain builder with every node type listed in §8 (React Flow is fine), plus generating a chain from natural language.

**M6 — Computer Control (§9):**
- Control: ScreenCaptureKit capture, AX accessibility, mouse and keyboard input via CGEvent/enigo, app and window management, clipboard, multi-monitor support.
- Live control panel with pause, resume, stop, and user takeover.
- AI cursor: a click-through, always-on-top overlay window.
- Actions are verified and retried, with approval for sensitive steps.

**M7 — Browser (§10):** a built-in multi-tab browser (Tauri webviews) with history, bookmarks, downloads, and persistent profiles. Automation covers DOM extraction, form filling, and screenshots. Agents need their own browser permission, separate from computer control. Untrusted pages get zero privileged IPC.

**M8 — Ecosystem & Dev environment (§11, §12, §20):**
- MCP client over STDIO and Streamable HTTP: tool discovery, schemas, testing, logs, health checks, assigning tools to agents.
- Skills compatible with `SKILL.md`: import from a local folder or Git, a review step that treats skills as untrusted until approved, and a marketplace UI listing only skills that really exist.
- REST, OpenAPI, and webhook integrations.
- Dev environment: PTY terminal, sandboxed code execution, Git/GitHub, execution traces, and token/prompt inspectors.

**M9 — Productivity (§3, §14, §16–19):**
- Secretary: tasks, calendar, reminders, notes, contacts, and a daily briefing.
- Communications connectors (Gmail, Outlook, Telegram, Discord, and others) using official OAuth or APIs only. **Sending requires approval.**
- Research engine with real citations and never-invented sources.
- Creative Studio that generates real files (DOCX, PDF, XLSX via `exceljs`, PPTX, charts) with preview and open/export.
- Automation Studio: workflows with schedules, triggers, run history, and versioning.
- Project workspaces, and hybrid memory retrieval.

**M10 — Polish (§22–25, §28):**
- Performance, accessibility, and security hardening (prompt-injection defenses, encrypting sensitive data, data export and delete).
- A local API server and CLI. Docs: README, permissions guide, honest limitations.
- Walk through all **30 acceptance tests in §28** and fix every failure.
- Push a `v0.1.0` tag so CI publishes the draft release with the `.dmg`.

## Hard rules
- **No fake functionality, ever.** That means no placeholder handlers, mock provider replies, invented stats, or simulated automation. If something can't work, for example because the OS doesn't allow it or an external provider isn't configured, the UI must say so honestly and explain how to set it up.
- **Never claim a milestone is done** without running every check in `AGENTS.md`, confirming the GitHub Actions run on `main` is green (`gh run list` / `gh run view`), and testing the feature's acceptance criteria.
- **Keep code modular.** No giant components or monolithic files. Business logic goes in `juno-core`; `src-tauri` stays thin.
- **macOS-native code** sits behind `#[cfg(target_os = "macos")]`, with honest stubs elsewhere, so the Linux CI job keeps passing.
- **Write tests:** after each milestone, update `README.md` and add a short `docs/progress.md` entry listing what works, what's tested, and what limitations remain.

Start with Task 0 now.
