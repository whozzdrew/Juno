import mascotBlack from "@/assets/juno-mascot.png";
import mascotLight from "@/assets/juno-mascot-light.png";
import { cn } from "@/lib/utils";

interface JunoMarkProps {
  size?: "xs" | "sm" | "md" | "lg";
  variant?: "badge" | "ghost";
  className?: string;
}

const SIZE_MAP = {
  xs: { box: "h-6 w-6 rounded-[7px]", img: "h-4 w-4" },
  sm: { box: "h-7 w-7 rounded-[8px]", img: "h-5 w-5" },
  md: { box: "h-10 w-10 rounded-[12px]", img: "h-7 w-7" },
  lg: { box: "h-16 w-16 rounded-[18px]", img: "h-12 w-12" },
};

/** Brand emblem displaying the exact Juno cloud mascot generated from docs/assets/juno-mascot.png. */
export function JunoMark({ size = "sm", variant = "badge", className }: JunoMarkProps) {
  const dims = SIZE_MAP[size];

  if (variant === "ghost") {
    return (
      <span className={cn("inline-flex items-center justify-center shrink-0", dims.box, className)}>
        <img
          src={mascotLight}
          alt="Juno"
          className={cn(dims.img, "object-contain hidden dark:block select-none")}
          draggable={false}
        />
        <img
          src={mascotBlack}
          alt="Juno"
          className={cn(dims.img, "object-contain block dark:hidden select-none")}
          draggable={false}
        />
      </span>
    );
  }

  return (
    <span
      className={cn(
        "inline-flex items-center justify-center shrink-0 border border-[#ded9cd] bg-[#f7f6f2] shadow-[0_1px_2px_rgba(0,0,0,0.18)]",
        dims.box,
        className,
      )}
    >
      <img
        src={mascotBlack}
        alt="Juno"
        className={cn(dims.img, "object-contain select-none")}
        draggable={false}
      />
    </span>
  );
}
