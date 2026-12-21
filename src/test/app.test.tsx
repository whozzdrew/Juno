import { describe, expect, it, vi, beforeEach } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import App from "@/App";
import { ErrorBoundary } from "@/components/ui/ErrorBoundary";
import { ipc } from "@/lib/ipc";
import { DEFAULT_SETTINGS, resetStoreInternals, useAppStore } from "@/stores/appStore";
import { NAV_ITEMS, SETTINGS_SECTIONS } from "@/types/nav";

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

describe("Juno desktop shell (Phase 1)", () => {
  beforeEach(() => {
    resetStore();
    document.documentElement.classList.remove("dark", "light");
    document.documentElement.classList.add("dark");
    vi.restoreAllMocks();
  });

  it("returns honest NotInDesktopRuntime error outside Tauri runtime", async () => {
    await expect(ipc.getSettings()).rejects.toMatchObject({
      code: "NotInDesktopRuntime",
      category: "platform",
      recoverable: false,
    });
    await expect(ipc.searchGlobal("test")).rejects.toMatchObject({
      code: "NotInDesktopRuntime",
    });
  });

  it("renders all 16 §2 navigation areas and honest Phase N views with zero fake controls", async () => {
    render(<App />);
    const nav = screen.getByRole("navigation", { name: /primary navigation/i });
    expect(NAV_ITEMS).toHaveLength(16);

    for (const item of NAV_ITEMS) {
      expect(within(nav).getByRole("button", { name: new RegExp(item.label, "i") })).toBeVisible();
    }

    // Check every unbuilt section shows exact Phase N and ZERO interactive fake controls.
    for (const item of NAV_ITEMS.filter((n) => !n.built)) {
      fireEvent.click(within(nav).getByRole("button", { name: new RegExp(item.label, "i") }));
      const main = screen.getByRole("main");
      await waitFor(() => {
        expect(within(main).getByText(`Available in Phase ${item.phase}`)).toBeVisible();
      });
      expect(within(main).queryAllByRole("button")).toHaveLength(0);
      expect(within(main).queryAllByRole("textbox")).toHaveLength(0);
      expect(within(main).queryAllByRole("combobox")).toHaveLength(0);
    }
  });

  it("renders all 17 §24 settings sections with honest unbuilt cards", async () => {
    render(<App />);
    expect(SETTINGS_SECTIONS).toHaveLength(17);
    const nav = screen.getByRole("navigation", { name: /primary navigation/i });
    fireEvent.click(within(nav).getByRole("button", { name: /^Settings/i }));

    const settingsNav = await screen.findByRole("navigation", { name: /settings sections/i });
    for (const sec of SETTINGS_SECTIONS) {
      expect(
        within(settingsNav).getByRole("button", { name: new RegExp(sec.label, "i") }),
      ).toBeVisible();
    }

    // Unbuilt Computer Control section must show Phase 6 with zero fake controls.
    fireEvent.click(within(settingsNav).getByRole("button", { name: /^Computer Control/i }));
    expect(await screen.findByText("Available in Phase 6")).toBeVisible();
    const content = screen.getByLabelText(/Computer Control — coming in Phase 6/i);
    expect(within(content).queryAllByRole("switch")).toHaveLength(0);
    expect(within(content).queryAllByRole("textbox")).toHaveLength(0);
  });

  it("applies light theme immediately and invokes saveSettings persistence", async () => {
    const saveSpy = vi.spyOn(ipc, "saveSettings").mockImplementation(async (s) => s);
    vi.spyOn(ipc, "getShellOverview").mockResolvedValue({
      display_name: "Drew",
      pending_approvals: 0,
      unread_notifications: 0,
      active_jobs: 0,
      audit_entries: 0,
      providers_configured: 0,
      memory_items_count: 0,
      projects_count: 0,
      db_status: {
        path: "/tmp/juno.db",
        schema_version: 1,
        journal_mode: "wal",
        foreign_keys: true,
        integrity_ok: true,
        size_bytes: 4096,
      },
      keychain_available: false,
      keychain_backend: "unavailable",
    });

    render(<App />);
    const nav = screen.getByRole("navigation", { name: /primary navigation/i });
    fireEvent.click(within(nav).getByRole("button", { name: /^Settings/i }));
    const settingsNav = await screen.findByRole("navigation", { name: /settings sections/i });
    fireEvent.click(within(settingsNav).getByRole("button", { name: /^Appearance/i }));

    fireEvent.click(await screen.findByRole("button", { name: /Light Warm alabaster/i }));
    await waitFor(() => {
      expect(document.documentElement.classList.contains("light")).toBe(true);
      expect(saveSpy).toHaveBeenCalledWith(
        expect.objectContaining({
          appearance: expect.objectContaining({ theme: "light" }),
        }),
      );
    });
  });

  it("filters commands fuzzily in Command Launcher and handles empty matches", async () => {
    render(<App />);
    fireEvent.keyDown(window, { key: "k", metaKey: true });

    const dialog = await screen.findByRole("dialog", { name: /command launcher/i });
    const input = within(dialog).getByRole("combobox", { name: "Search commands" });

    fireEvent.change(input, { target: { value: "storage" } });
    expect(within(dialog).getByRole("option", { name: /Settings: Storage/i })).toBeVisible();

    fireEvent.change(input, { target: { value: "zzzz-no-match-999" } });
    expect(within(dialog).getByText(/No matching commands/i)).toBeVisible();

    fireEvent.keyDown(input, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /command launcher/i })).not.toBeInTheDocument();
    });
  });

  it("renders Analytics with honest zero counters and no fabricated data", async () => {
    vi.spyOn(ipc, "getAnalyticsSummary").mockResolvedValue({
      total_events: 0,
      succeeded_events: 0,
      failed_events: 0,
      cancelled_events: 0,
      input_tokens: 0,
      output_tokens: 0,
      cached_tokens: 0,
      confirmed_cost_usd: 0,
      estimated_cost_usd: 0,
      unknown_cost_events: 0,
      avg_latency_ms: null,
      by_provider_model: [],
    });

    render(<App />);
    const nav = screen.getByRole("navigation", { name: /primary navigation/i });
    fireEvent.click(within(nav).getByRole("button", { name: /^Analytics/i }));

    expect(await screen.findByText("No usage recorded yet")).toBeVisible();
    expect(screen.getAllByText("$0.0000", { exact: true })).toHaveLength(2);
  });

  it("recovers from render errors via ErrorBoundary", () => {
    const spy = vi.spyOn(console, "error").mockImplementation(() => undefined);
    let shouldThrow = true;
    function Flaky() {
      if (shouldThrow) throw new Error("Simulated render crash");
      return <div>Recovered content</div>;
    }

    const { rerender } = render(
      <ErrorBoundary resetKey="k1">
        <Flaky />
      </ErrorBoundary>,
    );

    expect(screen.getByText("This view ran into a problem")).toBeVisible();
    expect(screen.getByText("Simulated render crash")).toBeVisible();

    shouldThrow = false;
    fireEvent.click(screen.getByRole("button", { name: /reload view/i }));
    rerender(
      <ErrorBoundary resetKey="k1">
        <Flaky />
      </ErrorBoundary>,
    );
    expect(screen.getByText("Recovered content")).toBeVisible();
    spy.mockRestore();
  });
});
