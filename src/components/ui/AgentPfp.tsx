import { JunoMark } from "@/components/ui/JunoMark";
import { cn } from "@/lib/utils";

interface AgentPfpProps {
  agentKey: string;
  size?: "xs" | "sm" | "md" | "lg";
  working?: boolean;
  className?: string;
}

interface CloudTheme {
  top: string;
  bottom: string;
  eyeTilt: number;
}

const CLOUD_THEMES: Record<string, CloudTheme> = {
  atlas: { top: "#14b8a6", bottom: "#0f766e", eyeTilt: -24 },
  nova: { top: "#fb923c", bottom: "#c2410c", eyeTilt: -20 },
  pixel: { top: "#f472b6", bottom: "#be185d", eyeTilt: -26 },
  coder: { top: "#38bdf8", bottom: "#1d4ed8", eyeTilt: -22 },
  sage: { top: "#818cf8", bottom: "#3730a3", eyeTilt: -18 },
  sentinel: { top: "#fb7185", bottom: "#be123c", eyeTilt: -28 },
  echo: { top: "#a78bfa", bottom: "#6d28d9", eyeTilt: -22 },
};

const SIZES = {
  xs: "h-5 w-5",
  sm: "h-7 w-7",
  md: "h-10 w-10",
  lg: "h-14 w-14",
};

/**
 * Cohesive Juno-family 3D scalloped cloud-creature PFPs for Juno and all 7 built-in agents.
 */
export function AgentPfp({ agentKey, size = "sm", working = false, className }: AgentPfpProps) {
  const norm = agentKey.toLowerCase().trim();

  if (norm === "juno" || norm === "") {
    return (
      <span
        className={cn(
          "relative inline-flex shrink-0 items-center justify-center rounded-full",
          SIZES[size],
          working && "ring-2 ring-[var(--success)]/70 ring-offset-1 ring-offset-[var(--bg-app)]",
          className,
        )}
      >
        <JunoMark
          size={size === "xs" ? "xs" : size === "lg" ? "lg" : "sm"}
          variant="ghost"
          className="h-full w-full"
        />
      </span>
    );
  }

  const key = Object.keys(CLOUD_THEMES).find((k) => norm.includes(k)) ?? "atlas";
  const theme = CLOUD_THEMES[key]!;
  const gradId = `cloud-grad-${key}-${size}`;

  return (
    <span
      className={cn(
        "relative inline-flex shrink-0 items-center justify-center",
        SIZES[size],
        working && "rounded-full ring-2 ring-[var(--success)] ring-offset-2 ring-offset-[var(--bg-app)]",
        className,
      )}
    >
      <svg
        viewBox="0 0 64 64"
        className="h-full w-full drop-shadow-[0_2px_4px_rgba(0,0,0,0.16)]"
        aria-hidden="true"
      >
        <defs>
          <radialGradient id={gradId} cx="35%" cy="28%" r="72%">
            <stop offset="0%" stopColor={theme.top} />
            <stop offset="100%" stopColor={theme.bottom} />
          </radialGradient>
        </defs>
        {/* Signature scalloped Juno cloud-creature silhouette */}
        <path
          d="M27 10c5.5 0 10 3.2 11.4 7.8 4.4-1.3 9.4.5 11.9 4.5 2.2 3.5 1.9 7.8-.2 10.9 4.2 2.4 6.4 7.4 4.9 12.2-1.4 4.5-5.5 7.4-10.1 7.3-1.8 4.2-6.1 7.1-11 7.1-4.1 0-7.7-2-9.9-5-4.5 2.4-10.2 1.2-13.2-3-2.5-3.5-2.5-8.1-.4-11.5-4.3-2.2-6.6-7.2-5.1-12 1.3-4.2 5-7 9.2-7.3.7-6.2 6.2-11 13.5-11Z"
          fill={`url(#${gradId})`}
        />
        {/* Tilted Juno pill eyes */}
        <g transform={`rotate(${theme.eyeTilt} 34 34)`}>
          <rect x="26" y="27" width="6.2" height="13.5" rx="3.1" fill="#ffffff" />
          <rect x="36.5" y="27" width="6.2" height="13.5" rx="3.1" fill="#ffffff" />
        </g>
      </svg>
    </span>
  );
}
