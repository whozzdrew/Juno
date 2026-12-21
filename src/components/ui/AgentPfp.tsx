import { JunoMark } from "@/components/ui/JunoMark";
import { cn } from "@/lib/utils";

interface AgentPfpProps {
  agentKey: string;
  size?: "xs" | "sm" | "md";
  working?: boolean;
  className?: string;
}

interface PersonalityTheme {
  bg: string;
  eyes: "happy" | "focused" | "spark" | "calm" | "visor" | "wave" | "orbit";
}

const PERSONALITIES: Record<string, PersonalityTheme> = {
  atlas: {
    bg: "linear-gradient(135deg, #34d399 0%, #059669 100%)",
    eyes: "happy",
  },
  nova: {
    bg: "linear-gradient(135deg, #fbbf24 0%, #ea580c 100%)",
    eyes: "spark",
  },
  pixel: {
    bg: "linear-gradient(135deg, #f472b6 0%, #db2777 100%)",
    eyes: "orbit",
  },
  coder: {
    bg: "linear-gradient(135deg, #38bdf8 0%, #2563eb 100%)",
    eyes: "visor",
  },
  sage: {
    bg: "linear-gradient(135deg, #818cf8 0%, #4f46e5 100%)",
    eyes: "calm",
  },
  sentinel: {
    bg: "linear-gradient(135deg, #fb7185 0%, #e11d48 100%)",
    eyes: "focused",
  },
  echo: {
    bg: "linear-gradient(135deg, #a78bfa 0%, #7c3aed 100%)",
    eyes: "wave",
  },
};

const SIZES = {
  xs: "h-5 w-5",
  sm: "h-7 w-7",
  md: "h-9 w-9",
};

/** Expressive personality PFP for Juno and every built-in agent. */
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
        <JunoMark size={size === "xs" ? "xs" : "sm"} variant="ghost" className="h-full w-full" />
      </span>
    );
  }

  const theme =
    PERSONALITIES[norm] ??
    PERSONALITIES[
      Object.keys(PERSONALITIES).find((k) => norm.includes(k)) ?? "atlas"
    ]!;

  return (
    <span
      style={{ background: theme.bg }}
      className={cn(
        "relative inline-flex shrink-0 items-center justify-center rounded-full shadow-[inset_0_1px_1px_rgba(255,255,255,0.45),0_2px_6px_rgba(0,0,0,0.12)]",
        SIZES[size],
        working && "ring-2 ring-[var(--success)] ring-offset-1 ring-offset-[var(--bg-app)]",
        className,
      )}
    >
      <svg viewBox="0 0 24 24" className="h-[68%] w-[68%]" fill="none" aria-hidden="true">
        {theme.eyes === "happy" && (
          <>
            <rect x="6.5" y="8" width="3.2" height="6.2" rx="1.6" fill="#fff" />
            <rect x="14.3" y="8" width="3.2" height="6.2" rx="1.6" fill="#fff" />
          </>
        )}
        {theme.eyes === "spark" && (
          <>
            <circle cx="8.5" cy="11.5" r="2.2" fill="#fff" />
            <circle cx="15.5" cy="11.5" r="2.2" fill="#fff" />
            <path d="M12 4.5v2.2" stroke="#fff" strokeWidth="1.8" strokeLinecap="round" />
          </>
        )}
        {theme.eyes === "visor" && (
          <rect x="4.5" y="9" width="15" height="5.5" rx="2.75" fill="#fff" fillOpacity="0.92" />
        )}
        {theme.eyes === "calm" && (
          <>
            <path d="M6.5 11.5c1-1.3 2.5-1.3 3.5 0" stroke="#fff" strokeWidth="2.1" strokeLinecap="round" />
            <path d="M14 11.5c1-1.3 2.5-1.3 3.5 0" stroke="#fff" strokeWidth="2.1" strokeLinecap="round" />
          </>
        )}
        {theme.eyes === "focused" && (
          <>
            <path d="M6.5 9.5l3.8 1.5" stroke="#fff" strokeWidth="2" strokeLinecap="round" />
            <path d="M17.5 9.5l-3.8 1.5" stroke="#fff" strokeWidth="2" strokeLinecap="round" />
            <circle cx="8.5" cy="13" r="1.5" fill="#fff" />
            <circle cx="15.5" cy="13" r="1.5" fill="#fff" />
          </>
        )}
        {theme.eyes === "wave" && (
          <>
            <rect x="5.5" y="10" width="2.2" height="4" rx="1.1" fill="#fff" />
            <rect x="9.2" y="7.5" width="2.2" height="9" rx="1.1" fill="#fff" />
            <rect x="12.8" y="8.8" width="2.2" height="6.4" rx="1.1" fill="#fff" />
            <rect x="16.5" y="10" width="2.2" height="4" rx="1.1" fill="#fff" />
          </>
        )}
        {theme.eyes === "orbit" && (
          <>
            <circle cx="8.2" cy="11" r="2.1" fill="#fff" />
            <circle cx="15.8" cy="11" r="2.1" fill="#fff" />
            <path d="M9.5 15.5c1.5 1.2 3.5 1.2 5 0" stroke="#fff" strokeWidth="1.8" strokeLinecap="round" />
          </>
        )}
      </svg>
    </span>
  );
}
