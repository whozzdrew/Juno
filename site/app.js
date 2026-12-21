(() => {
  const SCENARIOS = {
    voice: {
      title: "WhisperFlow Voice Session",
      status: "Fn Push-to-Talk · Active",
      prompt: "“Summarize my open tasks for today and draft a status note.”",
      pillActive: true,
      steps: [
        ["10-band Goertzel DSP captures live mic spectrum", "CoreAudio"],
        ["Transcribes speech & queries local SQLite tasks", "Secretary"],
        ["Generates Daily Briefing & speaks response with barge-in", "TTS Ready"],
      ],
    },
    swarm: {
      title: "Multi-Agent DAG Swarm",
      status: "3 Agents · Parallel Wave",
      prompt: "“Research local-first SQLite benchmarks and build an Excel summary.”",
      pillActive: false,
      steps: [
        ["Nova fetches & SHA-256 hashes web sources (zero invented citations)", "Research"],
        ["Pixel builds verified .xlsx workbook via ExcelJS", "Creative Studio"],
        ["Sentinel verifies audit chain & untrusted content framing", "Audit OK"],
      ],
    },
    computer: {
      title: "macOS Computer Control",
      status: "AI Cursor · Esc to Takeover",
      prompt: "“Capture the active window and inspect the error dialog.”",
      pillActive: false,
      steps: [
        ["Verifies Screen Recording & Accessibility TCC grants", "macOS Native"],
        ["Displays click-through always-on-top AI cursor overlay", "Overlay"],
        ["Instant panic stop & user takeover wired via RunControlRegistry", "Safe"],
      ],
    },
    approval: {
      title: "ApprovalQueue Gate",
      status: "Waiting User Approval",
      prompt: "“Send the weekly update email to team@example.com.”",
      pillActive: false,
      steps: [
        ["Echo drafts outbound message using Keychain OAuth token", "Comms"],
        ["Paused by PermissionManager (ApprovalCategory::SendingMessages)", "Gated"],
        ["Recorded in SHA-256 hash-chained audit_logs upon decision", "Verified"],
      ],
    },
  };

  const STATES = {
    idle: {
      badge: "Idle",
      heading: "Ready in the menu bar",
      desc: "10 quiet gray dots inside the #121212 stadium pill. Zero microphone capture until you hold Fn or toggle voice mode.",
      activeWave: false,
      scale: 1,
    },
    listening: {
      badge: "Listening · Mic Active",
      heading: "Hearing your voice",
      desc: "The pill widens smoothly with spring physics and morphs into 10 live vertical wave bars driven by real CoreAudio amplitude.",
      activeWave: true,
      scale: 1.07,
    },
    thinking: {
      badge: "Thinking · ModelRouter",
      heading: "Selecting model & planning",
      desc: "ModelRouter chooses the optimal provider by capability, context window, and budget, with automatic fallback.",
      activeWave: false,
      scale: 1.03,
    },
    tool: {
      badge: "Tool Call · MCP / Browser",
      heading: "Running scoped tools",
      desc: "External web pages and MCP tool results are wrapped with random-nonce frame_untrusted tags before reaching the model.",
      activeWave: false,
      scale: 1.04,
    },
    approval: {
      badge: "Waiting Approval",
      heading: "Paused for your confirmation",
      desc: "Sensitive actions (sending messages, deletes, untrusted scripts, form submits) never execute without explicit approval.",
      activeWave: false,
      scale: 0.98,
    },
    speaking: {
      badge: "Speaking · Barge-in Ready",
      heading: "Responding naturally",
      desc: "Warm feminine default voice via macOS AVSpeechSynthesizer or cloud TTS. Speak anytime to interrupt immediately.",
      activeWave: true,
      scale: 1.06,
    },
    paused: {
      badge: "Paused · User Takeover",
      heading: "Control returned to you",
      desc: "Computer control and swarms pause cleanly on demand and resume only when you say so.",
      activeWave: false,
      scale: 0.96,
    },
    done: {
      badge: "Done · Audit Logged",
      heading: "Completed & verified",
      desc: "Output is persisted in local SQLite, token usage is tracked honestly, and the hash-chained audit log is updated.",
      activeWave: false,
      scale: 1.02,
    },
  };

  const stageCard = document.getElementById("stage-card");
  const heroPill = document.getElementById("hero-voice-pill");
  const statePill = document.getElementById("state-voice-pill");
  const stageTabs = document.querySelectorAll(".stage-tab");
  const stateChips = document.querySelectorAll(".state-chip");

  function renderScenario(key) {
    const s = SCENARIOS[key] || SCENARIOS.voice;
    if (!stageCard) return;
    stageCard.innerHTML = `
      <div class="stage-card-header">
        <span class="stage-card-title">${s.title}</span>
        <span class="stage-status-pill">${s.status}</span>
      </div>
      <p class="stage-prompt">${s.prompt}</p>
      <ul class="stage-steps">
        ${s.steps
          .map(
            ([text, badge]) => `
          <li>
            <span class="stage-step-left">
              <span class="dot-live" aria-hidden="true"></span>
              <span>${text}</span>
            </span>
            <span class="stage-step-badge">${badge}</span>
          </li>`,
          )
          .join("")}
      </ul>
    `;
    if (heroPill) {
      heroPill.classList.toggle("active", s.pillActive);
    }
  }

  stageTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      stageTabs.forEach((t) => {
        t.classList.remove("active");
        t.setAttribute("aria-selected", "false");
      });
      tab.classList.add("active");
      tab.setAttribute("aria-selected", "true");
      renderScenario(tab.dataset.scenario);
    });
  });

  if (heroPill) {
    heroPill.addEventListener("click", () => {
      heroPill.classList.toggle("active");
    });
  }

  // States showcase
  const stateBadge = document.getElementById("state-badge");
  const stateHeading = document.getElementById("state-heading");
  const stateDesc = document.getElementById("state-desc");
  const stateMascot = document.getElementById("state-mascot");

  function renderState(key) {
    const st = STATES[key] || STATES.idle;
    if (stateBadge) stateBadge.textContent = st.badge;
    if (stateHeading) stateHeading.textContent = st.heading;
    if (stateDesc) stateDesc.textContent = st.desc;
    if (stateMascot) stateMascot.style.transform = `scale(${st.scale})`;
    if (statePill) statePill.classList.toggle("active", st.activeWave);
  }

  stateChips.forEach((chip) => {
    chip.addEventListener("click", () => {
      stateChips.forEach((c) => c.classList.remove("active"));
      chip.classList.add("active");
      renderState(chip.dataset.state);
    });
  });

  // Smooth deterministic wave animation for active voice pill previews
  function animatePills(ts) {
    const t = ts * 0.0055;
    document.querySelectorAll(".voice-pill").forEach((pill) => {
      const bars = pill.querySelectorAll(".vp-bar");
      const active = pill.classList.contains("active");
      bars.forEach((bar, i) => {
        if (!active) {
          bar.style.height = "4.5px";
        } else {
          const centerWeight = 1 - Math.abs(i - 4.5) / 5.5;
          const wave =
            0.5 + 0.5 * Math.sin(t + i * 0.72) * Math.cos(t * 0.63 - i * 0.35);
          const px = Math.round(7 + wave * 18 * (0.45 + centerWeight * 0.75));
          bar.style.height = `${px}px`;
        }
      });
    });
    window.requestAnimationFrame(animatePills);
  }

  renderScenario("voice");
  renderState("idle");
  window.requestAnimationFrame(animatePills);
})();
