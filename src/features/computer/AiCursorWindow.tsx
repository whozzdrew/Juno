import { useEffect, useState } from "react";
import { motion } from "framer-motion";
import { ipc } from "@/lib/ipc";
import type { AiCursorEvent } from "@/types/ipc";

const HIDDEN_CURSOR: AiCursorEvent = {
  visible: false,
  x: 0,
  y: 0,
  action: "idle",
  label: "",
  clicking: false,
};

/**
 * Click-through always-on-top AI Cursor overlay window (`?window=ai-cursor`).
 * Driven strictly by real `juno://ai-cursor` backend events and hidden immediately
 * on pause, stop, or user takeover.
 */
export function AiCursorWindow({ eventOverride }: { eventOverride?: AiCursorEvent }) {
  const [live, setLive] = useState<AiCursorEvent>(HIDDEN_CURSOR);
  const ev = eventOverride ?? live;

  useEffect(() => {
    if (eventOverride) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void ipc
      .subscribeAiCursor((next) => {
        if (!disposed) setLive(next);
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [eventOverride]);

  if (!ev.visible) {
    return <div className="h-full w-full bg-transparent" aria-hidden="true" />;
  }

  return (
    <div className="pointer-events-none flex h-full w-full items-center gap-2 bg-transparent p-2">
      <motion.div
        animate={{ scale: ev.clicking ? [1, 1.35, 1] : 1 }}
        transition={{ duration: 0.25 }}
        className="flex h-6 w-6 items-center justify-center rounded-full border-2 border-[#ebe6dc] bg-[#121212] shadow-md"
      >
        <span className="h-2 w-2 rounded-full bg-[#38bdf8]" />
      </motion.div>
      {ev.label && (
        <span className="rounded-full border border-[#ebe6dc]/40 bg-[#121212]/90 px-2.5 py-0.5 text-[11px] font-medium text-[#f4f1ea] shadow">
          Juno · {ev.label}
        </span>
      )}
    </div>
  );
}
