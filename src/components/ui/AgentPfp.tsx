import { cn } from "@/lib/utils";

interface AgentPfpProps {
  agentKey: string;
  size?: "xs" | "sm" | "md" | "lg";
  working?: boolean;
  className?: string;
}

interface CharacterShape {
  top: string;
  bottom: string;
  path: string;
  eyeTilt: number;
  eyeOffsetX?: number;
  eyeOffsetY?: number;
}

const JUNO_CLOUD_PATH =
  "M27 9.5c5.8 0 10.5 3.4 11.9 8.1 4.6-1.4 9.7.5 12.2 4.7 2.2 3.6 1.9 8-.2 11.2 4.3 2.5 6.5 7.6 5 12.5-1.5 4.7-5.7 7.6-10.4 7.5-1.9 4.3-6.3 7.2-11.3 7.2-4.2 0-7.9-2-10.2-5.1-4.6 2.5-10.4 1.3-13.5-3.1-2.6-3.6-2.6-8.3-.4-11.8-4.4-2.3-6.7-7.4-5.2-12.3 1.3-4.4 5.2-7.2 9.5-7.5.8-6.4 6.4-11.4 13.6-11.4Z";

const CHARACTER_SHAPES: Record<string, CharacterShape> = {
  // Atlas — plump organic bean / pebble
  atlas: {
    top: "#2dd4bf",
    bottom: "#0f766e",
    path: "M33 8c13.5 0 23 9.2 23 22.8 0 14.2-9.8 25.2-24.2 25.2-13.2 0-23.8-8.8-23.8-21.5C8 19.8 18.8 8 33 8Z",
    eyeTilt: -14,
  },
  // Nova — soft plump 4-point starburst
  nova: {
    top: "#fb923c",
    bottom: "#c2410c",
    path: "M32 6c5.8 0 8.5 11.2 12.6 15.4C48.8 25.5 60 28.2 60 34s-11.2 8.5-15.4 12.6C40.5 50.8 37.8 58 32 58s-8.5-7.2-12.6-11.4C15.2 42.5 4 39.8 4 34s11.2-8.5 15.4-12.6C23.5 17.2 26.2 6 32 6Z",
    eyeTilt: -18,
    eyeOffsetY: 2,
  },
  // Pixel — cute rounded gumdrop triangle
  pixel: {
    top: "#f472b6",
    bottom: "#be185d",
    path: "M32 8c6.2 0 11.2 7.2 16.5 17.6C53.8 36 58 43.2 55 49.4 52 55.6 43.5 56 32 56s-20-.4-23-6.6c-3-6.2 1.2-13.4 6.5-23.8C20.8 15.2 25.8 8 32 8Z",
    eyeTilt: -8,
    eyeOffsetY: 5,
  },
  // Coder — chunky tilted squircle
  coder: {
    top: "#38bdf8",
    bottom: "#1d4ed8",
    path: "M19 10h26c8.5 0 11 2.5 11 11v22c0 8.5-2.5 11-11 11H19c-8.5 0-11-2.5-11-11V21c0-8.5 2.5-11 11-11Z",
    eyeTilt: -12,
  },
  // Sage — soft organic teardrop
  sage: {
    top: "#818cf8",
    bottom: "#3730a3",
    path: "M32 7c7 0 22 16.8 22 30.2C54 49.6 44.2 57 32 57S10 49.6 10 37.2C10 23.8 25 7 32 7Z",
    eyeTilt: -10,
    eyeOffsetY: 5,
  },
  // Sentinel — rounded plump shield / hex
  sentinel: {
    top: "#fb7185",
    bottom: "#be123c",
    path: "M32 7c8 0 19 3.6 21 9.5 2 5.8 1.5 17.8-2.2 25.8-3.6 8-12 14.7-18.8 14.7S16.8 50.3 13.2 42.3C9.5 34.3 9 22.3 11 16.5 13 10.6 24 7 32 7Z",
    eyeTilt: -20,
  },
  // Echo — playful tilted peanut / wave-pill
  echo: {
    top: "#a78bfa",
    bottom: "#6d28d9",
    path: "M24 10c8.5 0 13.5 5.2 18.8 10.5C48 25.8 56 30.8 56 39.5 56 49.4 48.2 56 39 56c-8.6 0-13.5-5.2-18.8-10.5C15 40.2 8 35.2 8 26.5 8 16.6 15.2 10 24 10Z",
    eyeTilt: -26,
  },
};

const SIZES = {
  xs: "h-5 w-5",
  sm: "h-7 w-7",
  md: "h-10 w-10",
  lg: "h-14 w-14",
};

/**
 * Distinct 3D organic character shapes for each agent (keeping Juno's cloud unique to Juno).
 */
export function AgentPfp({ agentKey, size = "sm", working = false, className }: AgentPfpProps) {
  const norm = agentKey.toLowerCase().trim();

  if (norm === "juno" || norm === "") {
    const gradId = `juno-3d-${size}`;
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
          className="h-full w-full drop-shadow-[0_4px_10px_rgba(0,0,0,0.22)]"
          aria-hidden="true"
        >
          <defs>
            <radialGradient id={gradId} cx="34%" cy="26%" r="74%">
              <stop offset="0%" stopColor="#323238" />
              <stop offset="55%" stopColor="#141417" />
              <stop offset="100%" stopColor="#070709" />
            </radialGradient>
          </defs>
          <path d={JUNO_CLOUD_PATH} fill={`url(#${gradId})`} className="dark:fill-[#f4f4f6]" />
          <g transform="rotate(-24 34 34)">
            <rect
              x="25.5"
              y="26.5"
              width="6.2"
              height="13.8"
              rx="3.1"
              className="fill-white dark:fill-[#111113]"
            />
            <rect
              x="36"
              y="26.5"
              width="6.2"
              height="13.8"
              rx="3.1"
              className="fill-white dark:fill-[#111113]"
            />
          </g>
        </svg>
      </span>
    );
  }

  const key = Object.keys(CHARACTER_SHAPES).find((k) => norm.includes(k)) ?? "atlas";
  const shape = CHARACTER_SHAPES[key]!;
  const gradId = `agent-shape-${key}-${size}`;
  const ox = shape.eyeOffsetX ?? 0;
  const oy = shape.eyeOffsetY ?? 0;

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
          <radialGradient id={gradId} cx="34%" cy="26%" r="74%">
            <stop offset="0%" stopColor={shape.top} />
            <stop offset="100%" stopColor={shape.bottom} />
          </radialGradient>
        </defs>
        <path d={shape.path} fill={`url(#${gradId})`} />
        <g transform={`translate(${ox} ${oy}) rotate(${shape.eyeTilt} 32 32)`}>
          <rect x="23.5" y="25.5" width="5.8" height="12.5" rx="2.9" fill="#ffffff" />
          <rect x="34.5" y="25.5" width="5.8" height="12.5" rx="2.9" fill="#ffffff" />
        </g>
      </svg>
    </span>
  );
}
