export type NavId =
  | "home"
  | "chat"
  | "agents"
  | "swarms"
  | "chains"
  | "workflows"
  | "computer"
  | "browser"
  | "communications"
  | "research"
  | "creative"
  | "projects"
  | "skills_mcp"
  | "memory"
  | "analytics"
  | "settings";

export type NavGroup = "Workspace" | "Orchestration" | "Operate" | "Knowledge" | "System";

export interface NavItem {
  id: NavId;
  label: string;
  group: NavGroup;
  phase: number;
  built: boolean;
  shortcut?: string;
  summary: string;
  plannedCapabilities: string[];
}

/** All 16 navigation areas defined in docs/SPEC.md §2. */
export const NAV_ITEMS: readonly NavItem[] = [
  {
    id: "home",
    label: "Home",
    group: "Workspace",
    phase: 1,
    built: true,
    shortcut: "Cmd+1",
    summary: "Command center showing real application state, active jobs, and approvals.",
    plannedCapabilities: [],
  },
  {
    id: "chat",
    label: "Chat",
    group: "Workspace",
    phase: 2,
    built: false,
    shortcut: "Cmd+2",
    summary:
      "Multi-conversation local-first chat with streaming, branching, attachments, model comparison, and slash commands.",
    plannedCapabilities: [
      "Real SSE streaming with OpenAI, Anthropic, Gemini, OpenRouter, NVIDIA NIM, Ollama, and custom OpenAI-compatible endpoints",
      "Folders, project linking, branching trees, and side-by-side model comparison",
      "Safe GFM markdown, syntax highlighting, tables, math, and local file attachments",
      "Intelligent task detection across 11 execution modes with explicit user override",
    ],
  },
  {
    id: "projects",
    label: "Projects",
    group: "Workspace",
    phase: 2,
    built: false,
    summary:
      "Unified project workspaces linking conversations, agents, files, notes, tasks, research, and scoped memory.",
    plannedCapabilities: [
      "Project-scoped instructions, default models, budgets, and permission overrides",
      "Unified overview across conversations, files, tasks, research, and activity",
      "Isolated local context boundaries preventing accidental cross-project leaks",
    ],
  },
  {
    id: "agents",
    label: "Agents",
    group: "Orchestration",
    phase: 4,
    built: false,
    shortcut: "Cmd+3",
    summary:
      "Agent Studio and live runtime for specialized autonomous assistants with unique avatars, limits, and versioning.",
    plannedCapabilities: [
      "7 editable templates: Atlas, Nova, Pixel, Coder, Sage, Sentinel, and Echo",
      "Unique avatars (built-in library, custom colors, upload, and optional AI generation)",
      "Real 8-state presence tracking, tool grants, budgets, and rollback versioning",
    ],
  },
  {
    id: "swarms",
    label: "Swarms",
    group: "Orchestration",
    phase: 5,
    built: false,
    shortcut: "Cmd+4",
    summary:
      "Multi-agent orchestration coordinating parallel and sequential subtasks with persistent Agent Rooms.",
    plannedCapabilities: [
      "Auto and manual agent selection with dependency DAG planning and cycle validation",
      "Real-time execution graph driven strictly by backend events and token budgets",
      "Persistent collaboration rooms recording agent messages, decisions, and outputs",
    ],
  },
  {
    id: "chains",
    label: "Chains",
    group: "Orchestration",
    phase: 5,
    built: false,
    shortcut: "Cmd+5",
    summary:
      "Visual 20-node workflow graph builder with branching, bounded loops, error handlers, and approval checkpoints.",
    plannedCapabilities: [
      "Drag-and-drop graph editor covering all 20 node types from SPEC §8",
      "Step-by-step execution debugger, retry policies, and import/export",
      "Natural-language draft generator validated before saving or running",
    ],
  },
  {
    id: "workflows",
    label: "Workflows",
    group: "Orchestration",
    phase: 9,
    built: false,
    shortcut: "Cmd+6",
    summary:
      "Automation Studio for versioned, scheduled, and trigger-driven background workflows.",
    plannedCapabilities: [
      "Manual, cron, webhook, and event triggers with immutable version snapshots",
      "Pause, resume, retry policies, and full step execution history",
      "Honest sleep/quit disclosures when macOS suspends background execution",
    ],
  },
  {
    id: "computer",
    label: "Computer",
    group: "Operate",
    phase: 6,
    built: false,
    shortcut: "Cmd+7",
    summary:
      "Explicitly permitted native macOS screen capture, accessibility inspection, input control, and AI cursor overlay.",
    plannedCapabilities: [
      "ScreenCaptureKit frame capture and AXUIElement inspection with TCC gates",
      "Live preview, action timeline, pause, resume, stop, and instant user takeover",
      "Dedicated click-through AI cursor overlay reflecting only real executed actions",
    ],
  },
  {
    id: "browser",
    label: "Browser",
    group: "Operate",
    phase: 7,
    built: false,
    shortcut: "Cmd+8",
    summary:
      "Built-in multi-tab browser with isolated profiles, DOM extraction, and approval-gated agent automation.",
    plannedCapabilities: [
      "Persistent isolated profiles kept separate from OS browser sessions",
      "Dedicated Browser permission boundary isolated from Computer Control",
      "Optional opt-in connection to user-launched external Chromium CDP",
    ],
  },
  {
    id: "communications",
    label: "Communications",
    group: "Operate",
    phase: 9,
    built: false,
    summary:
      "Personal secretary inbox, drafts, tasks, calendar, reminders, and contacts with approval-gated sending.",
    plannedCapabilities: [
      "Local-first tasks, calendar (ICS/optional CalDAV), reminders, notes, and contacts",
      "Connectors for Gmail, Outlook, Telegram, Discord, IMAP/SMTP, and WhatsApp Business",
      "Mandatory approval queue before sending any outbound message by default",
    ],
  },
  {
    id: "research",
    label: "Research",
    group: "Knowledge",
    phase: 9,
    built: false,
    summary:
      "Multi-source deep research distinguishing verified sourced facts from assumptions with saved citations.",
    plannedCapabilities: [
      "Pluggable search providers (Brave, Tavily, SearXNG, custom) with zero fake results",
      "SQL-enforced fact-vs-assumption ledger requiring real source IDs for facts",
      "Saved sources, PDF/document extraction, comparisons, and knowledge graphs",
    ],
  },
  {
    id: "creative",
    label: "Creative Studio",
    group: "Knowledge",
    phase: 9,
    built: false,
    summary:
      "Real local document, spreadsheet, presentation, diagram, chart, and audio artifact generation.",
    plannedCapabilities: [
      "Generate and verify real Markdown, HTML, PDF, DOCX, XLSX (via exceljs), CSV, and PPTX files",
      "Mermaid/SVG diagrams, charts, STT transcription, and TTS voice exports",
      "Download and reveal controls enabled only when verified files exist on disk",
    ],
  },
  {
    id: "skills_mcp",
    label: "Skills & MCP",
    group: "Knowledge",
    phase: 8,
    built: false,
    summary:
      "SKILL.md manager, MCP STDIO/HTTP tool inspector, external REST/OpenAPI integrations, and sandboxed developer tools.",
    plannedCapabilities: [
      "Claude Code-style SKILL.md import (local/Git) marked untrusted until reviewed",
      "MCP STDIO and Streamable HTTP/SSE clients with Keychain-stored env secrets",
      "Schema inspector, redacted logs, and approval-gated developer utilities",
    ],
  },
  {
    id: "memory",
    label: "Memory",
    group: "Knowledge",
    phase: 2,
    built: false,
    summary:
      "Transparent, scoped persistent memory backed by SQLite FTS5 indexing and optional semantic embeddings.",
    plannedCapabilities: [
      "Global, project, agent, and conversation scopes with explicit enable/disable controls",
      "Full inspection, edit, export, and cascading delete (excluded when encrypted)",
      "Foundation FTS5 index is already live via Global Search (Cmd+Shift+F)",
    ],
  },
  {
    id: "analytics",
    label: "Analytics",
    group: "System",
    phase: 1,
    built: true,
    shortcut: "Cmd+9",
    summary: "Real SQLite usage, token, latency, and estimated vs. confirmed cost reporting.",
    plannedCapabilities: [],
  },
  {
    id: "settings",
    label: "Settings",
    group: "System",
    phase: 1,
    built: true,
    shortcut: "Cmd+,",
    summary: "All 17 application settings sections with live persistence and honest Phase N states.",
    plannedCapabilities: [],
  },
];

export type SettingsSectionId =
  | "general"
  | "appearance"
  | "ai_providers"
  | "models"
  | "agents"
  | "computer_control"
  | "browser"
  | "voice"
  | "mcp"
  | "skills"
  | "memory"
  | "notifications"
  | "privacy"
  | "security"
  | "keyboard_shortcuts"
  | "storage"
  | "advanced";

export interface SettingsSectionMeta {
  id: SettingsSectionId;
  label: string;
  phase: number;
  built: boolean;
  summary: string;
  plannedCapabilities?: string[];
}

/** All 17 Settings sections from docs/SPEC.md §24. */
export const SETTINGS_SECTIONS: readonly SettingsSectionMeta[] = [
  {
    id: "general",
    label: "General",
    phase: 1,
    built: true,
    summary: "Profile display name, startup behavior, and menu bar tray close preferences.",
  },
  {
    id: "appearance",
    label: "Appearance",
    phase: 1,
    built: true,
    summary: "Theme selection (Dark, Light, System), sidebar layout, and motion preferences.",
  },
  {
    id: "ai_providers",
    label: "AI Providers",
    phase: 2,
    built: false,
    summary: "Connect API keys stored in macOS Keychain for OpenAI, Anthropic, Gemini, OpenRouter, NVIDIA NIM, Ollama, and custom endpoints.",
    plannedCapabilities: [
      "Write-only Keychain credential storage with masked last-4 indicators",
      "Custom base URLs, live connection health checks, and latency measurement",
    ],
  },
  {
    id: "models",
    label: "Models",
    phase: 2,
    built: false,
    summary: "Model discovery, defaults, fallback routing rules, capability badges, and local pricing overrides.",
    plannedCapabilities: [
      "Capability exposure (context window, tools, vision, reasoning, streaming)",
      "Editable fallback pricing table clearly distinguishing estimated vs. confirmed cost",
    ],
  },
  {
    id: "agents",
    label: "Agents",
    phase: 4,
    built: false,
    summary: "Default agent execution limits, budget caps, and avatar preferences.",
    plannedCapabilities: [
      "Default max steps, token caps, and USD budget circuit breakers",
      "Template reset and import trust defaults",
    ],
  },
  {
    id: "computer_control",
    label: "Computer Control",
    phase: 6,
    built: false,
    summary: "ScreenCaptureKit capture settings, accessibility verification, panic hotkey, and AI cursor overlay controls.",
    plannedCapabilities: [
      "Live macOS Screen Recording and Accessibility TCC status guides",
      "Display selection, capture retention policy, and global panic takeover hotkey",
    ],
  },
  {
    id: "browser",
    label: "Browser",
    phase: 7,
    built: false,
    summary: "Isolated browser profiles, domain allowlists/denylists, and optional external Chromium CDP settings.",
    plannedCapabilities: [
      "Per-profile cookie isolation kept strictly separate from OS default browser",
      "Explicit opt-in loopback CDP endpoint configuration",
    ],
  },
  {
    id: "voice",
    label: "Voice",
    phase: 3,
    built: false,
    summary: "Push-to-talk (hold Fn), WhisperFlow floating pill, STT engines, feminine default voice, and audio device selection.",
    plannedCapabilities: [
      "All 14 §24 voice fields including hold/toggle mode, fallback hotkey, and Globe key conflict guide",
      "Feminine TTS voice selection, previews, speed, volume, and auto-speech toggle",
      "Real CoreAudio input/output device pickers and macOS microphone TCC management",
    ],
  },
  {
    id: "mcp",
    label: "MCP",
    phase: 8,
    built: false,
    summary: "Manage STDIO and remote Streamable HTTP/SSE MCP servers, environment secret references, and health checks.",
    plannedCapabilities: [
      "Tool schema discovery, approval rules, and redacted transport logs",
    ],
  },
  {
    id: "skills",
    label: "Skills",
    phase: 8,
    built: false,
    summary: "Review policies and configurable registry URLs for imported SKILL.md packages.",
    plannedCapabilities: [
      "Strict untrusted-by-default review gating before any script execution",
    ],
  },
  {
    id: "memory",
    label: "Memory",
    phase: 2,
    built: false,
    summary: "Global/project/agent memory switches, retrieval limits, and optional embedding provider configuration.",
    plannedCapabilities: [
      "FTS5 retrieval tuning, encryption defaults, and full memory export/delete",
    ],
  },
  {
    id: "notifications",
    label: "Notifications",
    phase: 1,
    built: true,
    summary: "In-app inbox alerts, macOS notification toggles, sound, and quiet hours.",
  },
  {
    id: "privacy",
    label: "Privacy",
    phase: 1,
    built: true,
    summary: "Local-only defaults, log secret redaction, and diagnostic export safeguards.",
  },
  {
    id: "security",
    label: "Security",
    phase: 1,
    built: true,
    summary: "13-domain permission manager, trusted rules, pending approvals, and hash-chained audit log verification.",
  },
  {
    id: "keyboard_shortcuts",
    label: "Keyboard Shortcuts",
    phase: 1,
    built: true,
    summary: "In-app keymap with live conflict detection (global OS shortcuts arrive in Phase 3).",
  },
  {
    id: "storage",
    label: "Storage",
    phase: 1,
    built: true,
    summary: "Real $APP_DATA disk usage breakdown, SQLite backups (VACUUM INTO), vacuum, and non-secret JSON export.",
  },
  {
    id: "advanced",
    label: "Advanced",
    phase: 1,
    built: true,
    summary: "Logging level, SQLite schema/integrity status, platform capabilities, and macOS TCC preflight checks.",
  },
];

export const NAV_GROUPS: readonly NavGroup[] = [
  "Workspace",
  "Orchestration",
  "Operate",
  "Knowledge",
  "System",
];
