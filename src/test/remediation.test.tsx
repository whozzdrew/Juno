import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import App from "@/App";
import { ipc } from "@/lib/ipc";
import {
  formatShortcutDisplay,
  normalizeShortcut,
  parseShortcut,
} from "@/lib/shortcuts";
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

describe("M1 Iteration 2 remediation regressions", () => {
  beforeEach(() => {
    resetStore();
    document.documentElement.classList.remove("dark", "light");
    document.documentElement.classList.add("dark");
    vi.restoreAllMocks();
  });

  it("parses, normalizes, detects canonical collisions, and formats shortcuts", () => {
    expect(parseShortcut("Mod+K")).toMatchObject({ mod: true, shift: false, key: "k" });
    expect(parseShortcut("Mod+Shift+F")).toMatchObject({ mod: true, shift: true, key: "f" });
    expect(parseShortcut("Mod+,")).toMatchObject({ mod: true, key: "," });
    expect(parseShortcut("Mod++")).toMatchObject({ mod: true, key: "+" });
    expect(parseShortcut("")).toBeNull();
    expect(parseShortcut("Mod+")).toBeNull();
    expect(parseShortcut("Mod+Shift")).toBeNull();
    expect(normalizeShortcut("Shift+Mod+F")).toBe(normalizeShortcut("Mod+Shift+F"));
    expect(formatShortcutDisplay("Mod+Shift+F")).toBe("⇧⌘F");
    expect(formatShortcutDisplay("Mod+P")).toBe("⌘P");
  });

  it("dispatches remapped command_launcher shortcut live and stops firing the old binding", async () => {
    vi.spyOn(ipc, "saveSettings").mockImplementation(async (s) => s);
    vi.spyOn(ipc, "getShellOverview").mockRejectedValue({
      code: "NotInDesktopRuntime",
      message: "preview",
      category: "platform",
      recoverable: false,
    });

    render(<App />);
    const nav = screen.getByRole("navigation", { name: /primary navigation/i });
    fireEvent.click(within(nav).getByRole("button", { name: /^Settings/i }));
    const settingsNav = await screen.findByRole("navigation", { name: /settings sections/i });
    fireEvent.click(within(settingsNav).getByRole("button", { name: /^Keyboard Shortcuts/i }));

    const launcherInput = await screen.findByLabelText("Shortcut for command_launcher");
    fireEvent.change(launcherInput, { target: { value: "Mod+P" } });
    fireEvent.click(screen.getByRole("button", { name: /save shortcuts/i }));

    await waitFor(() => {
      expect(screen.getByText(/Saved and applied in-app keymap/i)).toBeVisible();
    });

    // TopBar hint updates live to ⌘P.
    expect(screen.getByRole("button", { name: "Command Launcher" })).toHaveTextContent("⌘P");

    // Old Mod+K must NOT open Command Launcher.
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(screen.queryByRole("dialog", { name: /command launcher/i })).not.toBeInTheDocument();

    // New Mod+P MUST open Command Launcher.
    fireEvent.keyDown(window, { key: "p", metaKey: true });
    expect(await screen.findByRole("dialog", { name: /command launcher/i })).toBeVisible();
  });

  it("reverts non-theme settings on NotInDesktopRuntime while preserving local theme preview", async () => {
    render(<App />);
    const nav = screen.getByRole("navigation", { name: /primary navigation/i });
    fireEvent.click(within(nav).getByRole("button", { name: /^Settings/i }));
    const settingsNav = await screen.findByRole("navigation", { name: /settings sections/i });

    // Try saving display name outside Tauri.
    const nameInput = await screen.findByLabelText("Display name");
    fireEvent.change(nameInput, { target: { value: "Alice" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(useAppStore.getState().settings.general.display_name).toBe("You");
    });

    // Try toggling hide_to_tray_on_close outside Tauri.
    const hideSwitch = screen.getByRole("switch", { name: /hide to menu bar on close/i });
    fireEvent.click(hideSwitch);
    await waitFor(() => {
      expect(useAppStore.getState().settings.general.hide_to_tray_on_close).toBe(true);
    });

    // Theme preview updates locally even outside Tauri.
    fireEvent.click(within(settingsNav).getByRole("button", { name: /^Appearance/i }));
    fireEvent.click(await screen.findByRole("button", { name: /Light Warm alabaster/i }));
    await waitFor(() => {
      expect(useAppStore.getState().settings.appearance.theme).toBe("light");
      expect(document.documentElement.classList.contains("light")).toBe(true);
    });

    // Home greeting must NOT show Alice.
    fireEvent.click(within(nav).getByRole("button", { name: /^Home/i }));
    await waitFor(() => {
      expect(screen.queryByText(/Alice/)).not.toBeInTheDocument();
    });
  });

  it("renders em-dash KPIs across Home, Analytics, RightPanel, and StatusBar when disconnected", async () => {
    render(<App />);

    expect(await screen.findByText("Browser preview")).toBeVisible();
    expect(screen.queryByText("Read from SQLite")).not.toBeInTheDocument();
    expect(screen.getByText("— active jobs")).toBeVisible();
    expect(screen.getByText("— pending approvals")).toBeVisible();
    expect(screen.getByText("— providers")).toBeVisible();
    expect(screen.getAllByText("—").length).toBeGreaterThanOrEqual(6);

    act(() => {
      useAppStore.setState((s) => ({
        settings: {
          ...s.settings,
          appearance: { ...s.settings.appearance, right_panel_open: true },
        },
      }));
    });
    expect(await screen.findByText("Waiting for desktop backend connection.")).toBeVisible();

    const nav = screen.getByRole("navigation", { name: /primary navigation/i });
    fireEvent.click(within(nav).getByRole("button", { name: /^Analytics/i }));
    expect(await screen.findByRole("alert")).toBeVisible();
    expect(screen.queryByText("$0.0000")).not.toBeInTheDocument();
  });

  it("exposes ARIA labels on collapsed sidebar, listbox role=none, range aria-pressed, and NotificationDrawer focus trap", async () => {
    render(<App />);
    const nav = screen.getByRole("navigation", { name: /primary navigation/i });

    // Collapse sidebar directly via store to verify collapsed accessible names.
    act(() => {
      useAppStore.setState((s) => ({
        settings: {
          ...s.settings,
          appearance: { ...s.settings.appearance, sidebar_collapsed: true },
        },
      }));
    });
    await waitFor(() => {
      expect(within(nav).getByRole("button", { name: "Agents" })).toBeVisible();
      expect(within(nav).getByRole("button", { name: "Skills & MCP (Phase 8)" })).toBeVisible();
    });

    // Command Launcher combobox ARIA wiring and li role=none.
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    const launcher = await screen.findByRole("dialog", { name: /command launcher/i });
    const launcherInput = within(launcher).getByRole("combobox", { name: "Search commands" });
    expect(launcherInput).toBeVisible();
    expect(launcherInput).toHaveAttribute("aria-controls", "cmd-launcher-listbox");
    expect(launcherInput).toHaveAttribute("aria-activedescendant", "cmd-launcher-option-0");
    const listItems = within(launcher).getAllByRole("none");
    expect(listItems.length).toBeGreaterThan(0);
    fireEvent.keyDown(window, { key: "Escape" });

    // NotificationDrawer moves focus inside and restores trigger focus on close.
    const bellBtn = screen.getByRole("button", { name: "Notification Center" });
    bellBtn.focus();
    fireEvent.click(bellBtn);
    const drawer = await screen.findByRole("dialog", { name: /notification center/i });
    await waitFor(() => {
      expect(drawer.contains(document.activeElement)).toBe(true);
    });
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(document.activeElement).toBe(bellBtn);
    });

    // Analytics range buttons expose aria-pressed.
    fireEvent.click(within(nav).getByRole("button", { name: "Analytics" }));
    expect(await screen.findByRole("button", { name: "All time" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  it("renders honest read-only Privacy rows and gated Notifications quiet hours", async () => {
    render(<App />);
    const nav = screen.getByRole("navigation", { name: /primary navigation/i });
    fireEvent.click(within(nav).getByRole("button", { name: /^Settings/i }));
    const settingsNav = await screen.findByRole("navigation", { name: /settings sections/i });

    fireEvent.click(within(settingsNav).getByRole("button", { name: /^Privacy/i }));
    expect(await screen.findByText("Always on")).toBeVisible();
    const main = screen.getByRole("main");
    // Phase 2: Local-only mode and diagnostic export toggle are both live switches.
    expect(within(main).getAllByRole("switch")).toHaveLength(2);

    fireEvent.click(within(settingsNav).getByRole("button", { name: /^Notifications/i }));
    expect(await screen.findByText(/NSUserNotificationCenter/i)).toBeVisible();
    expect(screen.getByLabelText("Start")).toBeDisabled();
    expect(screen.getByLabelText("End")).toBeDisabled();
  });

  it("serializes concurrent settings saves and drops stale operational refreshes", async () => {
    const order: string[] = [];
    let releaseFirst!: () => void;
    const firstDone = new Promise<void>((resolve) => {
      releaseFirst = resolve;
    });

    vi.spyOn(ipc, "saveSettings").mockImplementation(async (s) => {
      order.push(`start:${s.general.display_name}`);
      if (s.general.display_name === "First") {
        await firstDone;
      }
      order.push(`end:${s.general.display_name}`);
      return s;
    });
    vi.spyOn(ipc, "getShellOverview").mockRejectedValue({
      code: "NotInDesktopRuntime",
      message: "preview",
      category: "platform",
      recoverable: false,
    });

    const base = useAppStore.getState().settings;
    const p1 = useAppStore.getState().updateSettings({
      ...base,
      general: { ...base.general, display_name: "First" },
    });
    const p2 = useAppStore.getState().updateSettings({
      ...base,
      general: { ...base.general, display_name: "Second" },
    });

    await waitFor(() => {
      expect(order).toEqual(["start:First"]);
    });
    releaseFirst();
    await Promise.all([p1, p2]);

    expect(order).toEqual(["start:First", "end:First", "start:Second", "end:Second"]);
    expect(useAppStore.getState().settings.general.display_name).toBe("Second");

    // Verify stale refreshOperationalState response does not overwrite newer state.
    let resolveSlow!: (v: Awaited<ReturnType<typeof ipc.getShellOverview>>) => void;
    const slowOverview = new Promise<Awaited<ReturnType<typeof ipc.getShellOverview>>>((r) => {
      resolveSlow = r;
    });
    const overviewSpy = vi.spyOn(ipc, "getShellOverview");
    overviewSpy.mockImplementationOnce(() => slowOverview);
    vi.spyOn(ipc, "listNotifications").mockResolvedValue([]);
    vi.spyOn(ipc, "listApprovals").mockResolvedValue([]);
    vi.spyOn(ipc, "listJobs").mockResolvedValue([]);

    const r1 = useAppStore.getState().refreshOperationalState();

    overviewSpy.mockResolvedValueOnce({
      display_name: "Fresh",
      pending_approvals: 7,
      unread_notifications: 3,
      active_jobs: 1,
      audit_entries: 4,
      providers_configured: 0,
      memory_items_count: 0,
      projects_count: 0,
      db_status: {
        path: "/tmp/juno.db",
        schema_version: 2,
        journal_mode: "wal",
        foreign_keys: true,
        integrity_ok: true,
        size_bytes: 4096,
      },
      keychain_available: true,
      keychain_backend: "macos_keychain",
    });
    const r2 = useAppStore.getState().refreshOperationalState();
    await r2;

    resolveSlow({
      display_name: "Stale",
      pending_approvals: 0,
      unread_notifications: 0,
      active_jobs: 0,
      audit_entries: 0,
      providers_configured: 0,
      memory_items_count: 0,
      projects_count: 0,
      db_status: {
        path: "/tmp/juno.db",
        schema_version: 2,
        journal_mode: "wal",
        foreign_keys: true,
        integrity_ok: true,
        size_bytes: 4096,
      },
      keychain_available: true,
      keychain_backend: "macos_keychain",
    });
    await r1;

    expect(useAppStore.getState().overview?.display_name).toBe("Fresh");
    expect(useAppStore.getState().overview?.pending_approvals).toBe(7);
  });

  it("keeps focus in Global Search when launched from Command Launcher and announces alert counts", async () => {
    act(() => {
      useAppStore.setState({
        overview: {
          display_name: "You",
          pending_approvals: 12,
          unread_notifications: 2,
          active_jobs: 0,
          audit_entries: 0,
          providers_configured: 0,
          memory_items_count: 0,
          projects_count: 0,
          db_status: {
            path: "/tmp/juno.db",
            schema_version: 2,
            journal_mode: "wal",
            foreign_keys: true,
            integrity_ok: true,
            size_bytes: 4096,
          },
          keychain_available: false,
          keychain_backend: "unavailable",
        },
        approvals: [],
        settings: {
          ...useAppStore.getState().settings,
          appearance: {
            ...useAppStore.getState().settings.appearance,
            right_panel_open: true,
          },
        },
      });
    });

    render(<App />);
    expect(
      screen.getByRole("button", { name: "Notification Center (14 unread or pending)" }),
    ).toBeVisible();
    const inspector = screen.getByRole("complementary", { name: "Contextual inspector" });
    expect(within(inspector).getByText("12")).toBeVisible();

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    const launcher = await screen.findByRole("dialog", { name: /command launcher/i });
    fireEvent.click(within(launcher).getByRole("option", { name: /Open Global Search/i }));

    const searchDialog = await screen.findByRole("dialog", { name: /global search/i });
    const searchInput = within(searchDialog).getByRole("combobox", { name: "Search local index" });
    await waitFor(() => {
      expect(document.activeElement).toBe(searchInput);
    });
  });

  it("ignores empty intermediate time edits in Notifications quiet hours", async () => {
    const saveSpy = vi.spyOn(ipc, "saveSettings").mockImplementation(async (s) => s);
    act(() => {
      useAppStore.setState({
        activeNav: "settings",
        activeSettingsSection: "notifications",
        settings: {
          ...useAppStore.getState().settings,
          notifications: {
            ...useAppStore.getState().settings.notifications,
            native_enabled: true,
            quiet_hours_enabled: true,
          },
        },
      });
    });

    render(<App />);
    const startInput = await screen.findByLabelText("Start");
    fireEvent.change(startInput, { target: { value: "" } });
    expect(saveSpy).not.toHaveBeenCalled();

    fireEvent.change(startInput, { target: { value: "23:15" } });
    await waitFor(() => {
      expect(saveSpy).toHaveBeenCalledWith(
        expect.objectContaining({
          notifications: expect.objectContaining({ quiet_hours_start: "23:15" }),
        }),
      );
    });
  });
});
