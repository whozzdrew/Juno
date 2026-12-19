# JUNO — MASTER PRODUCT & DEVELOPMENT SPEC

> Source of truth supplied by the product owner. Project decisions recorded at the bottom.

## 1. PRODUCT VISION

Build **Juno**, a premium, local-first, AI-powered desktop assistant that acts as a personal secretary, intelligent companion, autonomous agent platform, and computer operator. Juno is not another chatbot. It combines the best ideas behind ChatGPT, Claude, Grok, Manus, OpenClaw, WhisperFlow, Cursor, and modern automation platforms into one cohesive desktop application.

The user opens Juno, describes what they want in natural language, and Juno figures out how to accomplish it. Examples:
- "Research the best hosting providers for my project and compare their prices."
- "Check my emails, summarize the important ones, and prepare replies."
- "Build a website for this business."
- "Find potential clients and organize them in a spreadsheet."
- "Open my browser, visit these websites, and collect the information."
- "Ask three agents to independently research this topic and combine their findings."
- "Review this repository, identify bugs, and implement the fixes."
- "Organize my tasks for tomorrow."
- "Create a presentation using these documents."
- "Remember this project and continue working on it tomorrow."

Juno understands the task, plans, selects models and tools, delegates to agents when useful, executes, verifies, and presents finished output.

**Core philosophy: Juno should be able to do things, not just talk about doing things.** It must feel like a real, polished desktop application people want to use every day.

## 2. DESIGN & USER EXPERIENCE

Professional, distinctive, premium interface.

Direction: minimal and sophisticated; modern desktop-native; excellent typography and spacing; smooth purposeful animations; clear hierarchy; consistent design system; carefully designed dark and light themes; subtle borders, surfaces, depth; beautiful empty and loading states; high-quality icons/illustrations; responsive layouts; no clutter.

Avoid: generic AI dashboards; excessive gradients; purple-and-blue AI aesthetics; random glows; rounded cards around everything; emoji navigation; fake graphs/statistics; overly complicated UIs; excessive animation; unnecessary glassmorphism. Do not copy another product's UI.

Application shell: collapsible sidebar; main content; contextual right panels; global command launcher; global search; notification center; profile & settings; persistent status indicators; background task indicators. Full keyboard navigation and shortcuts.

Navigation areas: Home, Chat, Agents, Swarms, Chains, Workflows, Computer, Browser, Communications, Research, Creative Studio, Projects, Skills & MCP, Memory, Analytics, Settings. Use sensible subnavigation.

## 3. HOME — COMMAND CENTER

Personalized greeting; daily briefing; reminders; today's tasks; upcoming calendar events; recent conversations; recent projects; active agent executions; running workflows; pending approvals; recent activity; quick actions; context-based suggested tasks.

Live operational dashboard: active agents, swarms, running chains, workflows, current computer activity, browser sessions, pending approvals, completed tasks, failed executions, provider availability, model usage, token consumption, execution costs, background jobs. **All from real application state. Never invented statistics.**

## 4. CHAT

Multiple conversations; folders; search; projects; file/image/PDF/document/code attachments; voice input/output; streaming; markdown; syntax highlighting; tables; math; web search; deep research; model selection; reasoning modes; custom instructions; conversation memory; edit messages; regenerate; stop; copy; branch; compare model responses; save responses; export.

Intelligent task detection — execution modes: normal response, single agent, swarm, chain, web research, browser automation, desktop control, code execution, document generation, external API, scheduled automation. User can override.

Slash commands: `/swarm /chain /research /computer /browser /code /plan /delegate /agents /models /voice /workflows` — must open real UIs or start real operations.

## 5. VOICE — CORE FEATURE (WhisperFlow-inspired)

### 5.1 Global push-to-talk
Default: hold `Fn` → floating pill appears → listening → reacts to voice → release → transcribe & process → respond with text and speech. Works while in other apps (subject to OS permissions). Support hold-to-talk, toggle-to-talk, configurable shortcut, conflict detection, mic permission management, mic selection, Escape cancels, optional activation sound, clear recording indicators.
macOS `Fn` is special: implement the most reliable native mechanism (e.g. CGEventTap / NSEvent flagsChanged with Input Monitoring / Accessibility permission) and provide configurable alternatives. Never pretend it works if the OS doesn't expose it.

### 5.2 Floating voice pill
Small, dark, horizontal pill with a subtle row of animated dots (user reference). Minimal, dark, compact, rounded, elegant, always-on-top when active, separate window, draggable, smoothly animated. States: Idle (compact, subtle dots); Listening (expands, dots/waveform react to mic volume, organic); Speaking (reacts to actual voice activity); Processing (subtle animation); Responding (animated from actual TTS playback levels); Completed (returns compact); Error (small clear error). Spring animations, **real amplitude data only — no random animation**. Must not obstruct work.

### 5.3 Two-way conversation
Streaming STT, partial transcripts, TTS, audio streaming, context, turn-taking, interruption (barge-in), immediate cancel, language detection where supported, configurable language, voice history synced with chat.

### 5.4 Default voice
Feminine: warm, friendly, natural, clear, professional, conversational, calm but not monotone, not robotic, not overly high-pitched; recognizable as Juno. Users can preview voices, choose feminine voices, speed, volume, enable/disable speech, auto speech vs text-only, interrupt, choose output device. TTS provider abstraction (local engines + cloud); no hardcoded or assumed paid provider.

### 5.5 Full voice mode
Explicit activation, continuous listening while active, VAD, end-of-speech detection, natural flow, interruption, clear mic indicator, easy exit, **never** records when inactive or silently activates.

## 6. AGENT SYSTEM
Agent fields: name, unique avatar, description, personality, role, specialization, system prompt, model, provider, tools, skills, MCP connections, memory, permissions, execution limits, budget limits, version, activity history.
Avatars: AI-generated, uploaded, built-in library, custom colors, editing, previews. Displayed in chat, swarms, profiles, activity feeds, notifications, workflow nodes, timelines.
Presence states (real): Idle, Thinking, Working, Communicating, Waiting, Paused, Completed, Failed.
Agent Studio: create, edit, clone, delete, import, export, test, assign models, prompts, tools, skills, MCP, memory, permissions, budgets, limits, history, versioning.
Templates: Atlas (orchestrator), Nova (research), Pixel (design), Coder (software), Sage (analysis), Sentinel (security), Echo (communications) — editable.

## 7. SWARMS
Process: receive → analyze complexity → plan → identify specializations → select agents → assign subtasks → parallel where possible → coordinate communication → share context → resolve dependencies → verify → combine → deliver.
Features: auto/manual agent selection, parallel & sequential, agent-to-agent messaging, shared context, dependencies, retries, failure recovery, approval checkpoints, verification, configurable concurrency, budgets, token tracking, cancel, pause/resume.
Live visualization (from real events): agents, avatars, tasks, status, dependencies, progress, communications, model, tokens, time, errors.
Agent Rooms: persistent collaboration rooms per project/task; inspect discussions, decisions, assignments, outputs.

## 8. CHAINS
Visual builder. Node types: Agent, Model, Prompt, Browser, Computer, MCP tool, API request, File input, Document generation, Condition, Loop, Delay, Schedule, Webhook, Human approval, Parallel branch, Merge, Error handler, Input, Output.
Capabilities: drag-drop, connect, configure, branch, parallel, conditional, loops, retry policies, error handling, approvals, history, debugging, templates, import/export. Generate from natural language then edit visually.

## 9. COMPUTER CONTROL
Native control with explicit permission: screen capture, screen understanding, mouse move/click, keyboard, scroll, drag-drop, window management, app launch/switch, clipboard, multi-monitor, screenshot analysis, accessibility integration. Native APIs preferred, visual automation when needed.
Live UI: screen preview, current action, current app, agent, timeline, pause, resume, stop, user takeover.
AI cursor overlay: distinct, smooth, click indicators, target highlight, reacts to operations, never interferes with input (click-through window).
Reliability: verify important actions, reassess & recover on failure. Pause/stop/take control/approve sensitive ops/review actions.

## 10. BUILT-IN BROWSER
Tabs, windows, address bar, bookmarks, history, downloads, persistent sessions, profiles, auth, screenshots, DOM inspection, devtools, interaction, form filling, extraction, uploads, downloads, automation. Agents use it with explicit permission. Optional connection to external browser/profile without silently accessing private sessions. Browser permissions separate from computer permissions.

## 11. SKILLS
Claude Code-style `SKILL.md` compatible. Import local, install from Git, create, edit, enable/disable, remove, update, assign to agents, share, metadata, dependencies, test. Marketplace: official, community, categories, search, descriptions, creators, versions, compatibility, permissions, ratings, reviews. Imported skills untrusted until reviewed; never bypass permissions.

## 12. MCP & INTEGRATIONS
MCP STDIO + remote HTTP (Streamable HTTP/SSE). Add/edit/remove/enable/disable servers, auth, secure env vars, tool discovery, schema inspection, test tools, assign to agents, permissions, logs, health. Also REST APIs, custom endpoints, webhooks, OpenAPI, external app integrations — clear permission boundaries.

## 13. PROVIDERS & MODEL ROUTING
OpenAI, Anthropic, Google Gemini, OpenRouter, NVIDIA NIM, Ollama, custom OpenAI-compatible. Add/remove keys, base URLs, discover models, manual models, defaults, per-agent models, fallbacks, test connection, health, latency, tokens, costs.
Router by complexity, capabilities, context window, tool support, multimodal, latency, availability, preferences, budget. Detect and expose capability differences. Fallback + graceful errors. Keys in OS credential storage (macOS Keychain).

## 14. PERSONAL SECRETARY
Briefings, tasks, calendar, deadline & follow-up reminders, notes, contacts, project tracking, meeting prep, activity summaries.
Communications architecture: Gmail, Outlook, WhatsApp, Telegram, Discord, others. Read, summarize, categorize, flag important, draft replies, extract tasks, organize contacts, follow-ups, schedule meetings. **Sending requires approval by default.** Trusted automations explicit, logged. Never bypass platform restrictions/auth.

## 15. MEMORY
Persistent: preferences, project context, conversation context, agent memory, decisions, instructions, documents, research, notes, contacts, tasks. Search, review, edit, delete, export, permissions, project-scoped, agent-scoped, disable. Relevant retrieval (indexing: FTS5 + optional embeddings), not blind injection. Transparent and controllable.

## 16. RESEARCH
Web search, multi-source, deep research, multi-agent, source verification, citations, PDF/doc analysis, comparisons, competitor research, extraction, notes, saved sources, reports, knowledge graphs. Distinguish sourced facts from assumptions. **Never fabricate sources.**

## 17. CREATIVE STUDIO
Documents, PDFs, Word, spreadsheets, presentations, images, videos, diagrams, charts, visualizations, audio transcription, voice generation. Editable where possible, previews, file management, export, project organization. **No fake download buttons.**

## 18. AUTOMATION STUDIO
Visual workflows using agents, browser, computer, APIs, MCP, files, conditions, delays, loops, schedules, webhooks, approvals. NL generation, templates, scheduling, triggers, logs, errors, retries, versioning, pause/resume, history. Persist and run in background when OS allows.

## 19. PROJECT WORKSPACES
Overview, conversations, agents, swarms, chains, files, notes, tasks, research, workflows, memory, activity, settings. Agents access project context per permissions.

## 20. DEVELOPER ENVIRONMENT
Integrated terminal (persistent PTY sessions), code execution (Python/JS), Git & GitHub, repo inspection, file editing, env config, local API server, agent SDK, MCP inspector, tool debugger, execution traces, prompt debugger, token inspector, CLI, headless mode, Docker where supported. Safe execution; never run untrusted code unrestricted on host.

## 21. GLOBAL DESKTOP EXPERIENCE
Global shortcut, floating voice pill, menu bar/tray, background operation, notifications, global launcher, quick-access widget, clipboard assistance, screenshot analysis, startup options, background task monitoring. Main window need not be foreground. Explain OS limits.

## 22. SECURITY & PERMISSIONS
Central permission system for: agents, browser, computer, files, terminal, MCP, API, network, microphone, message sending, integrations, spending, execution limits.
Approval by default: sending messages, purchases, deleting important data, untrusted scripts, security changes, sharing private info, irreversible ops.
Also: secure credential storage, encrypted sensitive data, audit logs, prompt-injection protection, sandboxing, network restrictions, boundaries, cancel, recovery, data export, data deletion. Web content, files, model outputs, tool responses are untrusted data and never override system instructions or policy.

## 23. ANALYTICS
Track model usage, tokens, provider usage, execution time, estimated costs, agent/swarm/workflow activity, success/failure, tool usage, latency. Charts, history, agent & provider performance, cost breakdowns, searchable logs, details. Never fabricate; mark estimated vs confirmed costs.

## 24. SETTINGS
General, Appearance, AI Providers, Models, Agents, Computer Control, Browser, Voice, MCP, Skills, Memory, Notifications, Privacy, Security, Keyboard Shortcuts, Storage, Advanced. **Every setting works, persists, and is applied.**
Voice settings: PTT activation, global shortcut, hold/toggle, default feminine voice, voice selection, previews, speed, volume, auto spoken responses, continuous mode, STT language, mic selection, output selection, mic permissions.

## 25. TECHNICAL ARCHITECTURE
Tauri 2; React + TypeScript (strict) + Tailwind + Framer Motion; Rust native layer (OS APIs, shortcuts, audio); SQLite + local indexing + file storage. Modular services, typed internal APIs, event-driven execution, background tasks, provider abstraction, secure credentials.
Core services: Application Shell, Chat Service, Model Router, Provider Manager, Agent Runtime, Agent Orchestrator, Swarm Engine, Chain Engine, Computer Control, Browser Automation, Voice Engine, Speech Recognition, TTS, MCP Manager, Skills Manager, Memory Service, Workflow Engine, Research Engine, File Service, Integration Manager, Permission Manager, Notification Service, Analytics Service. No giant components or monolithic backend files.

## 26. PHASES
1 Foundation (shell, design system, nav, DB, persistence, settings, global state, native foundation)
2 AI Chat (providers, model selection, real APIs, streaming, history, attachments, projects, memory foundations)
3 Voice (mic, global shortcut, PTT, pill, audio-reactive anim, STT, feminine voices, TTS, full voice mode, interruption)
4 Agents (runtime, studio, avatars, configs, tools, skills, memory, permissions)
5 Orchestration (swarms, parallel, agent comms, chains, visualization, recovery)
6 Computer Control (capture, accessibility, mouse/keyboard, app mgmt, AI cursor, verification, permissions)
7 Browser (built-in, automation, sessions, inspection, agent integration)
8 Ecosystem (MCP, skills marketplace, integrations, APIs)
9 Productivity (secretary, comms, research, creative, automation, projects)
10 Polish (perf, security, a11y, reliability, errors, tests, docs, production readiness)
Each phase produces working functionality before moving on.

## 27. NON-NEGOTIABLE RULES
No fake functionality: no dead buttons, no fabricated activity, no simulated computer control, no pretend workflow runs, no fake model responses, no unverified completion claims.
Real persistence across restarts: conversations, agents, configs, avatars, projects, workflows, chains, providers, settings, memory, execution history.
Real integrations; if a provider is needed, implement properly and explain configuration. No silent fakes.
Error handling everywhere: loading, empty, permission denial, network failures, API errors, limits, timeouts, cancellation, failures, recovery.
Code quality: strict TS, modular, consistent naming, types, tests, secure storage, docs, minimal deps, no duplication.
Honest limitations: explain unsupported capabilities and offer the best legitimate alternative.

## 28. ACCEPTANCE TESTS
1 Connect provider. 2 Select model. 3 Real streamed message. 4 Save/reopen conversations. 5 Create/configure agent. 6 Unique avatar. 7 Real agent task. 8 Swarm. 9 Real-time progress. 10 Chain execution. 11 Save/reload workflows. 12 Connect MCP server. 13 Import skill. 14 Browser automation. 15 Desktop control with permission. 16 Live AI cursor. 17 Pause/resume computer execution. 18 Global push-to-talk. 19 Pill reacts to real audio. 20 Transcribe speech. 21 Feminine TTS response. 22 Interrupt speech. 23 Voice settings persist. 24 Generate & open a real document. 25 Data persists. 26 Permissions enforced. 27 Provider/network failures handled. 28 Real usage & history. 29 Graceful recovery. 30 Sensitive actions require approval.

## 29. FINAL STANDARD
A new category of desktop software: assistant + voice + agent team + computer operator + browser automation + research + secretary + productivity + extensible platform — coherent, not 15 bolted-on tools. Ultimate test: press `Fn`, speak, release, and Juno decides whether to answer, browse, control the desktop, or delegate to a swarm. **Build the real product, not a prototype disguised as a finished application.**

When finished, build it with GitHub Actions.

---

## Project decisions (from product owner)
- **Target platform: macOS only.** GitHub Actions must build signed-optional `.dmg`/`.app` bundles on `macos-latest` (universal or arm64 + x86_64). Fn push-to-talk targets macOS natively.
- **Not-yet-built sections** appear in navigation with an honest "coming in phase N" empty state and **no fake controls**.
- **Juno mascot / visual identity** (`docs/assets/juno-mascot.png`, 1024×1024 PNG): minimal soft-matte 3D black 6-lobe cloud silhouette tilted slightly counter-clockwise with two elongated tilted white pill eyes. Use this exact character as Juno's macOS app icon (generate Tauri `.icns` and PNG icon sizes from it), sidebar brand emblem, menu bar icon silhouette, loading/empty-state mark, and Juno's default assistant avatar in Chat.
- **Floating voice pill reference** (`docs/assets/voice-pill-reference.png`, 224×84 PNG): compact horizontal stadium pill (`border-radius: 9999px`), deep near-black interior (`#121212`), crisp warm off-white outer border rim (`~1.5–2px`), and a centered single horizontal row of **10 muted-gray circular dots** in its compact idle state.
- **Voice pill dynamic interaction (WhisperFlow-style)**: when the user talks (Listening/Speaking) or Juno responds (TTS playback), the pill smoothly **expands wider horizontally** with spring physics, and the **10 dots morph and stretch vertically into animated wave lines/bars** driven by real microphone / TTS audio amplitude/frequency bands (never random). When quiet or completed, the bars smoothly morph back into the 10 circular dots and the pill contracts back to its compact idle width.
- Repository: github.com/whozzdrew/Juno (empty `main` at start). Dev VM is Linux; macOS-native code must compile in CI (`macos-latest`) — use `#[cfg(target_os = "macos")]` and keep Linux `cargo check` green where feasible.
