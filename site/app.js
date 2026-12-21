window.addEventListener("DOMContentLoaded", () => {
  // 1. Initialize Lucide icons
  if (window.lucide && typeof window.lucide.createIcons === "function") {
    window.lucide.createIcons();
  }

  // 2. Initialize Lenis smooth scroll
  if (typeof window.Lenis === "function") {
    const lenis = new window.Lenis({
      duration: 1.05,
      smoothWheel: true,
    });
    function raf(time) {
      lenis.raf(time);
      window.requestAnimationFrame(raf);
    }
    window.requestAnimationFrame(raf);
  }

  // 3. Subtle GSAP hero entrance (elements stay visible even if GSAP is blocked)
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

  // 4. Grokbot-style interactive agent threads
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
        {
          type: "divider",
          text: "Created workflow · Weekday Morning Briefing",
        },
        {
          type: "assistant",
          text: "Done.",
        },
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
        {
          type: "user",
          text: "Export the summary table as a PDF too.",
        },
        {
          type: "assistant",
          text: "Saved <code>SQLite-Summary.pdf</code> to your local artifacts folder.",
        },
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
        {
          type: "user",
          text: "Nice. Summarize the diff for the release notes.",
        },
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
        {
          type: "approval",
        },
      ],
    },
  };

  const messagesEl = document.getElementById("chat-messages");
  const headerAvatar = document.getElementById("chat-header-avatar");
  const headerTitle = document.getElementById("chat-header-title");
  const headerMeta = document.getElementById("chat-header-meta");
  const placeholderEl = document.getElementById("chat-composer-placeholder");
  const whisperPill = document.getElementById("whisper-pill");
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
    if (whisperPill) whisperPill.classList.toggle("active", t.pillActive);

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
            <div id="preview-approval" class="max-w-lg flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-amber-300/60 bg-amber-50/80 px-4 py-3 text-[13px] text-amber-950">
              <span><strong>Approval required:</strong> Send email to team@example.com</span>
              <div class="flex gap-2">
                <button type="button" data-action="deny" class="rounded-full border border-black/10 bg-white px-3 py-1 text-[12px] font-medium text-zinc-700 hover:bg-zinc-50">Deny</button>
                <button type="button" data-action="approve" class="rounded-full bg-[#111113] px-3 py-1 text-[12px] font-medium text-white hover:bg-zinc-800">Approve once</button>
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

  const toggleWave = () => whisperPill?.classList.toggle("active");
  whisperPill?.addEventListener("click", toggleWave);
  pillToggleBtn?.addEventListener("click", toggleWave);

  // Copy button
  document.querySelectorAll(".copy-trigger").forEach((btn) => {
    btn.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(btn.dataset.copy || "");
        const prev = btn.textContent;
        btn.textContent = "Copied ✓";
        window.setTimeout(() => {
          btn.textContent = prev;
        }, 1500);
      } catch {
        btn.textContent = "Failed";
      }
    });
  });

  // Smooth deterministic WhisperFlow voice pill wave animation
  function animateWhisperPill(ts) {
    const t = ts * 0.0055;
    if (whisperPill) {
      const active = whisperPill.classList.contains("active");
      whisperPill.querySelectorAll(".wp-bar").forEach((bar, i) => {
        if (!active) {
          bar.style.height = "4.5px";
        } else {
          const centerWeight = 1 - Math.abs(i - 4.5) / 5.5;
          const wave = 0.5 + 0.5 * Math.sin(t + i * 0.72) * Math.cos(t * 0.63 - i * 0.35);
          bar.style.height = `${Math.round(7 + wave * 18 * (0.45 + centerWeight * 0.75))}px`;
        }
      });
    }
    window.requestAnimationFrame(animateWhisperPill);
  }

  renderThread("atlas");
  window.requestAnimationFrame(animateWhisperPill);
});
