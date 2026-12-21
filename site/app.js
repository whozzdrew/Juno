window.addEventListener("DOMContentLoaded", () => {
  if (window.lucide && typeof window.lucide.createIcons === "function") {
    window.lucide.createIcons();
  }

  if (typeof window.Lenis === "function") {
    const lenis = new window.Lenis({ duration: 1.05, smoothWheel: true });
    function raf(time) {
      lenis.raf(time);
      window.requestAnimationFrame(raf);
    }
    window.requestAnimationFrame(raf);
  }

  if (window.gsap) {
    window.gsap.from(".hero-anim", {
      y: 16,
      opacity: 0,
      duration: 0.72,
      stagger: 0.08,
      ease: "power3.out",
      clearProps: "all",
    });
  }

  // 1. Hero Grokbot-style interactive conversations
  const THREADS = {
    atlas: {
      name: "Atlas",
      letter: "A",
      avClass: "av-emerald",
      meta: "Local SQLite · Ready",
      pillActive: true,
      blocks: [
        {
          type: "steps",
          items: [
            "<strong>Secretary</strong> → 4 open tasks pulled from SQLite",
            "<strong>Calendar</strong> → 2 meetings today · next at 2:00 PM",
            "<strong>Memory FTS5</strong> → Q4 launch notes attached",
          ],
        },
        {
          type: "ai",
          text: "Your morning briefing is ready. Want me to block 90 minutes for deep work and run this every weekday?",
        },
        { type: "user", text: "Yes, block 10:30–12:00 and run this every weekday." },
        { type: "div", text: "Created workflow · Weekday Morning Briefing" },
        { type: "ai", text: "Done." },
      ],
    },
    nova: {
      name: "Nova",
      letter: "N",
      avClass: "av-amber",
      meta: "Research · DB-Cited",
      pillActive: false,
      blocks: [
        {
          type: "steps",
          items: [
            "<strong>Browser</strong> → 6 sources fetched &amp; SHA-256 hashed",
            "<strong>Research</strong> → 14 claims linked to real source IDs",
            "<strong>Creative Studio</strong> → SQLite-Report.xlsx verified",
          ],
        },
        {
          type: "ai",
          text: "Finished comparing WAL throughput across all 6 sources. Every claim links to a real fetched snapshot—zero invented citations.",
        },
        { type: "user", text: "Export the summary table as a PDF too." },
        { type: "ai", text: "Saved <code>SQLite-Summary.pdf</code> to your local artifacts folder." },
      ],
    },
    coder: {
      name: "Coder",
      letter: "C",
      avClass: "av-blue",
      meta: "DevEnv · MCP Active",
      pillActive: false,
      blocks: [
        {
          type: "steps",
          items: [
            "<strong>Git</strong> → branch <code>main</code> inspected · clean diff",
            "<strong>MCP Server</strong> → 12 tools discovered over STDIO",
            "<strong>Terminal</strong> → <code>cargo test --workspace</code> · 55 passed",
          ],
        },
        {
          type: "ai",
          text: "All 55 Rust workspace tests and 32 frontend tests passed with zero Clippy warnings.",
        },
        { type: "user", text: "Great. Summarize the diff for the release notes." },
      ],
    },
    echo: {
      name: "Echo",
      letter: "E",
      avClass: "av-violet",
      meta: "ApprovalQueue · Gated",
      pillActive: false,
      blocks: [
        {
          type: "steps",
          items: [
            "<strong>Keychain</strong> → OAuth token resolved in Rust (never logged)",
            "<strong>ApprovalQueue</strong> → paused before sending outbound email",
          ],
        },
        {
          type: "ai",
          text: "The weekly update draft to <strong>team@example.com</strong> is parked on your screen. Nothing goes out until you approve it.",
        },
        { type: "approve" },
      ],
    },
  };

  const chatBody = document.getElementById("chat-body");
  const chatAv = document.getElementById("chat-av");
  const chatTitle = document.getElementById("chat-title");
  const chatMeta = document.getElementById("chat-meta");
  const chatPh = document.getElementById("chat-ph");
  const heroPill = document.getElementById("hero-voice-pill");
  const micBtn = document.getElementById("chat-mic-btn");
  const threadRows = document.querySelectorAll(".t-row");

  function renderThread(key) {
    const t = THREADS[key] || THREADS.atlas;
    if (chatAv) {
      chatAv.className = `t-av sm ${t.avClass}`;
      chatAv.textContent = t.letter;
    }
    if (chatTitle) chatTitle.textContent = t.name;
    if (chatMeta) chatMeta.textContent = t.meta;
    if (chatPh) chatPh.textContent = `Message ${t.name}…`;
    if (heroPill) heroPill.classList.toggle("active", t.pillActive);

    if (!chatBody) return;
    chatBody.innerHTML = t.blocks
      .map((b) => {
        if (b.type === "steps") {
          return `<div class="b-steps">${b.items.map((l) => `<div><span class="b-ok">✓</span><span>${l}</span></div>`).join("")}</div>`;
        }
        if (b.type === "ai") return `<div class="b-ai">${b.text}</div>`;
        if (b.type === "user") return `<div class="b-user">${b.text}</div>`;
        if (b.type === "div") return `<div class="b-div">${b.text}</div>`;
        if (b.type === "approve") {
          return `
            <div class="b-approve" id="approve-box">
              <span><strong>Approval required</strong> · Send email to team@example.com</span>
              <div class="b-approve-btns">
                <button type="button" class="b-btn" data-dec="deny">Deny</button>
                <button type="button" class="b-btn ok" data-dec="ok">Approve</button>
              </div>
            </div>`;
        }
        return "";
      })
      .join("");

    chatBody.querySelectorAll("[data-dec]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const box = document.getElementById("approve-box");
        if (!box) return;
        const ok = btn.dataset.dec === "ok";
        box.innerHTML = ok
          ? `<span><strong>Approved ✓</strong> Sent and recorded in SHA-256 audit log.</span>`
          : `<span><strong>Denied ✕</strong> Draft kept local and logged to audit trail.</span>`;
      });
    });
  }

  threadRows.forEach((row) => {
    row.addEventListener("click", () => {
      threadRows.forEach((r) => {
        r.classList.remove("active");
        r.setAttribute("aria-selected", "false");
      });
      row.classList.add("active");
      row.setAttribute("aria-selected", "true");
      renderThread(row.dataset.thread);
    });
  });

  const toggleHeroPill = () => heroPill?.classList.toggle("active");
  heroPill?.addEventListener("click", toggleHeroPill);
  micBtn?.addEventListener("click", toggleHeroPill);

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

  // 5. Smooth voice pill wave bars
  function animatePills(ts) {
    const t = ts * 0.0055;
    document.querySelectorAll(".voice-pill").forEach((pill) => {
      const active = pill.classList.contains("active");
      pill.querySelectorAll(".vp-bar").forEach((bar, i) => {
        if (!active) {
          bar.style.height = "4.5px";
        } else {
          const cw = 1 - Math.abs(i - 4.5) / 5.5;
          const w = 0.5 + 0.5 * Math.sin(t + i * 0.72) * Math.cos(t * 0.63 - i * 0.35);
          bar.style.height = `${Math.round(7 + w * 18 * (0.45 + cw * 0.75))}px`;
        }
      });
    });
    window.requestAnimationFrame(animatePills);
  }

  renderThread("atlas");
  renderState("listening");
  renderUc("briefing");
  renderCli("status");
  window.requestAnimationFrame(animatePills);
});
