(() => {
  const SCENARIOS = {
    voice: {
      title: "Juno · Voice Session",
      badge: "Fn Push-to-Talk · Active",
      prompt: "“Summarize my open tasks for today and draft a status note.”",
      pillActive: true,
      showCursor: false,
      approval: false,
      steps: [
        ["10-band Goertzel DSP captures live mic spectrum", "CoreAudio"],
        ["Transcribes speech & queries local SQLite tasks", "Secretary"],
        ["Generates Daily Briefing & speaks response with barge-in", "TTS Ready"],
      ],
    },
    swarm: {
      title: "Juno · Multi-Agent DAG Swarm",
      badge: "3 Agents · Parallel Wave",
      prompt: "“Research local-first SQLite benchmarks and build an Excel summary.”",
      pillActive: false,
      showCursor: false,
      approval: false,
      steps: [
        ["Nova fetches & SHA-256 hashes web sources (zero invented citations)", "Research"],
        ["Pixel builds verified .xlsx workbook via ExcelJS", "Creative"],
        ["Sentinel verifies audit chain & untrusted content framing", "Audit OK"],
      ],
    },
    computer: {
      title: "Juno · macOS Computer Control",
      badge: "AI Cursor · Esc to Takeover",
      prompt: "“Capture the active window and inspect the error dialog.”",
      pillActive: false,
      showCursor: true,
      approval: false,
      steps: [
        ["Verifies Screen Recording & Accessibility TCC grants", "macOS Native"],
        ["Displays click-through always-on-top AI cursor overlay", "Overlay"],
        ["Instant panic stop & user takeover wired via RunControlRegistry", "Safe"],
      ],
    },
    approval: {
      title: "Juno · ApprovalQueue Gate",
      badge: "Waiting User Approval",
      prompt: "“Send the weekly update email to team@example.com.”",
      pillActive: false,
      showCursor: false,
      approval: true,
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
      orb: "rgba(113, 113, 122, 0.16)",
    },
    listening: {
      badge: "Listening · Mic Active",
      heading: "Hearing your voice",
      desc: "The pill widens smoothly with spring physics and morphs into 10 live vertical wave bars driven by real CoreAudio amplitude.",
      activeWave: true,
      scale: 1.07,
      orb: "rgba(34, 197, 94, 0.22)",
    },
    thinking: {
      badge: "Thinking · ModelRouter",
      heading: "Selecting model & planning",
      desc: "ModelRouter chooses the optimal provider by capability, context window, and budget, with automatic fallback.",
      activeWave: false,
      scale: 1.03,
      orb: "rgba(59, 130, 246, 0.24)",
    },
    tool: {
      badge: "Tool Call · MCP / Browser",
      heading: "Running scoped tools",
      desc: "External web pages and MCP tool results are wrapped with random-nonce frame_untrusted tags before reaching the model.",
      activeWave: false,
      scale: 1.04,
      orb: "rgba(139, 92, 246, 0.24)",
    },
    approval: {
      badge: "Waiting Approval",
      heading: "Paused for your confirmation",
      desc: "Sensitive actions (sending messages, deletes, untrusted scripts, form submits) never execute without explicit approval.",
      activeWave: false,
      scale: 0.98,
      orb: "rgba(245, 158, 11, 0.24)",
    },
    speaking: {
      badge: "Speaking · Barge-in Ready",
      heading: "Responding naturally",
      desc: "Warm feminine default voice via macOS AVSpeechSynthesizer or cloud TTS. Speak anytime to interrupt immediately.",
      activeWave: true,
      scale: 1.06,
      orb: "rgba(6, 182, 212, 0.24)",
    },
    paused: {
      badge: "Paused · User Takeover",
      heading: "Control returned to you",
      desc: "Computer control and swarms pause cleanly on demand and resume only when you say so.",
      activeWave: false,
      scale: 0.96,
      orb: "rgba(244, 63, 94, 0.2)",
    },
    done: {
      badge: "Done · Audit Logged",
      heading: "Completed & verified",
      desc: "Output is persisted in local SQLite, token usage is tracked honestly, and the hash-chained audit log is updated.",
      activeWave: false,
      scale: 1.02,
      orb: "rgba(16, 185, 129, 0.24)",
    },
  };

  // Theme toggle
  const html = document.documentElement;
  const themeBtn = document.getElementById("theme-toggle");
  const savedTheme = window.localStorage.getItem("juno-site-theme");
  if (savedTheme === "dark" || savedTheme === "light") {
    html.setAttribute("data-theme", savedTheme);
  }
  if (themeBtn) {
    themeBtn.addEventListener("click", () => {
      const next = html.getAttribute("data-theme") === "dark" ? "light" : "dark";
      html.setAttribute("data-theme", next);
      window.localStorage.setItem("juno-site-theme", next);
    });
  }

  // Live macOS clock in menubar
  const clockEl = document.getElementById("mac-clock");
  function updateClock() {
    if (!clockEl) return;
    const now = new Date();
    clockEl.textContent = now.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  }
  updateClock();
  window.setInterval(updateClock, 30000);

  // Interactive macOS Desktop Stage
  const jwMain = document.getElementById("jw-main");
  const jwTitlePill = document.getElementById("jw-title-pill");
  const jwStatusBadge = document.getElementById("jw-status-badge");
  const heroPill = document.getElementById("hero-voice-pill");
  const aiCursor = document.getElementById("ai-cursor-overlay");
  const switcherBtns = document.querySelectorAll(".switcher-btn");
  const sidebarItems = document.querySelectorAll(".jw-nav-item");

  function renderScenario(key) {
    const s = SCENARIOS[key] || SCENARIOS.voice;
    if (jwTitlePill) jwTitlePill.textContent = s.title;
    if (jwStatusBadge) jwStatusBadge.textContent = s.badge;
    if (heroPill) heroPill.classList.toggle("active", s.pillActive);
    if (aiCursor) aiCursor.classList.toggle("visible", s.showCursor);

    sidebarItems.forEach((item) => {
      item.classList.toggle("active", item.dataset.nav === key);
    });

    if (!jwMain) return;
    const approvalHtml = s.approval
      ? `
        <div class="jw-approval-bar" id="jw-approval-bar">
          <span><strong>Approval required:</strong> Send email to <code>team@example.com</code></span>
          <div class="jw-approval-actions">
            <button type="button" class="jw-btn jw-btn-deny" data-decision="denied">Deny</button>
            <button type="button" class="jw-btn jw-btn-approve" data-decision="approved">Approve once</button>
          </div>
        </div>`
      : "";

    jwMain.innerHTML = `
      <div class="jw-prompt-box">${s.prompt}</div>
      <ul class="jw-step-list">
        ${s.steps
          .map(
            ([text, tag]) => `
          <li>
            <span class="jw-step-left">
              <span class="dot-live" aria-hidden="true"></span>
              <span>${text}</span>
            </span>
            <span class="jw-step-tag">${tag}</span>
          </li>`,
          )
          .join("")}
      </ul>
      ${approvalHtml}
    `;

    if (s.approval) {
      jwMain.querySelectorAll("[data-decision]").forEach((btn) => {
        btn.addEventListener("click", () => {
          const decision = btn.dataset.decision;
          const bar = document.getElementById("jw-approval-bar");
          if (bar) {
            bar.innerHTML =
              decision === "approved"
                ? `<span><strong>Approved ✓</strong> Recorded in SHA-256 audit chain (<code>seq #42</code>).</span>`
                : `<span><strong>Denied ✕</strong> Action blocked and logged to <code>audit_logs</code>.</span>`;
          }
        });
      });
    }
  }

  switcherBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      switcherBtns.forEach((b) => {
        b.classList.remove("active");
        b.setAttribute("aria-selected", "false");
      });
      btn.classList.add("active");
      btn.setAttribute("aria-selected", "true");
      renderScenario(btn.dataset.scenario);
    });
  });

  if (heroPill) {
    heroPill.addEventListener("click", () => {
      heroPill.classList.toggle("active");
    });
  }

  // States showcase
  const stateChips = document.querySelectorAll(".state-chip");
  const stateBadge = document.getElementById("state-badge");
  const stateHeading = document.getElementById("state-heading");
  const stateDesc = document.getElementById("state-desc");
  const statePill = document.getElementById("state-voice-pill");
  const stateOrb = document.getElementById("state-orb");
  const stateMascotLight = document.getElementById("state-mascot-light");
  const stateMascotDark = document.getElementById("state-mascot-dark");

  function renderState(key) {
    const st = STATES[key] || STATES.idle;
    if (stateBadge) stateBadge.textContent = st.badge;
    if (stateHeading) stateHeading.textContent = st.heading;
    if (stateDesc) stateDesc.textContent = st.desc;
    if (statePill) statePill.classList.toggle("active", st.activeWave);
    if (stateOrb) {
      stateOrb.style.background = `radial-gradient(circle, ${st.orb}, transparent 70%)`;
    }
    if (stateMascotLight) stateMascotLight.style.transform = `scale(${st.scale})`;
    if (stateMascotDark) stateMascotDark.style.transform = `scale(${st.scale})`;
  }

  stateChips.forEach((chip) => {
    chip.addEventListener("click", () => {
      stateChips.forEach((c) => c.classList.remove("active"));
      chip.classList.add("active");
      renderState(chip.dataset.state);
    });
  });

  // Copy buttons
  document.querySelectorAll(".copy-btn").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const text = btn.dataset.copy || "";
      try {
        await navigator.clipboard.writeText(text);
        const orig = btn.textContent;
        btn.textContent = "Copied ✓";
        window.setTimeout(() => {
          btn.textContent = orig;
        }, 1600);
      } catch {
        btn.textContent = "Copy failed";
      }
    });
  });

  // Scroll-reveal observer
  const reveals = document.querySelectorAll(".reveal");
  if ("IntersectionObserver" in window) {
    const observer = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) {
            entry.target.classList.add("in-view");
            observer.unobserve(entry.target);
          }
        });
      },
      { threshold: 0.12 },
    );
    reveals.forEach((el) => observer.observe(el));
  } else {
    reveals.forEach((el) => el.classList.add("in-view"));
  }

  // Smooth voice pill wave animation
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
          const wave = 0.5 + 0.5 * Math.sin(t + i * 0.72) * Math.cos(t * 0.63 - i * 0.35);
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
