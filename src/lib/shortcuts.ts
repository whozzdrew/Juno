import type { NavId } from "@/types/nav";

export interface ParsedShortcut {
  mod: boolean;
  meta: boolean;
  ctrl: boolean;
  shift: boolean;
  alt: boolean;
  key: string;
}

export interface ShortcutActionMeta {
  id: string;
  label: string;
  nav?: NavId;
  skipInEditable?: boolean;
}

/** Single source of truth for all 13 configurable in-app shortcuts. */
export const SHORTCUT_ACTIONS: readonly ShortcutActionMeta[] = [
  { id: "command_launcher", label: "Command Launcher" },
  { id: "global_search", label: "Global Search" },
  { id: "open_settings", label: "Open Settings", nav: "settings" },
  { id: "toggle_sidebar", label: "Toggle Sidebar", skipInEditable: true },
  { id: "nav_home", label: "Go to Home", nav: "home" },
  { id: "nav_chat", label: "Go to Chat", nav: "chat" },
  { id: "nav_agents", label: "Go to Agents", nav: "agents" },
  { id: "nav_swarms", label: "Go to Swarms", nav: "swarms" },
  { id: "nav_chains", label: "Go to Chains", nav: "chains" },
  { id: "nav_workflows", label: "Go to Workflows", nav: "workflows" },
  { id: "nav_computer", label: "Go to Computer", nav: "computer" },
  { id: "nav_browser", label: "Go to Browser", nav: "browser" },
  { id: "nav_analytics", label: "Go to Analytics", nav: "analytics" },
];

export function parseShortcut(raw: string): ParsedShortcut | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;

  const endsWithPlus = trimmed === "+" || trimmed.endsWith("++");
  const body = trimmed === "+" ? "" : endsWithPlus ? trimmed.slice(0, -2) : trimmed;

  const parsed: ParsedShortcut = {
    mod: false,
    meta: false,
    ctrl: false,
    shift: false,
    alt: false,
    key: endsWithPlus ? "+" : "",
  };

  if (body) {
    const parts = body.split("+");
    for (const part of parts) {
      const token = part.trim().toLowerCase();
      if (!token) return null;
      if (token === "mod") {
        if (parsed.mod) return null;
        parsed.mod = true;
      } else if (token === "cmd" || token === "meta" || token === "command") {
        if (parsed.meta) return null;
        parsed.meta = true;
      } else if (token === "ctrl" || token === "control") {
        if (parsed.ctrl) return null;
        parsed.ctrl = true;
      } else if (token === "shift") {
        if (parsed.shift) return null;
        parsed.shift = true;
      } else if (token === "alt" || token === "option" || token === "opt") {
        if (parsed.alt) return null;
        parsed.alt = true;
      } else {
        if (parsed.key) return null;
        if (token === "plus") parsed.key = "+";
        else if (token === "space") parsed.key = " ";
        else if (token === "comma") parsed.key = ",";
        else parsed.key = token;
      }
    }
  }

  return parsed.key ? parsed : null;
}

export function normalizeShortcut(raw: string): string | null {
  const parsed = parseShortcut(raw);
  if (!parsed) return null;
  const parts: string[] = [];
  if (parsed.mod) parts.push("mod");
  if (parsed.ctrl) parts.push("ctrl");
  if (parsed.meta) parts.push("meta");
  if (parsed.alt) parts.push("alt");
  if (parsed.shift) parts.push("shift");
  parts.push(parsed.key);
  return parts.join("+");
}

export function matchesShortcut(e: KeyboardEvent, raw: string): boolean {
  const parsed = parseShortcut(raw);
  if (!parsed) return false;

  if (parsed.mod) {
    if (!e.metaKey && !e.ctrlKey) return false;
    if (parsed.meta && !e.metaKey) return false;
    if (parsed.ctrl && !e.ctrlKey) return false;
  } else {
    if (e.metaKey !== parsed.meta || e.ctrlKey !== parsed.ctrl) return false;
  }

  if (e.shiftKey !== parsed.shift || e.altKey !== parsed.alt) return false;
  return e.key.toLowerCase() === parsed.key;
}

export function formatShortcutDisplay(raw: string): string {
  const parsed = parseShortcut(raw);
  if (!parsed) return "";
  let out = "";
  if (parsed.ctrl) out += "⌃";
  if (parsed.alt) out += "⌥";
  if (parsed.shift) out += "⇧";
  if (parsed.mod || parsed.meta) out += "⌘";
  const keyDisplay =
    parsed.key === " "
      ? "Space"
      : parsed.key.length === 1
        ? parsed.key.toUpperCase()
        : parsed.key.charAt(0).toUpperCase() + parsed.key.slice(1);
  return `${out}${keyDisplay}`;
}

export function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return true;
  return target.isContentEditable;
}
