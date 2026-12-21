import type { AgentPresenceState } from "@/types/ipc";

export const AVATAR_LIBRARY_KEYS = [
  { key: "compass", label: "Compass" },
  { key: "spark", label: "Spark" },
  { key: "prism", label: "Prism" },
  { key: "terminal", label: "Terminal" },
  { key: "quill", label: "Quill" },
  { key: "shield", label: "Shield" },
  { key: "wave", label: "Wave" },
  { key: "orbit", label: "Orbit" },
] as const;

export const PRESENCE_COLORS: Record<AgentPresenceState, string> = {
  idle: "#7a7a7a",
  thinking: "#eab308",
  working: "#38bdf8",
  communicating: "#a78bfa",
  waiting: "#f97316",
  paused: "#94a3b8",
  completed: "#34d399",
  failed: "#f87171",
};
