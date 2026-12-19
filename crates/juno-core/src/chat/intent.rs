use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
    Normal,
    SingleAgent,
    Swarm,
    Chain,
    WebResearch,
    BrowserAutomation,
    DesktopControl,
    CodeExecution,
    DocumentGeneration,
    ExternalApi,
    ScheduledAutomation,
}

impl ExecutionMode {
    pub const ALL: &'static [ExecutionMode] = &[
        Self::Normal,
        Self::SingleAgent,
        Self::Swarm,
        Self::Chain,
        Self::WebResearch,
        Self::BrowserAutomation,
        Self::DesktopControl,
        Self::CodeExecution,
        Self::DocumentGeneration,
        Self::ExternalApi,
        Self::ScheduledAutomation,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::SingleAgent => "single_agent",
            Self::Swarm => "swarm",
            Self::Chain => "chain",
            Self::WebResearch => "web_research",
            Self::BrowserAutomation => "browser_automation",
            Self::DesktopControl => "desktop_control",
            Self::CodeExecution => "code_execution",
            Self::DocumentGeneration => "document_generation",
            Self::ExternalApi => "external_api",
            Self::ScheduledAutomation => "scheduled_automation",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Direct Chat",
            Self::SingleAgent => "Single Agent",
            Self::Swarm => "Swarm",
            Self::Chain => "Chain",
            Self::WebResearch => "Web Research",
            Self::BrowserAutomation => "Browser Automation",
            Self::DesktopControl => "Desktop Control",
            Self::CodeExecution => "Code Execution",
            Self::DocumentGeneration => "Document Generation",
            Self::ExternalApi => "External API",
            Self::ScheduledAutomation => "Scheduled Automation",
        }
    }

    pub fn implemented_phase(self) -> u8 {
        match self {
            Self::Normal => 2,
            Self::SingleAgent => 4,
            Self::Swarm | Self::Chain => 5,
            Self::DesktopControl => 6,
            Self::BrowserAutomation => 7,
            Self::CodeExecution | Self::ExternalApi => 8,
            Self::WebResearch | Self::DocumentGeneration | Self::ScheduledAutomation => 9,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlashCommandMeta {
    pub command: String,
    pub description: String,
    pub phase: u8,
    pub active_now: bool,
    pub target_nav: Option<String>,
}

/// All 12 slash commands from docs/SPEC.md §4 — honestly gated by built phase.
pub fn slash_commands_catalog() -> Vec<SlashCommandMeta> {
    vec![
        SlashCommandMeta {
            command: "/models".to_owned(),
            description: "Open model router and provider configuration".to_owned(),
            phase: 2,
            active_now: true,
            target_nav: Some("settings:models".to_owned()),
        },
        SlashCommandMeta {
            command: "/plan".to_owned(),
            description: "Draft a structured step-by-step plan in chat".to_owned(),
            phase: 2,
            active_now: true,
            target_nav: None,
        },
        SlashCommandMeta {
            command: "/voice".to_owned(),
            description: "Open Voice & WhisperFlow pill (Phase 3)".to_owned(),
            phase: 3,
            active_now: false,
            target_nav: Some("settings:voice".to_owned()),
        },
        SlashCommandMeta {
            command: "/agents".to_owned(),
            description: "Open Agent Studio (Phase 4)".to_owned(),
            phase: 4,
            active_now: false,
            target_nav: Some("agents".to_owned()),
        },
        SlashCommandMeta {
            command: "/delegate".to_owned(),
            description: "Delegate a task to a specialized agent (Phase 4)".to_owned(),
            phase: 4,
            active_now: false,
            target_nav: Some("agents".to_owned()),
        },
        SlashCommandMeta {
            command: "/swarm".to_owned(),
            description: "Launch a multi-agent swarm (Phase 5)".to_owned(),
            phase: 5,
            active_now: false,
            target_nav: Some("swarms".to_owned()),
        },
        SlashCommandMeta {
            command: "/chain".to_owned(),
            description: "Open the visual chain builder (Phase 5)".to_owned(),
            phase: 5,
            active_now: false,
            target_nav: Some("chains".to_owned()),
        },
        SlashCommandMeta {
            command: "/computer".to_owned(),
            description: "Open Computer Control (Phase 6)".to_owned(),
            phase: 6,
            active_now: false,
            target_nav: Some("computer".to_owned()),
        },
        SlashCommandMeta {
            command: "/browser".to_owned(),
            description: "Open built-in Browser automation (Phase 7)".to_owned(),
            phase: 7,
            active_now: false,
            target_nav: Some("browser".to_owned()),
        },
        SlashCommandMeta {
            command: "/code".to_owned(),
            description: "Open sandboxed Developer Environment (Phase 8)".to_owned(),
            phase: 8,
            active_now: false,
            target_nav: Some("skills_mcp".to_owned()),
        },
        SlashCommandMeta {
            command: "/research".to_owned(),
            description: "Launch cited deep research (Phase 9)".to_owned(),
            phase: 9,
            active_now: false,
            target_nav: Some("research".to_owned()),
        },
        SlashCommandMeta {
            command: "/workflows".to_owned(),
            description: "Open Automation Studio (Phase 9)".to_owned(),
            phase: 9,
            active_now: false,
            target_nav: Some("workflows".to_owned()),
        },
    ]
}

/// Deterministic keyword-based intent classifier for all 11 §4 execution modes.
/// Never auto-runs unbuilt modes — returns the classification so the UI can show an honest chip.
pub fn detect_execution_mode(prompt: &str) -> ExecutionMode {
    let lower = prompt.to_ascii_lowercase();
    if lower.starts_with("/swarm")
        || lower.contains("three agents")
        || lower.contains("multiple agents")
        || lower.contains("ask agents to")
    {
        ExecutionMode::Swarm
    } else if lower.starts_with("/chain") || lower.contains("visual chain") {
        ExecutionMode::Chain
    } else if lower.starts_with("/computer")
        || lower.contains("control my screen")
        || lower.contains("click the button on")
        || lower.contains("move my mouse")
    {
        ExecutionMode::DesktopControl
    } else if lower.starts_with("/browser")
        || lower.contains("open my browser")
        || lower.contains("visit these websites")
    {
        ExecutionMode::BrowserAutomation
    } else if lower.starts_with("/research")
        || lower.contains("research the best")
        || lower.contains("compare prices")
        || lower.contains("cite sources")
    {
        ExecutionMode::WebResearch
    } else if lower.starts_with("/code")
        || lower.contains("run this script")
        || lower.contains("execute python")
    {
        ExecutionMode::CodeExecution
    } else if lower.contains("create a presentation")
        || lower.contains("generate a pdf")
        || lower.contains("spreadsheet")
        || lower.contains("docx")
        || lower.contains("pptx")
    {
        ExecutionMode::DocumentGeneration
    } else if lower.starts_with("/workflows")
        || lower.contains("every morning")
        || lower.contains("schedule a workflow")
    {
        ExecutionMode::ScheduledAutomation
    } else if lower.starts_with("/delegate") || lower.contains("delegate to") {
        ExecutionMode::SingleAgent
    } else if lower.contains("call webhook") || lower.contains("rest api endpoint") {
        ExecutionMode::ExternalApi
    } else {
        ExecutionMode::Normal
    }
}
