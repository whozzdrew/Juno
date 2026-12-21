import { ComingInPhase } from "@/components/ui/ComingInPhase";
import { AdvancedSection } from "@/features/settings/AdvancedSection";
import { AgentsSection } from "@/features/settings/AgentsSection";
import { BrowserSection } from "@/features/settings/BrowserSection";
import { ComputerControlSection } from "@/features/settings/ComputerControlSection";
import { McpSection, SkillsSection } from "@/features/settings/EcosystemSections";
import {
  AppearanceSection,
  GeneralSection,
} from "@/features/settings/GeneralAppearanceSections";
import { KeyboardShortcutsSection } from "@/features/settings/KeyboardShortcutsSection";
import { MemorySettingsSection } from "@/features/settings/MemorySettingsSection";
import { ModelsSection } from "@/features/settings/ModelsSection";
import { NotificationsSection } from "@/features/settings/NotificationsSection";
import { PrivacySection } from "@/features/settings/PrivacySection";
import { ProvidersSection } from "@/features/settings/ProvidersSection";
import { SecuritySection } from "@/features/settings/SecuritySection";
import { StorageSection } from "@/features/settings/StorageSection";
import { VoiceSection } from "@/features/settings/VoiceSection";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/appStore";
import { SETTINGS_SECTIONS } from "@/types/nav";

export function SettingsView() {
  const activeSection = useAppStore((s) => s.activeSettingsSection);
  const setActiveSection = useAppStore((s) => s.setActiveSettingsSection);

  const meta =
    SETTINGS_SECTIONS.find((s) => s.id === activeSection) ?? SETTINGS_SECTIONS[0];

  const renderContent = () => {
    if (!meta) return null;
    if (!meta.built) {
      return (
        <ComingInPhase
          compact
          phase={meta.phase}
          title={meta.label}
          summary={meta.summary}
          plannedCapabilities={meta.plannedCapabilities ?? []}
        />
      );
    }

    switch (meta.id) {
      case "general":
        return <GeneralSection />;
      case "appearance":
        return <AppearanceSection />;
      case "ai_providers":
        return <ProvidersSection />;
      case "models":
        return <ModelsSection />;
      case "voice":
        return <VoiceSection />;
      case "agents":
        return <AgentsSection />;
      case "computer_control":
        return <ComputerControlSection />;
      case "browser":
        return <BrowserSection />;
      case "mcp":
        return <McpSection />;
      case "skills":
        return <SkillsSection />;
      case "memory":
        return <MemorySettingsSection />;
      case "notifications":
        return <NotificationsSection />;
      case "privacy":
        return <PrivacySection />;
      case "security":
        return <SecuritySection />;
      case "keyboard_shortcuts":
        return <KeyboardShortcutsSection />;
      case "storage":
        return <StorageSection />;
      case "advanced":
        return <AdvancedSection />;
      default:
        return null;
    }
  };

  return (
    <div className="mx-auto flex h-full max-w-5xl flex-col md:flex-row">
      <nav
        aria-label="Settings sections"
        className="surface-scroll shrink-0 border-b border-[var(--border-subtle)] p-3 md:w-[220px] md:border-b-0 md:border-r"
      >
        <p className="px-2.5 pb-2 text-[10px] font-medium uppercase tracking-[0.09em] text-[var(--text-muted)]">
          All 17 Sections
        </p>
        <ul className="flex flex-row gap-1 overflow-x-auto md:flex-col md:gap-0.5">
          {SETTINGS_SECTIONS.map((sec) => {
            const active = sec.id === activeSection;
            return (
              <li key={sec.id} className="shrink-0">
                <button
                  type="button"
                  onClick={() => setActiveSection(sec.id)}
                  aria-current={active ? "page" : undefined}
                  className={cn(
                    "flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs transition-colors",
                    active
                      ? "bg-[var(--bg-elevated)] font-medium text-[var(--text-primary)]"
                      : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]",
                  )}
                >
                  <span className="truncate">{sec.label}</span>
                  {!sec.built && (
                    <span className="font-mono text-[10px] text-[var(--text-muted)]">
                      P{sec.phase}
                    </span>
                  )}
                </button>
              </li>
            );
          })}
        </ul>
      </nav>

      <div className="surface-scroll flex-1 p-6">{renderContent()}</div>
    </div>
  );
}
