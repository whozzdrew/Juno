import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./index.css";
import App from "./App";
import { AiCursorWindow } from "@/features/computer/AiCursorWindow";
import { VoicePillWindow } from "@/features/voice/VoicePillWindow";

const rootEl = document.getElementById("root");
if (!rootEl) {
  throw new Error("Root element '#root' missing from index.html");
}

const windowKind = new URLSearchParams(window.location.search).get("window");
if (windowKind === "voice-pill" || windowKind === "ai-cursor") {
  document.documentElement.style.background = "transparent";
  document.body.style.background = "transparent";
  rootEl.style.background = "transparent";
}

createRoot(rootEl).render(
  <StrictMode>
    {windowKind === "voice-pill" ? (
      <VoicePillWindow />
    ) : windowKind === "ai-cursor" ? (
      <AiCursorWindow />
    ) : (
      <App />
    )}
  </StrictMode>,
);
