import { useMemo, useRef, useState } from "react";
import { ArrowRight, Search } from "lucide-react";
import { useDialogFocus } from "@/hooks/useDialogFocus";
import { formatShortcutDisplay } from "@/lib/shortcuts";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/appStore";
import { NAV_ITEMS, SETTINGS_SECTIONS } from "@/types/nav";

interface LauncherCommand {
  id: string;
  label: string;
  category: string;
  hint?: string;
  run: () => void;
}

export function CommandLauncher() {
  const open = useAppStore((s) => s.commandLauncherOpen);
  if (!open) return null;
  return <CommandLauncherDialog />;
}

function CommandLauncherDialog() {
  const setOpen = useAppStore((s) => s.setCommandLauncherOpen);
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  const setActiveSettingsSection = useAppStore((s) => s.setActiveSettingsSection);
  const setGlobalSearchOpen = useAppStore((s) => s.setGlobalSearchOpen);
  const setNotificationsOpen = useAppStore((s) => s.setNotificationsOpen);
  const toggleSidebar = useAppStore((s) => s.toggleSidebar);
  const settings = useAppStore((s) => s.settings);
  const updateSettings = useAppStore((s) => s.updateSettings);

  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const dialogRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  useDialogFocus(dialogRef, inputRef);

  const commands = useMemo<LauncherCommand[]>(() => {
    const bindings = settings.shortcuts.bindings;
    const hintFor = (key: string) => formatShortcutDisplay(bindings[key] ?? "");

    const navCommands: LauncherCommand[] = NAV_ITEMS.map((item) => {
      const bindingKey = item.id === "settings" ? "open_settings" : `nav_${item.id}`;
      const hint = hintFor(bindingKey);
      return {
        id: `nav:${item.id}`,
        label: `Go to ${item.label}`,
        category: item.built ? "Navigation" : `Roadmap (Phase ${item.phase})`,
        ...(hint ? { hint } : {}),
        run: () => setActiveNav(item.id),
      };
    });

    const settingCommands: LauncherCommand[] = SETTINGS_SECTIONS.map((sec) => ({
      id: `settings:${sec.id}`,
      label: `Settings: ${sec.label}`,
      category: sec.built ? "Settings" : `Settings (Phase ${sec.phase})`,
      run: () => {
        setActiveSettingsSection(sec.id);
        setActiveNav("settings");
      },
    }));

    const searchHint = hintFor("global_search");
    const sidebarHint = hintFor("toggle_sidebar");

    const actions: LauncherCommand[] = [
      {
        id: "action:search",
        label: "Open Global Search (FTS5)",
        category: "Action",
        ...(searchHint ? { hint: searchHint } : {}),
        run: () => setGlobalSearchOpen(true),
      },
      {
        id: "action:notifications",
        label: "Open Notification Center",
        category: "Action",
        run: () => setNotificationsOpen(true),
      },
      {
        id: "action:toggle_sidebar",
        label: "Toggle Sidebar",
        category: "Action",
        ...(sidebarHint ? { hint: sidebarHint } : {}),
        run: () => void toggleSidebar(),
      },
      {
        id: "action:theme_dark",
        label: "Switch Theme to Dark",
        category: "Appearance",
        run: () =>
          void updateSettings({
            ...settings,
            appearance: { ...settings.appearance, theme: "dark" },
          }),
      },
      {
        id: "action:theme_light",
        label: "Switch Theme to Light",
        category: "Appearance",
        run: () =>
          void updateSettings({
            ...settings,
            appearance: { ...settings.appearance, theme: "light" },
          }),
      },
    ];

    return [...actions, ...navCommands, ...settingCommands];
  }, [
    setActiveNav,
    setActiveSettingsSection,
    setGlobalSearchOpen,
    setNotificationsOpen,
    settings,
    toggleSidebar,
    updateSettings,
  ]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return commands.slice(0, 18);
    return commands.filter(
      (cmd) =>
        cmd.label.toLowerCase().includes(q) ||
        cmd.category.toLowerCase().includes(q) ||
        (cmd.hint?.toLowerCase().includes(q) ?? false),
    );
  }, [commands, query]);

  const execute = (cmd: LauncherCommand) => {
    setOpen(false);
    cmd.run();
  };

  const optionDomId = (idx: number) => `cmd-launcher-option-${idx}`;
  const activeOption = filtered[selectedIndex];
  const activeDescendantId = activeOption ? optionDomId(selectedIndex) : undefined;

  return (
    <div
      ref={dialogRef}
      tabIndex={-1}
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/50 pt-[14vh] px-4"
      role="dialog"
      aria-modal="true"
      aria-label="Command Launcher"
      onClick={() => setOpen(false)}
    >
      <div
        className="w-full max-w-xl overflow-hidden rounded-2xl border border-[var(--border-strong)] bg-[var(--bg-surface)] shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-2.5 border-b border-[var(--border-subtle)] px-4 py-3">
          <Search className="h-4 w-4 text-[var(--text-muted)] shrink-0" />
          <input
            ref={inputRef}
            type="text"
            role="combobox"
            aria-expanded="true"
            aria-controls="cmd-launcher-listbox"
            aria-activedescendant={activeDescendantId}
            aria-label="Search commands"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSelectedIndex(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                e.preventDefault();
                setOpen(false);
              } else if (e.key === "ArrowDown") {
                e.preventDefault();
                setSelectedIndex((i) => {
                  const next = filtered.length ? (i + 1) % filtered.length : 0;
                  document.getElementById(optionDomId(next))?.scrollIntoView?.({ block: "nearest" });
                  return next;
                });
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setSelectedIndex((i) => {
                  const next = filtered.length ? (i - 1 + filtered.length) % filtered.length : 0;
                  document.getElementById(optionDomId(next))?.scrollIntoView?.({ block: "nearest" });
                  return next;
                });
              } else if (e.key === "Enter") {
                const chosen = filtered[selectedIndex];
                if (chosen) {
                  e.preventDefault();
                  execute(chosen);
                }
              }
            }}
            placeholder="Jump to a view, setting, or command…"
            className="w-full bg-transparent text-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
          />
          <kbd className="rounded border border-[var(--border-subtle)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-muted)]">
            Esc
          </kbd>
        </div>

        <div className="surface-scroll max-h-[340px] p-1.5">
          {filtered.length === 0 ? (
            <p className="px-4 py-10 text-center text-xs text-[var(--text-muted)]">
              No matching commands for “{query}”.
            </p>
          ) : (
            <ul id="cmd-launcher-listbox" role="listbox" aria-label="Commands">
              {filtered.map((cmd, idx) => {
                const active = idx === selectedIndex;
                return (
                  <li key={cmd.id} role="none">
                    <button
                      id={optionDomId(idx)}
                      type="button"
                      role="option"
                      aria-selected={active}
                      onMouseEnter={() => setSelectedIndex(idx)}
                      onClick={() => execute(cmd)}
                      className={cn(
                        "flex w-full items-center justify-between rounded-lg px-3 py-2 text-left text-xs transition-colors",
                        active
                          ? "bg-[var(--bg-elevated)] text-[var(--text-primary)]"
                          : "text-[var(--text-secondary)]",
                      )}
                    >
                      <span className="flex items-center gap-2 min-w-0">
                        <span className="truncate font-medium">{cmd.label}</span>
                        <span className="text-[10.5px] text-[var(--text-muted)] shrink-0">
                          {cmd.category}
                        </span>
                      </span>
                      <span className="flex items-center gap-2 shrink-0">
                        {cmd.hint && (
                          <kbd className="font-mono text-[10px] text-[var(--text-muted)]">
                            {cmd.hint}
                          </kbd>
                        )}
                        {active && <ArrowRight className="h-3.5 w-3.5 text-[var(--text-muted)]" />}
                      </span>
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </div>
      </div>
    </div>
  );
}
