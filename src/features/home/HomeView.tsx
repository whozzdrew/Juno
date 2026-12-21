import { useState } from "react";
import { ArrowUp, Paperclip } from "lucide-react";
import { JunoMark } from "@/components/ui/JunoMark";
import { useAppStore } from "@/stores/appStore";

export function HomeView() {
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  const [prompt, setPrompt] = useState("");

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    setActiveNav("chat");
  };

  return (
    <div className="flex h-full flex-col items-center justify-between px-6 pb-8 pt-6">
      {/* Top spacer */}
      <div className="flex-1" />

      {/* Centered Minimal Hero (exact match to mockup!) */}
      <div className="flex flex-col items-center text-center">
        <JunoMark size="lg" variant="ghost" className="h-24 w-24" />
        <h2 className="mt-4 text-3xl font-semibold tracking-tight text-[var(--text-primary)] sm:text-[34px]">
          Talk. Think. <span className="text-[var(--text-muted)]">Ship.</span>
        </h2>
        <p className="mt-2 text-[14px] text-[var(--text-secondary)]">
          Your local-first AI assistant, powered by Juno.
        </p>
      </div>

      {/* Bottom spacer */}
      <div className="flex-1" />

      {/* Centered Pill Composer (exact match to mockup!) */}
      <form
        onSubmit={handleSubmit}
        className="w-full max-w-2xl"
        aria-label="Ask Juno"
      >
        <div className="flex items-center gap-2 rounded-full border border-[var(--border-strong)] bg-[var(--bg-surface)] px-3.5 py-2 shadow-[0_4px_20px_rgba(0,0,0,0.04)] focus-within:border-[var(--ring)] transition-colors">
          <button
            type="button"
            onClick={() => setActiveNav("chat")}
            aria-label="Attach file"
            className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
          >
            <Paperclip className="h-4 w-4" />
          </button>

          <input
            type="text"
            value={prompt}
            onChange={(e) => setPrompt(e.target.value)}
            placeholder="Ask Juno anything..."
            aria-label="Ask Juno anything"
            className="flex-1 bg-transparent py-1 text-[14px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
          />

          <button
            type="submit"
            aria-label="Start chat"
            className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-[var(--text-muted)]/60 text-white hover:bg-[var(--accent)] hover:text-[var(--accent-ink)] transition-colors"
          >
            <ArrowUp className="h-4 w-4" />
          </button>
        </div>
      </form>
    </div>
  );
}
