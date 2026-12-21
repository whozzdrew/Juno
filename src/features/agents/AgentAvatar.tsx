import {
  Compass,
  Feather,
  Orbit,
  Radio,
  Shield,
  Sparkles,
  Terminal,
  Triangle,
} from "lucide-react";
import type { AgentPresenceState, AvatarRecord } from "@/types/ipc";
import { PRESENCE_COLORS } from "@/features/agents/avatarConstants";

interface AgentAvatarProps {
  name: string;
  avatar: AvatarRecord | null;
  presence?: AgentPresenceState;
  size?: "sm" | "md" | "lg";
}

export function AgentAvatar({ name, avatar, presence, size = "md" }: AgentAvatarProps) {
  const dim = size === "sm" ? "h-8 w-8" : size === "lg" ? "h-14 w-14" : "h-10 w-10";
  const iconDim = size === "sm" ? "h-4 w-4" : size === "lg" ? "h-7 w-7" : "h-5 w-5";
  const bg = avatar?.primary_color || "#1f2937";
  const fg = avatar?.accent_color || "#ebe6dc";
  const key = avatar?.library_key || "orbit";

  const renderGlyph = () => {
    switch (key) {
      case "compass":
        return <Compass className={iconDim} style={{ color: fg }} />;
      case "spark":
        return <Sparkles className={iconDim} style={{ color: fg }} />;
      case "prism":
        return <Triangle className={iconDim} style={{ color: fg }} />;
      case "terminal":
        return <Terminal className={iconDim} style={{ color: fg }} />;
      case "quill":
        return <Feather className={iconDim} style={{ color: fg }} />;
      case "shield":
        return <Shield className={iconDim} style={{ color: fg }} />;
      case "wave":
        return <Radio className={iconDim} style={{ color: fg }} />;
      default:
        return <Orbit className={iconDim} style={{ color: fg }} />;
    }
  };

  return (
    <div className="relative inline-flex shrink-0">
      <div
        className={`${dim} flex items-center justify-center overflow-hidden rounded-xl border border-[var(--border-strong)]`}
        style={{ backgroundColor: bg }}
        aria-label={`${name} avatar`}
      >
        {avatar?.data_url ? (
          <img
            src={avatar.data_url}
            alt={`${name} avatar`}
            className="h-full w-full object-cover"
          />
        ) : (
          renderGlyph()
        )}
      </div>
      {presence && (
        <span
          title={`Presence: ${presence}`}
          aria-label={`Presence: ${presence}`}
          className="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full ring-2 ring-[var(--bg-surface)]"
          style={{ backgroundColor: PRESENCE_COLORS[presence] }}
        />
      )}
    </div>
  );
}
