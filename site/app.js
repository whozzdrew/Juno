window.addEventListener("DOMContentLoaded", () => {
  if (window.lucide && typeof window.lucide.createIcons === "function") {
    window.lucide.createIcons();
  }

  // 1. Interactive Juno App Demo inside Hero (all 8 unique 3D shapes + live group-chat + views)
  const DEMO_AGENTS = [
    {
      id: "juno",
      name: "Juno",
      role: "Orchestrator",
      top: "#323238",
      bottom: "#070709",
      path: "M27 9.5c5.8 0 10.5 3.4 11.9 8.1 4.6-1.4 9.7.5 12.2 4.7 2.2 3.6 1.9 8-.2 11.2 4.3 2.5 6.5 7.6 5 12.5-1.5 4.7-5.7 7.6-10.4 7.5-1.9 4.3-6.3 7.2-11.3 7.2-4.2 0-7.9-2-10.2-5.1-4.6 2.5-10.4 1.3-13.5-3.1-2.6-3.6-2.6-8.3-.4-11.8-4.4-2.3-6.7-7.4-5.2-12.3 1.3-4.4 5.2-7.2 9.5-7.5.8-6.4 6.4-11.4 13.6-11.4Z",
      tilt: -24,
      desc: "Coordinates the team, delegates subtasks, and surfaces approvals inline.",
    },
    {
      id: "atlas",
      name: "Atlas",
      role: "Planner",
      top: "#2dd4bf",
      bottom: "#0f766e",
      path: "M33 8c13.5 0 23 9.2 23 22.8 0 14.2-9.8 25.2-24.2 25.2-13.2 0-23.8-8.8-23.8-21.5C8 19.8 18.8 8 33 8Z",
      tilt: -14,
      desc: "Plans milestones, dependencies, and swarms—never jumps straight to messy code.",
    },
    {
      id: "nova",
      name: "Nova",
      role: "Researcher",
      top: "#fb923c",
      bottom: "#c2410c",
      path: "M32 6c5.8 0 8.5 11.2 12.6 15.4C48.8 25.5 60 28.2 60 34s-11.2 8.5-15.4 12.6C40.5 50.8 37.8 58 32 58s-8.5-7.2-12.6-11.4C15.2 42.5 4 39.8 4 34s11.2-8.5 15.4-12.6C23.5 17.2 26.2 6 32 6Z",
      tilt: -18,
      desc: "Fetches real sources, hashes snapshots, and writes DB-cited research.",
    },
    {
      id: "pixel",
      name: "Pixel",
      role: "Designer",
      top: "#f472b6",
      bottom: "#be185d",
      path: "M32 8c6.2 0 11.2 7.2 16.5 17.6C53.8 36 58 43.2 55 49.4 52 55.6 43.5 56 32 56s-20-.4-23-6.6c-3-6.2 1.2-13.4 6.5-23.8C20.8 15.2 25.8 8 32 8Z",
      tilt: -8,
      desc: "Thinks through UX flows, visual hierarchy, and Creative Studio artifacts.",
    },
    {
      id: "coder",
      name: "Coder",
      role: "Builder",
      top: "#38bdf8",
      bottom: "#1d4ed8",
      path: "M19 10h26c8.5 0 11 2.5 11 11v22c0 8.5-2.5 11-11 11H19c-8.5 0-11-2.5-11-11V21c0-8.5 2.5-11 11-11Z",
      tilt: -12,
      desc: "Makes plans real with clean Rust/TypeScript, MCP tools, and tests.",
    },
    {
      id: "sage",
      name: "Sage",
      role: "Memory",
      top: "#818cf8",
      bottom: "#3730a3",
      path: "M32 7c7 0 22 16.8 22 30.2C54 49.6 44.2 57 32 57S10 49.6 10 37.2C10 23.8 25 7 32 7Z",
      tilt: -10,
      desc: "Curates persistent FTS5 memories, decisions, and project notes.",
    },
    {
      id: "sentinel",
      name: "Sentinel",
      role: "Security",
      top: "#fb7185",
      bottom: "#be123c",
      path: "M32 7c8 0 19 3.6 21 9.5 2 5.8 1.5 17.8-2.2 25.8-3.6 8-12 14.7-18.8 14.7S16.8 50.3 13.2 42.3C9.5 34.3 9 22.3 11 16.5 13 10.6 24 7 32 7Z",
      tilt: -20,
      desc: "Hunts vulnerabilities, reviews SKILL.md bundles, and audits permissions.",
    },
    {
      id: "echo",
      name: "Echo",
      role: "Voice & Comms",
      top: "#a78bfa",
      bottom: "#6d28d9",
      path: "M24 10c8.5 0 13.5 5.2 18.8 10.5C48 25.8 56 30.8 56 39.5 56 49.4 48.2 56 39 56c-8.6 0-13.5-5.2-18.8-10.5C15 40.2 8 35.2 8 26.5 8 16.6 15.2 10 24 10Z",
      tilt: -26,
      desc: "Concise spoken answers and approval-gated email/message drafts.",
    },
  ];

  function pfpSvg(agentId, px) {
    const a = DEMO_AGENTS.find((x) => x.id === agentId) || DEMO_AGENTS[0];
    const gid = `dpfp-${a.id}-${px}-${Math.floor(Math.random() * 9999)}`;
    return `<svg viewBox="0 0 64 64" width="${px}" height="${px}" style="flex-shrink:0;filter:drop-shadow(0 2px 4px rgba(0,0,0,0.16))" aria-hidden="true">
      <defs><radialGradient id="${gid}" cx="34%" cy="26%" r="74%"><stop offset="0%" stop-color="${a.top}"/><stop offset="100%" stop-color="${a.bottom}"/></radialGradient></defs>
      <path d="${a.path}" fill="url(#${gid})"/>
      <g transform="rotate(${a.tilt} 32 32)"><rect x="23.5" y="25.5" width="5.8" height="12.5" rx="2.9" fill="#fff"/><rect x="34.5" y="25.5" width="5.8" height="12.5" rx="2.9" fill="#fff"/></g>
    </svg>`;
  }

  document.querySelectorAll(".demo-pfp-slot").forEach((el) => {
    el.innerHTML = pfpSvg(el.dataset.pfp || "juno", Number(el.dataset.size || 28));
  });

  let demoNav = "chat";
  let demoAgentId = "juno";
  let demoWorkingId = null;
  let demoMessages = [];

  const demoCanvas = document.getElementById("demo-canvas");
  const demoPill = document.getElementById("demo-agent-pill");
  const demoPillPfp = document.getElementById("demo-pill-pfp");
  const demoPillName = document.getElementById("demo-pill-name");
  const demoPillStatus = document.getElementById("demo-pill-status");
  const demoDropdown = document.getElementById("demo-dropdown");
  const heroPill = document.getElementById("hero-voice-pill");

  function syncTopPill() {
    const shown = DEMO_AGENTS.find((a) => a.id === (demoWorkingId || demoAgentId)) || DEMO_AGENTS[0];
    if (demoPillPfp) demoPillPfp.innerHTML = pfpSvg(shown.id, 22);
    if (demoPillName) demoPillName.textContent = shown.name;
    if (demoPillStatus) demoPillStatus.hidden = !demoWorkingId;

    if (demoDropdown) {
      demoDropdown.innerHTML = DEMO_AGENTS.map((a) => {
        const isWorking = demoWorkingId === a.id;
        const isSel = demoAgentId === a.id;
        return `<button type="button" class="demo-dd-item ${isSel ? "selected" : ""}" data-pick-agent="${a.id}">
          <span class="demo-dd-left">${pfpSvg(a.id, 26)}<span><strong>${a.name}</strong><span>${a.role}</span></span></span>
          <span class="demo-dd-status ${isWorking ? "working" : ""}">${isWorking ? "Working" : "Idle"}</span>
        </button>`;
      }).join("");
      demoDropdown.querySelectorAll("[data-pick-agent]").forEach((btn) => {
        btn.addEventListener("click", () => {
          demoAgentId = btn.dataset.pickAgent;
          demoDropdown.hidden = true;
          demoPill?.setAttribute("aria-expanded", "false");
          syncTopPill();
          if (demoNav === "chat") renderDemoView();
        });
      });
    }
  }

  function triggerDemoPrompt(text) {
    const trimmed = text.trim();
    if (!trimmed) return;
    demoMessages.push({ role: "user", text: trimmed });
    const lower = trimmed.toLowerCase();
    const isApproval = lower.includes("email") || lower.includes("send") || lower.includes("update");
    const delegate = lower.includes("research") || lower.includes("sqlite")
      ? "nova"
      : lower.includes("code") || lower.includes("build")
        ? "coder"
        : isApproval
          ? "echo"
          : demoAgentId === "juno"
            ? "atlas"
            : demoAgentId;

    demoWorkingId = delegate;
    syncTopPill();
    renderDemoView();

    window.setTimeout(() => {
      demoWorkingId = null;
      if (isApproval) {
        demoMessages.push({
          role: "agent",
          agentId: "echo",
          text: "I drafted the weekly update to <strong>team@example.com</strong>. Waiting for your approval before sending.",
          approval: true,
        });
      } else if (delegate === "nova") {
        demoMessages.push({
          role: "agent",
          agentId: "nova",
          text: "Fetched 6 sources, hashed every snapshot (SHA-256), and linked 14 verified claims in SQLite.",
        });
      } else if (delegate === "coder") {
        demoMessages.push({
          role: "agent",
          agentId: "coder",
          text: "Implemented the change and ran <code>cargo test --workspace</code> — 55/55 tests green.",
        });
      } else {
        demoMessages.push({
          role: "agent",
          agentId: delegate,
          text: `Planned 3 steps for “${trimmed}” and created a ready-to-run swarm in SQLite. Open Swarms to run it.`,
        });
      }
      syncTopPill();
      renderDemoView();
    }, 650);
  }

  function renderDemoView() {
    if (!demoCanvas) return;
    document.querySelectorAll(".demo-nav-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.demoNav === demoNav);
    });

    if (demoNav === "chat") {
      const centerOrStream =
        demoMessages.length === 0
          ? `<div class="demo-chat-center">
              ${pfpSvg(demoAgentId, 76)}
              <h3>Talk. Think. <span>Ship.</span></h3>
              <p>Your local-first AI assistant, powered by Juno.</p>
              <div class="demo-prompt-chips">
                <button type="button" class="demo-chip" data-quick="Plan a product launch swarm">Plan a launch swarm</button>
                <button type="button" class="demo-chip" data-quick="Research SQLite WAL benchmarks">Research SQLite WAL</button>
                <button type="button" class="demo-chip" data-quick="Send weekly team email update">Send team update</button>
              </div>
            </div>`
          : `<div class="demo-stream" id="demo-stream">
              ${demoMessages
                .map((m, idx) => {
                  if (m.role === "user") {
                    return `<div class="b-user">${m.text}</div>`;
                  }
                  const ag = DEMO_AGENTS.find((x) => x.id === m.agentId) || DEMO_AGENTS[0];
                  const approvalHtml = m.approval
                    ? `<div class="b-approve" style="margin-top:8px;" id="demo-app-${idx}">
                        <span><strong>Permission needed</strong> · Send email</span>
                        <span class="b-approve-btns">
                          <button type="button" class="b-btn" data-demo-dec="deny" data-idx="${idx}">Deny</button>
                          <button type="button" class="b-btn ok" data-demo-dec="ok" data-idx="${idx}">Approve once</button>
                        </span>
                      </div>`
                    : "";
                  return `<div class="demo-msg-row">
                    ${pfpSvg(ag.id, 30)}
                    <div class="demo-msg-bubble">
                      <div class="demo-msg-who">${ag.name} · ${ag.role}</div>
                      <div>${m.text}</div>
                      ${approvalHtml}
                    </div>
                  </div>`;
                })
                .join("")}
              ${
                demoWorkingId
                  ? `<div class="demo-msg-row">
                      ${pfpSvg(demoWorkingId, 30)}
                      <div class="demo-msg-bubble">
                        <div class="demo-msg-who" style="color:var(--landed)">● ${DEMO_AGENTS.find((x) => x.id === demoWorkingId)?.name} is working…</div>
                        <div style="color:var(--muted)">Running scoped tools &amp; checking permissions…</div>
                      </div>
                    </div>`
                  : ""
              }
            </div>`;

      demoCanvas.innerHTML = `
        ${centerOrStream}
        <form class="demo-composer" id="demo-form">
          <input type="text" id="demo-input" placeholder="Ask ${DEMO_AGENTS.find((x) => x.id === demoAgentId)?.name || "Juno"} anything…" autocomplete="off" />
          <button type="submit" class="demo-send-btn" aria-label="Send demo message">↑</button>
        </form>
      `;

      demoCanvas.querySelectorAll("[data-quick]").forEach((btn) => {
        btn.addEventListener("click", () => triggerDemoPrompt(btn.dataset.quick || ""));
      });
      demoCanvas.querySelectorAll("[data-demo-dec]").forEach((btn) => {
        btn.addEventListener("click", () => {
          const box = document.getElementById(`demo-app-${btn.dataset.idx}`);
          if (box) {
            box.innerHTML =
              btn.dataset.demoDec === "ok"
                ? `<span><strong>Approved ✓</strong> Sent &amp; recorded in SHA-256 audit log.</span>`
                : `<span><strong>Denied ✕</strong> Blocked and logged to audit trail.</span>`;
          }
        });
      });
      const form = document.getElementById("demo-form");
      form?.addEventListener("submit", (e) => {
        e.preventDefault();
        const inp = document.getElementById("demo-input");
        if (inp && inp.value.trim()) {
          triggerDemoPrompt(inp.value);
        }
      });
    } else if (demoNav === "agents") {
      demoCanvas.innerHTML = `
        <div class="demo-cards-grid">
          ${DEMO_AGENTS.slice(1)
            .map(
              (a) => `<div class="demo-mini-card">
                ${pfpSvg(a.id, 34)}
                <div><strong>${a.name} · ${a.role}</strong><p>${a.desc}</p></div>
              </div>`,
            )
            .join("")}
        </div>
      `;
    } else if (demoNav === "swarms") {
      demoCanvas.innerHTML = `
        <div class="demo-cards-grid">
          <div class="demo-mini-card">${pfpSvg("atlas", 32)}<div><strong>Wave 1 · Plan</strong><p>Atlas breaks goal into parallel tasks</p></div></div>
          <div class="demo-mini-card">${pfpSvg("nova", 32)}<div><strong>Wave 2 · Research</strong><p>Nova hashes &amp; cites 6 web sources</p></div></div>
          <div class="demo-mini-card">${pfpSvg("coder", 32)}<div><strong>Wave 2 · Build</strong><p>Coder ships tested implementation</p></div></div>
          <div class="demo-mini-card">${pfpSvg("sentinel", 32)}<div><strong>Wave 3 · Audit</strong><p>Sentinel verifies security &amp; SHA-256 log</p></div></div>
        </div>
      `;
    } else if (demoNav === "workflows") {
      demoCanvas.innerHTML = `
        <div class="demo-cards-grid">
          <div class="demo-mini-card">${pfpSvg("atlas", 30)}<div><strong>Weekday Morning Briefing</strong><p>Cron 08:30 · Local SQLite tasks &amp; calendar</p></div></div>
          <div class="demo-mini-card">${pfpSvg("sentinel", 30)}<div><strong>Nightly Audit Verify</strong><p>Cron 23:00 · SHA-256 hash chain check</p></div></div>
        </div>
      `;
    } else {
      demoCanvas.innerHTML = `
        <div class="demo-cards-grid">
          <div class="demo-mini-card">${pfpSvg("juno", 30)}<div><strong>Juno Desktop v0.1.0</strong><p>Local workspace · FTS5 memory active</p></div></div>
          <div class="demo-mini-card">${pfpSvg("pixel", 30)}<div><strong>Q4 Launch Deck</strong><p>Creative Studio · .xlsx &amp; .pdf verified</p></div></div>
        </div>
      `;
    }
  }

  document.querySelectorAll("[data-demo-nav]").forEach((btn) => {
    btn.addEventListener("click", () => {
      demoNav = btn.dataset.demoNav || "chat";
      renderDemoView();
    });
  });

  demoPill?.addEventListener("click", () => {
    if (!demoDropdown) return;
    const next = !demoDropdown.hidden;
    demoDropdown.hidden = next;
    demoPill.setAttribute("aria-expanded", String(!next));
  });

  heroPill?.addEventListener("click", () => heroPill.classList.toggle("active"));

  // 2. Freefall-style Interactive Presence Stage (.drop-stage)
  const STATES = {
    idle: {
      chip: "Idle · Ready in menu bar",
      caption: "10 quiet gray dots inside the #121212 stadium pill. Zero microphone capture until you hold Fn.",
      wave: false,
      scale: 1,
    },
    listening: {
      chip: "Listening · Mic Active",
      caption: "Hold Fn to talk. The pill expands with spring physics and 10 live CoreAudio frequency bands.",
      wave: true,
      scale: 1.07,
    },
    thinking: {
      chip: "Thinking · ModelRouter",
      caption: "ModelRouter chooses the optimal provider by capability, context window, and budget with automatic fallback.",
      wave: false,
      scale: 1.03,
    },
    acting: {
      chip: "Acting · Tools & AI Cursor",
      caption: "Running scoped MCP tools, isolated browser extraction, or click-through macOS Computer Control.",
      wave: false,
      scale: 1.05,
    },
    approval: {
      chip: "Waiting Approval",
      caption: "Paused in ApprovalQueue before sending messages, running untrusted scripts, or submitting forms.",
      wave: false,
      scale: 0.97,
    },
    paused: {
      chip: "Paused · User Takeover",
      caption: "Press Escape anytime to take control back immediately. Nothing resumes without you.",
      wave: false,
      scale: 0.95,
    },
    done: {
      chip: "Done · Audit Logged",
      caption: "Saved to local SQLite WAL, token cost recorded honestly, and SHA-256 audit chain updated.",
      wave: false,
      scale: 1.02,
    },
  };

  const dropStage = document.getElementById("drop-stage");
  const dsChip = document.getElementById("ds-chip");
  const dsCaption = document.getElementById("ds-caption");
  const dsMascot = document.getElementById("ds-mascot");
  const dsPill = document.getElementById("ds-pill");
  const dsBtns = document.querySelectorAll(".ds-btn");

  function renderState(key) {
    const s = STATES[key] || STATES.listening;
    if (dropStage) dropStage.dataset.s = key;
    if (dsChip) dsChip.textContent = s.chip;
    if (dsCaption) dsCaption.textContent = s.caption;
    if (dsMascot) dsMascot.style.transform = `scale(${s.scale})`;
    if (dsPill) dsPill.classList.toggle("active", s.wave);
  }

  dsBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      dsBtns.forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      renderState(btn.dataset.state);
    });
  });

  // 3. Interactive Use Cases Showcase (.uc-stage)
  const USE_CASES = {
    briefing: {
      eyebrow: "Atlas · Secretary & Automation",
      title: "Start every morning with a real local briefing",
      body: "Juno queries your SQLite tasks, calendar events, and notes to assemble a crisp daily briefing—and lets you turn any recurring request into a versioned local workflow.",
      chips: ["Tasks & Calendar", "Daily Briefing", "Versioned Workflows", "Local Cron"],
      snippet: "✓ 4 open tasks · 2 meetings · Daily Briefing saved to local notes",
    },
    research: {
      eyebrow: "Nova · Research Engine",
      title: "Every fact backed by a real SHA-256 source",
      body: "Juno's Research engine enforces a SQLite CHECK constraint so sourced facts cannot exist without a fetched, hashed source URL. Zero hallucinated citations.",
      chips: ["Real HTTP Fetch", "SHA-256 Snapshots", "SQLite CHECK Citations", "Exportable Briefs"],
      snippet: "✓ 6 sources hashed · 14 cited claims · 0 uncited facts",
    },
    swarms: {
      eyebrow: "Swarms & Visual Chains",
      title: "Orchestrate parallel agents on a visual canvas",
      body: "Run dependent agent waves with Kahn cycle checks, Agent Rooms, per-run budgets, and a 20-node React Flow visual chain builder with natural-language drafting.",
      chips: ["7 Built-in Agents", "Parallel DAG Waves", "Agent Rooms", "20 Chain Nodes"],
      snippet: "✓ Wave 1 (Nova + Coder) → Wave 2 (Pixel) → Wave 3 (Sentinel)",
    },
    creative: {
      eyebrow: "Pixel · Creative Studio",
      title: "Export real spreadsheets, PDFs, and charts",
      body: "Generate genuine .xlsx workbooks via ExcelJS, formatted .pdf reports via jsPDF, and clean .svg charts—written atomically to disk with SHA-256 verification.",
      chips: ["ExcelJS (.xlsx)", "jsPDF (.pdf)", "SVG Diagrams", "Atomic Disk Writes"],
      snippet: "✓ Q4-Budget.xlsx (18.4 KB) · SHA-256 verified on disk",
    },
    computer: {
      eyebrow: "Computer Control & Isolated Browser",
      title: "Hands-free Mac & web automation with guardrails",
      body: "Capture displays and synthesize CGEvent input with a click-through AI cursor overlay, or extract DOM in isolated multi-tab browser profiles with zero privileged IPC.",
      chips: ["Screen Capture", "Click-Through AI Cursor", "Esc Takeover", "Browser ≠ Computer"],
      snippet: "✓ Isolated browser profile · frame_untrusted active · Esc ready",
    },
    mcp: {
      eyebrow: "Coder & Sentinel · Ecosystem",
      title: "Connect MCP servers & review SKILL.md safely",
      body: "Discover tools over STDIO and Streamable HTTP with Keychain auth tokens. Imported SKILL.md bundles stay disabled and untrusted until you review and approve them.",
      chips: ["MCP STDIO & HTTP", "SKILL.md Review Gate", "OpenAPI Parser", "Git Inspector"],
      snippet: "✓ 12 MCP tools discovered · 1 imported skill awaiting review",
    },
  };

  const ucStage = document.getElementById("uc-stage");
  const ucTabs = document.querySelectorAll(".uc-tab");

  function renderUc(key) {
    const u = USE_CASES[key] || USE_CASES.briefing;
    if (!ucStage) return;
    ucStage.innerHTML = `
      <div>
        <span class="eyebrow">${u.eyebrow}</span>
        <h3 style="font-size:26px;line-height:1.15;margin-bottom:12px;">${u.title}</h3>
        <p style="font-size:15.5px;color:var(--ink-2);line-height:1.6;">${u.body}</p>
      </div>
      <div style="display:grid;gap:14px;">
        <div class="uc-pill-row">
          ${u.chips.map((c) => `<span class="uc-chip">${c}</span>`).join("")}
        </div>
        <div style="padding:14px 16px;border-radius:14px;background:var(--panel);font-family:var(--font-mono);font-size:12.5px;color:var(--ink);">
          ${u.snippet}
        </div>
      </div>
    `;
  }

  ucTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      ucTabs.forEach((t) => t.classList.remove("active"));
      tab.classList.add("active");
      renderUc(tab.dataset.uc);
    });
  });

  // 4. Interactive CLI Preview + Copy
  const CLI = {
    status: `$ juno status
{
  "db_status": { "journal_mode": "wal", "schema_version": 11 },
  "keychain_backend": "macos_security_framework",
  "pending_approvals": 0,
  "active_jobs": 0
}`,
    audit: `$ juno audit-verify
{
  "valid": true,
  "checked_entries": 103,
  "head_hash": "3e819a4f...c70d",
  "tampered": false
}`,
    export: `$ juno export > backup.json
{
  "schema": "juno.user_data_export.v1",
  "contains_secrets": false,
  "agents": 7,
  "audit_integrity": { "valid": true }
}`,
  };

  const cliPre = document.getElementById("cli-pre");
  const cliPills = document.querySelectorAll(".cli-pill");
  function renderCli(k) {
    if (cliPre) cliPre.textContent = CLI[k] || CLI.status;
  }
  cliPills.forEach((p) => {
    p.addEventListener("click", () => {
      cliPills.forEach((x) => x.classList.remove("active"));
      p.classList.add("active");
      renderCli(p.dataset.cli);
    });
  });

  const copyCliBtn = document.getElementById("copy-cli-btn");
  copyCliBtn?.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(copyCliBtn.dataset.copy || "");
      const span = copyCliBtn.querySelector("span");
      if (span) {
        const old = span.textContent;
        span.textContent = "Copied ✓";
        window.setTimeout(() => {
          span.textContent = old;
        }, 1600);
      }
    } catch {
      /* ignore clipboard error */
    }
  });

  // 5. GPU-composited voice pill wave bars (zero layout thrash, auto-pauses when off-screen)
  const pillEntries = Array.from(document.querySelectorAll(".voice-pill")).map((pill) => ({
    pill,
    bars: Array.from(pill.querySelectorAll(".vp-bar")),
    visible: false,
  }));

  let rafId = 0;
  let lastFrame = 0;

  function animatePills(ts) {
    rafId = 0;
    const anyVisible = pillEntries.some((e) => e.visible);
    if (!anyVisible) return;

    if (ts - lastFrame >= 33) {
      lastFrame = ts;
      const t = ts * 0.0055;
      for (const entry of pillEntries) {
        if (!entry.visible) continue;
        const active = entry.pill.classList.contains("active");
        for (let i = 0; i < entry.bars.length; i += 1) {
          const bar = entry.bars[i];
          if (!active) {
            bar.style.transform = "scaleY(0.2)";
          } else {
            const cw = 1 - Math.abs(i - 4.5) / 5.5;
            const w = 0.5 + 0.5 * Math.sin(t + i * 0.72) * Math.cos(t * 0.63 - i * 0.35);
            const scale = (0.3 + w * 0.75 * (0.45 + cw * 0.75)).toFixed(3);
            bar.style.transform = `scaleY(${scale})`;
          }
        }
      }
    }
    rafId = window.requestAnimationFrame(animatePills);
  }

  if ("IntersectionObserver" in window) {
    const io = new IntersectionObserver(
      (entries) => {
        for (const ioEntry of entries) {
          const match = pillEntries.find((p) => p.pill === ioEntry.target);
          if (match) match.visible = ioEntry.isIntersecting;
        }
        if (!rafId && pillEntries.some((e) => e.visible)) {
          rafId = window.requestAnimationFrame(animatePills);
        }
      },
      { threshold: 0.05 },
    );
    for (const entry of pillEntries) io.observe(entry.pill);
  } else {
    for (const entry of pillEntries) entry.visible = true;
    rafId = window.requestAnimationFrame(animatePills);
  }

  syncTopPill();
  renderDemoView();
  renderState("listening");
  renderUc("briefing");
  renderCli("status");
});
