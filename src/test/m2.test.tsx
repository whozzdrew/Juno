import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import App from "@/App";
import { MarkdownMessage } from "@/features/chat/MarkdownMessage";
import { ipc } from "@/lib/ipc";
import { DEFAULT_SETTINGS, resetStoreInternals, useAppStore } from "@/stores/appStore";

function resetStore() {
  const fresh = structuredClone(DEFAULT_SETTINGS);
  resetStoreInternals(fresh);
  useAppStore.setState({
    activeNav: "home",
    activeSettingsSection: "general",
    commandLauncherOpen: false,
    globalSearchOpen: false,
    notificationsOpen: false,
    settings: fresh,
    overview: null,
    platform: null,
    notifications: [],
    approvals: [],
    jobs: [],
    bootState: "idle",
    backendError: null,
    savingSettings: false,
    toastError: null,
  });
}

describe("M2 AI Chat, Providers, Projects & Memory", () => {
  beforeEach(() => {
    resetStore();
    vi.restoreAllMocks();
  });

  it("renders markdown tables, code, and math safely without executing raw HTML scripts", () => {
    const sample = `
| Col | Val |
| --- | --- |
| A   | 42  |

\`\`\`ts
const x = 1;
\`\`\`

Inline math $E=mc^2$ and <script>alert('xss')</script>
`;
    const { container } = render(<MarkdownMessage content={sample} />);
    expect(screen.getByRole("table")).toBeVisible();
    expect(screen.getByText("42")).toBeVisible();
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector(".katex")).not.toBeNull();
  });

  it("renders live AI Providers settings and adds a local Ollama provider", async () => {
    const listSpy = vi.spyOn(ipc, "listProviders").mockResolvedValue([]);
    const createSpy = vi.spyOn(ipc, "createProvider").mockResolvedValue({
      id: "p1",
      kind: "ollama",
      display_name: "Ollama Local",
      base_url: "http://127.0.0.1:11434",
      secret_ref: null,
      secret_last4: null,
      has_secret: false,
      enabled: true,
      health_status: "unknown",
      last_latency_ms: null,
      last_checked_at: null,
      last_error: null,
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    });

    render(<App />);
    const nav = screen.getByRole("navigation", { name: /primary navigation/i });
    fireEvent.click(within(nav).getByRole("button", { name: /^Settings/i }));
    const settingsNav = await screen.findByRole("navigation", { name: /settings sections/i });
    fireEvent.click(within(settingsNav).getByRole("button", { name: /^AI Providers/i }));

    expect(await screen.findByText("No AI providers connected")).toBeVisible();
    listSpy.mockResolvedValueOnce([
      {
        id: "p1",
        kind: "ollama",
        display_name: "Ollama Local",
        base_url: "http://127.0.0.1:11434",
        secret_ref: null,
        secret_last4: null,
        has_secret: false,
        enabled: true,
        health_status: "unknown",
        last_latency_ms: null,
        last_checked_at: null,
        last_error: null,
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
    ]);
    fireEvent.click(screen.getByRole("button", { name: "Add provider" }));

    await waitFor(() => {
      expect(createSpy).toHaveBeenCalled();
      expect(screen.getByText("Ollama Local")).toBeVisible();
    });
  });

  it("shows honest Phase N gate for unbuilt slash commands in Chat", async () => {
    vi.spyOn(ipc, "listConversations").mockResolvedValue([]);
    vi.spyOn(ipc, "listChatFolders").mockResolvedValue([]);
    vi.spyOn(ipc, "listModels").mockResolvedValue([]);
    vi.spyOn(ipc, "listSlashCommands").mockResolvedValue([
      {
        command: "/swarm",
        description: "Launch a multi-agent swarm (Phase 5)",
        phase: 5,
        active_now: false,
        target_nav: "swarms",
      },
    ]);

    render(<App />);
    const nav = screen.getByRole("navigation", { name: /primary navigation/i });
    fireEvent.click(within(nav).getByRole("button", { name: /^Chat/i }));

    const input = await screen.findByRole("textbox", { name: "Chat message" });
    fireEvent.change(input, { target: { value: "/swarm test" } });
    fireEvent.click(screen.getByRole("button", { name: "Send message" }));

    expect(
      await screen.findByText(/\/swarm is available in Phase 5/i),
    ).toBeVisible();
  });
});
