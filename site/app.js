window.addEventListener("DOMContentLoaded", () => {
  // 1. Initialize Lucide icons
  if (window.lucide && typeof window.lucide.createIcons === "function") {
    window.lucide.createIcons();
  }

  // 2. Initialize Lenis smooth scroll
  if (typeof window.Lenis === "function") {
    const lenis = new window.Lenis({ duration: 1.05, smoothWheel: true });
    function raf(time) {
      lenis.raf(time);
      window.requestAnimationFrame(raf);
    }
    window.requestAnimationFrame(raf);
  }

  // 3. Subtle GSAP hero entrance
  if (window.gsap) {
    window.gsap.from(".hero-stagger", {
      y: 16,
      opacity: 0,
      duration: 0.7,
      stagger: 0.08,
      ease: "power3.out",
      clearProps: "all",
    });
  }

  // 4. Interactive Hero Agent Threads
  const THREADS = {
    atlas: {
      name: "Atlas",
      letter: "A",
      color: "bg-emerald-500",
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
          type: "assistant",
          text: "Your morning briefing is ready. You have 4 open tasks and 2 afternoon meetings. Want me to block 90 minutes for deep work?",
        },
        {
          type: "user",
          text: "Yes, block 10:30–12:00 and run this briefing every weekday.",
        },
        { type: "divider", text: "Created workflow · Weekday Morning Briefing" },
        { type: "assistant", text: "Done." },
      ],
    },
    nova: {
      name: "Nova",
      letter: "N",
      color: "bg-amber-500",
      meta: "Research · DB-Cited",
      pillActive: false,
      blocks: [
        {
          type: "steps",
          items: [
            "<strong>Browser</strong> → 6 sources fetched &amp; SHA-256 hashed",
            "<strong>Research</strong> → 14 claims linked to real source IDs",
            "<strong>Creative Studio</strong> → SQLite-Report.xlsx written &amp; verified",
          ],
        },
        {
          type: "assistant",
          text: "Finished comparing WAL throughput across all 6 sources. Zero uncited claims—every row links directly to the fetched source snapshot.",
        },
        { type: "user", text: "Export the summary table as a PDF too." },
        { type: "assistant", text: "Saved <code>SQLite-Summary.pdf</code> to your local artifacts folder." },
      ],
    },
    coder: {
      name: "Coder",
      letter: "C",
      color: "bg-blue-500",
      meta: "DevEnv · MCP Active",
      pillActive: false,
      blocks: [
        {
          type: "steps",
          items: [
            "<strong>Git</strong> → branch <code>main</code> inspected · 2 modified files",
            "<strong>MCP Server</strong> → 12 tools discovered over STDIO",
            "<strong>Terminal</strong> → <code>cargo test --workspace</code> · 55 passed",
          ],
        },
        {
          type: "assistant",
          text: "All 55 Rust workspace tests and 32 frontend tests passed with zero Clippy warnings.",
        },
        { type: "user", text: "Nice. Summarize the diff for the release notes." },
      ],
    },
    echo: {
      name: "Echo",
      letter: "E",
      color: "bg-violet-500",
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
          type: "assistant",
          text: "The weekly update draft to <strong>team@example.com</strong> is parked on your screen. Nothing goes out until you approve it.",
        },
        { type: "approval" },
      ],
    },
  };

  const messagesEl = document.getElementById("chat-messages");
  const headerAvatar = document.getElementById("chat-header-avatar");
  const headerTitle = document.getElementById("chat-header-title");
  const headerMeta = document.getElementById("chat-header-meta");
  const placeholderEl = document.getElementById("chat-composer-placeholder");
  const heroPill = document.getElementById("hero-voice-pill");
  const pillToggleBtn = document.getElementById("pill-toggle-btn");
  const threadBtns = document.querySelectorAll(".thread-btn");

  function renderThread(key) {
    const t = THREADS[key] || THREADS.atlas;
    if (headerAvatar) {
      headerAvatar.className = `flex h-7 w-7 items-center justify-center rounded-full ${t.color} text-xs font-semibold text-white`;
      headerAvatar.textContent = t.letter;
    }
    if (headerTitle) headerTitle.textContent = t.name;
    if (headerMeta) headerMeta.textContent = t.meta;
    if (placeholderEl) placeholderEl.textContent = `Message ${t.name}…`;
    if (heroPill) heroPill.classList.toggle("active", t.pillActive);

    if (!messagesEl) return;
    messagesEl.innerHTML = t.blocks
      .map((b) => {
        if (b.type === "steps") {
          return `
            <div class="max-w-lg rounded-2xl bg-[#f3f3f5] px-4 py-3 text-[13px] text-zinc-700 space-y-1.5">
              ${b.items.map((line) => `<div class="flex items-start gap-2"><span class="text-emerald-600 font-semibold">✓</span><span>${line}</span></div>`).join("")}
            </div>`;
        }
        if (b.type === "assistant") {
          return `
            <div class="max-w-lg rounded-[20px] bg-[#f3f3f5] px-4 py-3 text-[14px] leading-relaxed text-[#111113]">
              ${b.text}
            </div>`;
        }
        if (b.type === "user") {
          return `
            <div class="ml-auto w-fit max-w-md rounded-[22px] bg-[#111113] px-4 py-2.5 text-[14px] text-white shadow-sm">
              ${b.text}
            </div>`;
        }
        if (b.type === "divider") {
          return `<p class="py-1 text-center text-[12px] font-medium text-zinc-400">${b.text}</p>`;
        }
        if (b.type === "approval") {
          return `
            <div id="preview-approval" class="max-w-lg flex items-center justify-between gap-3 rounded-2xl border border-amber-300/70 bg-amber-50/90 px-4 py-3 text-[13px] text-amber-950">
              <span class="min-w-0"><strong>Approval required</strong> · Send email to team@example.com</span>
              <div class="flex shrink-0 gap-2">
                <button type="button" data-action="deny" class="rounded-full border border-black/10 bg-white px-3 py-1 text-[12px] font-medium text-zinc-700 hover:bg-zinc-50">Deny</button>
                <button type="button" data-action="approve" class="rounded-full bg-[#111113] px-3 py-1 text-[12px] font-medium text-white hover:bg-zinc-800">Approve</button>
              </div>
            </div>`;
        }
        return "";
      })
      .join("");

    messagesEl.querySelectorAll("[data-action]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const box = document.getElementById("preview-approval");
        if (!box) return;
        const ok = btn.dataset.action === "approve";
        box.className = ok
          ? "max-w-lg rounded-2xl border border-emerald-200 bg-emerald-50 px-4 py-3 text-[13px] text-emerald-900"
          : "max-w-lg rounded-2xl border border-zinc-200 bg-zinc-100 px-4 py-3 text-[13px] text-zinc-700";
        box.innerHTML = ok
          ? "<strong>Approved ✓</strong> Sent and recorded in SHA-256 audit log."
          : "<strong>Denied ✕</strong> Draft kept local and logged to audit trail.";
      });
    });
  }

  threadBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      threadBtns.forEach((b) => {
        b.classList.remove("active");
        b.setAttribute("aria-selected", "false");
      });
      btn.classList.add("active");
      btn.setAttribute("aria-selected", "true");
      renderThread(btn.dataset.thread);
    });
  });

  const toggleHeroPill = () => heroPill?.classList.toggle("active");
  heroPill?.addEventListener("click", toggleHeroPill);
  pillToggleBtn?.addEventListener("click", toggleHeroPill);

  // 5. Interactive Fn Keycap Demo in Bento Card 1
  const fnKey = document.getElementById("fn-demo-key");
  const bentoPill = document.getElementById("bento-voice-pill");
  const fnTranscript = document.getElementById("fn-demo-transcript");
  const setFnActive = (active) => {
    fnKey?.classList.toggle("pressed", active);
    bentoPill?.classList.toggle("active", active);
    if (fnTranscript) {
      fnTranscript.innerHTML = active
        ? `“Summarize my open tasks and schedule deep work…”`
        : `Press or hold <strong>fn</strong> to test the voice pill`;
    }
  };
  fnKey?.addEventListener("mousedown", () => setFnActive(true));
  fnKey?.addEventListener("mouseup", () => setFnActive(false));
  fnKey?.addEventListener("mouseleave", () => setFnActive(false));
  fnKey?.addEventListener("click", () => {
    const isNow = !bentoPill?.classList.contains("active");
    setFnActive(isNow);
  });

  // 6. Interactive 7 Built-in Agents Spotlight
  const AGENTS = {
    atlas: {
      name: "Atlas",
      role: "Planner & Chief of Staff",
      color: "bg-emerald-500",
      tools: ["Secretary Tasks", "Calendar", "Workflows", "Memory FTS5"],
      desc: "Turns messy goals into structured plans, builds daily briefings from your local SQLite tasks, and coordinates multi-agent swarms.",
    },
    nova: {
      name: "Nova",
      role: "Research & Citations",
      color: "bg-amber-500",
      tools: ["Isolated Browser", "SHA-256 Sources", "Research Claims"],
      desc: "Fetches real web sources, hashes snapshots, and writes structured research briefs with database-enforced citations—never invented links.",
    },
    pixel: {
      name: "Pixel",
      role: "Creative Studio",
      color: "bg-pink-500",
      tools: ["ExcelJS (.xlsx)", "jsPDF (.pdf)", "SVG Charts", "Markdown"],
      desc: "Produces real, verified spreadsheets, PDFs, diagrams, and decks saved atomically to disk with SHA-256 checksums.",
    },
    coder: {
      name: "Coder",
      role: "DevEnv & Engineering",
      color: "bg-blue-500",
      tools: ["Git Inspector", "MCP STDIO/HTTP", "Approval-Gated Shell"],
      desc: "Reads repositories, connects to MCP servers, inspects diffs, and runs tests with explicit approval gates before mutating commands.",
    },
    sage: {
      name: "Sage",
      role: "Knowledge & Memory",
      color: "bg-indigo-500",
      tools: ["FTS5 Search", "Project Context", "Notes"],
      desc: "Curates your editable, deletable local memory graph so Juno recalls decisions and project context without bloated prompts.",
    },
    sentinel: {
      name: "Sentinel",
      role: "Security & Audit",
      color: "bg-rose-500",
      tools: ["Audit Chain Verify", "Skill Reviewer", "13 Permission Domains"],
      desc: "Reviews imported SKILL.md bundles before enabling, verifies SHA-256 audit log integrity, and flags prompt-injection attempts.",
    },
    echo: {
      name: "Echo",
      role: "Voice & Communications",
      color: "bg-violet-500",
      tools: ["Push-to-Talk", "Natural TTS", "Approval-Gated Comms"],
      desc: "Handles natural spoken conversations with barge-in and drafts outbound emails/messages that always wait for your approval before sending.",
    },
  };

  const rosterBtns = document.querySelectorAll(".roster-pill");
  const spotlightEl = document.getElementById("agent-spotlight");

  function renderAgent(key) {
    const a = AGENTS[key] || AGENTS.atlas;
    if (!spotlightEl) return;
    spotlightEl.innerHTML = `
      <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
        <div class="flex items-center gap-3.5">
          <span class="flex h-12 w-12 shrink-0 items-center justify-center rounded-2xl ${a.color} text-lg font-bold text-white shadow-sm">${a.name[0]}</span>
          <div>
            <h3 class="text-lg font-bold text-[#111113]">${a.name}</h3>
            <p class="text-[13px] font-medium text-zinc-500">${a.role}</p>
          </div>
        </div>
        <div class="flex flex-wrap gap-1.5">
          ${a.tools.map((tool) => `<span class="rounded-full bg-[#f4f4f6] px-3 py-1 text-[11.5px] font-medium text-zinc-700">${tool}</span>`).join("")}
        </div>
      </div>
      <p class="mt-4 text-[14.5px] leading-relaxed text-zinc-600">${a.desc}</p>
    `;
  }

  rosterBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      rosterBtns.forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      renderAgent(btn.dataset.agent);
    });
  });

  // 7. Interactive Security Hash Verify + CLI Output Switcher
  const verifyBtn = document.getElementById("verify-chain-btn");
  const verifyStatus = document.getElementById("verify-chain-status");
  verifyBtn?.addEventListener("click", () => {
    if (!verifyStatus) return;
    verifyStatus.textContent = "verifying…";
    window.setTimeout(() => {
      verifyStatus.textContent = "verified ✓ (103/103)";
    }, 350);
  });

  const CLI_OUTPUTS = {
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

  const cliOutput = document.getElementById("cli-output");
  const cliTabs = document.querySelectorAll(".cli-tab");
  function renderCli(key) {
    if (cliOutput) cliOutput.textContent = CLI_OUTPUTS[key] || CLI_OUTPUTS.status;
  }
  cliTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      cliTabs.forEach((t) => t.classList.remove("active"));
      tab.classList.add("active");
      renderCli(tab.dataset.cli);
    });
  });

  // 8. Animate all active voice pills smoothly
  function animatePills(ts) {
    const t = ts * 0.0055;
    document.querySelectorAll(".juno-voice-pill").forEach((pill) => {
      const active = pill.classList.contains("active");
      pill.querySelectorAll(".vp-bar").forEach((bar, i) => {
        if (!active) {
          bar.style.height = "4.5px";
        } else {
          const centerWeight = 1 - Math.abs(i - 4.5) / 5.5;
          const wave = 0.5 + 0.5 * Math.sin(t + i * 0.72) * Math.cos(t * 0.63 - i * 0.35);
          bar.style.height = `${Math.round(7 + wave * 18 * (0.45 + centerWeight * 0.75))}px`;
        }
      });
    });
    window.requestAnimationFrame(animatePills);
  }

  renderThread("atlas");
  renderAgent("atlas");
  renderCli("status");
  window.requestAnimationFrame(animatePills);
});
