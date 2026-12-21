import { useEffect, useState } from "react";
import { motion } from "framer-motion";
import { ipc } from "@/lib/ipc";
import type { VoiceLevelFrame } from "@/types/ipc";

const IDLE_FRAME: VoiceLevelFrame = {
  state: "idle",
  source: "none",
  rms: 0,
  peak: 0,
  bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  partial_transcript: null,
  error_message: null,
};

interface VoicePillProps {
  /** Optional controlled frame (used for previewing or unit tests). */
  frameOverride?: VoiceLevelFrame;
}

/**
 * WhisperFlow-inspired floating voice pill matching docs/assets/voice-pill-reference.png:
 * - #121212 stadium shape with crisp warm off-white outer border rim (~1.75px)
 * - 10 muted-gray circular dots when idle/completed
 * - Smoothly widens horizontally with spring physics and morphs the 10 dots into vertical
 *   wave bars driven strictly by real mic/TTS PCM frequency bands (zero random animation).
 */
export function VoicePillWindow({ frameOverride }: VoicePillProps) {
  const [liveFrame, setLiveFrame] = useState<VoiceLevelFrame>(IDLE_FRAME);
  const frame = frameOverride ?? liveFrame;

  useEffect(() => {
    if (frameOverride) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void ipc.subscribeVoiceLevels((next) => {
      if (!disposed) setLiveFrame(next);
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [frameOverride]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        void ipc.cancelVoiceSession().catch(() => undefined);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const isWaveActive =
    frame.state === "listening" || frame.state === "speaking" || frame.state === "responding";
  const isProcessing = frame.state === "processing";
  const isError = frame.state === "error";

  const pillWidth = isError ? 236 : isWaveActive ? 196 : isProcessing ? 156 : 132;
  const bands = Array.from({ length: 10 }, (_, idx) => {
    const raw = frame.bands[idx] ?? 0;
    return Number.isFinite(raw) ? Math.max(0, Math.min(1, raw)) : 0;
  });

  const toggleListeningFromClick = () => {
    if (isWaveActive || isProcessing) {
      void ipc.cancelVoiceSession().catch(() => undefined);
    } else {
      // Use "continuous" (VAD auto-stop after speech ends) so a single click lets you talk naturally.
      void ipc.captureAndTranscribeVoice("continuous", null, 30).catch(() => undefined);
    }
  };

  return (
    <div
      data-tauri-drag-region
      className="flex h-full w-full select-none items-center justify-center bg-transparent p-2"
    >
      <motion.div
        role="status"
        aria-live="polite"
        aria-label={`Voice pill: ${frame.state}`}
        data-voice-state={frame.state}
        data-tauri-drag-region
        onDoubleClick={toggleListeningFromClick}
        title="Hold Fn (or Option+Space) to talk · Click dots to talk"
        animate={{ width: pillWidth }}
        transition={{ type: "spring", stiffness: 360, damping: 30, mass: 0.7 }}
        className="flex h-[42px] cursor-pointer items-center justify-center overflow-hidden rounded-full border-[1.75px] border-[#ebe6dc] bg-[#121212] px-4 shadow-lg"
      >
        {isError ? (
          <span
            onClick={toggleListeningFromClick}
            className="truncate text-[11px] font-medium text-[#df6c65]"
          >
            {frame.error_message ?? "Voice error"}
          </span>
        ) : (
          <button
            type="button"
            onClick={toggleListeningFromClick}
            aria-label="Toggle voice listening"
            className="flex h-full items-center justify-center gap-[6px] bg-transparent px-1 focus:outline-none"
          >
            {bands.map((energy, idx) => {
              // Strictly driven by real PCM band energy when active; 4px circle when quiet/idle.
              const targetHeight = isWaveActive ? Math.round(4 + energy * 22) : 4;
              const barColor =
                frame.state === "responding"
                  ? "#eae5d9"
                  : frame.state === "speaking" && energy > 0.05
                    ? "#f2efe9"
                    : isProcessing
                      ? "#a4a19a"
                      : "#7a7a7a";

              return (
                <motion.span
                  key={idx}
                  data-testid={`voice-dot-${idx}`}
                  animate={{
                    height: targetHeight,
                    opacity: isProcessing ? [0.45, 0.95, 0.45] : 1,
                    backgroundColor: barColor,
                  }}
                  transition={
                    isProcessing
                      ? {
                          duration: 0.9,
                          repeat: Infinity,
                          delay: idx * 0.06,
                          ease: "easeInOut",
                        }
                      : { type: "spring", stiffness: 520, damping: 28, mass: 0.4 }
                  }
                  className="block w-[4px] rounded-full"
                  style={{ minHeight: 4 }}
                />
              );
            })}
          </button>
        )}
      </motion.div>
    </div>
  );
}
