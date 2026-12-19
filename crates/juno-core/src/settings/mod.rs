use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
}

impl LogLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralSettings {
    pub display_name: String,
    pub launch_at_login: bool,
    pub hide_to_tray_on_close: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppearanceSettings {
    pub theme: ThemeMode,
    pub sidebar_collapsed: bool,
    pub right_panel_open: bool,
    pub compact_sidebar: bool,
    pub reduced_motion: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationSettings {
    pub in_app_enabled: bool,
    pub native_enabled: bool,
    pub sound_enabled: bool,
    pub quiet_hours_enabled: bool,
    pub quiet_hours_start: String,
    pub quiet_hours_end: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacySettings {
    pub local_only_mode: bool,
    pub redact_logs: bool,
    pub include_diagnostics_in_export: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvancedSettings {
    pub log_level: LogLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutSettings {
    pub bindings: BTreeMap<String, String>,
}

/// Complete non-secret typed settings stored in SQLite `settings`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub general: GeneralSettings,
    pub appearance: AppearanceSettings,
    pub notifications: NotificationSettings,
    pub privacy: PrivacySettings,
    pub shortcuts: ShortcutSettings,
    pub advanced: AdvancedSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        let mut bindings = BTreeMap::new();
        bindings.insert("command_launcher".to_owned(), "Mod+K".to_owned());
        bindings.insert("global_search".to_owned(), "Mod+Shift+F".to_owned());
        bindings.insert("open_settings".to_owned(), "Mod+,".to_owned());
        bindings.insert("nav_home".to_owned(), "Mod+1".to_owned());
        bindings.insert("nav_chat".to_owned(), "Mod+2".to_owned());
        bindings.insert("nav_agents".to_owned(), "Mod+3".to_owned());
        bindings.insert("nav_swarms".to_owned(), "Mod+4".to_owned());
        bindings.insert("nav_chains".to_owned(), "Mod+5".to_owned());
        bindings.insert("nav_workflows".to_owned(), "Mod+6".to_owned());
        bindings.insert("nav_computer".to_owned(), "Mod+7".to_owned());
        bindings.insert("nav_browser".to_owned(), "Mod+8".to_owned());
        bindings.insert("nav_analytics".to_owned(), "Mod+9".to_owned());
        bindings.insert("toggle_sidebar".to_owned(), "Mod+B".to_owned());

        Self {
            general: GeneralSettings {
                display_name: "You".to_owned(),
                launch_at_login: false,
                hide_to_tray_on_close: true,
            },
            appearance: AppearanceSettings {
                theme: ThemeMode::Dark,
                sidebar_collapsed: false,
                right_panel_open: false,
                compact_sidebar: false,
                reduced_motion: false,
            },
            notifications: NotificationSettings {
                in_app_enabled: true,
                native_enabled: true,
                sound_enabled: false,
                quiet_hours_enabled: false,
                quiet_hours_start: "22:00".to_owned(),
                quiet_hours_end: "08:00".to_owned(),
            },
            privacy: PrivacySettings {
                local_only_mode: true,
                redact_logs: true,
                include_diagnostics_in_export: true,
            },
            shortcuts: ShortcutSettings { bindings },
            advanced: AdvancedSettings {
                log_level: LogLevel::Info,
            },
        }
    }
}

impl AppSettings {
    pub fn validate(&self) -> AppResult<()> {
        let name = self.general.display_name.trim();
        let char_count = name.chars().count();
        if char_count == 0 || char_count > 64 {
            return Err(AppError::validation(
                "Display name must be between 1 and 64 characters",
            ));
        }
        if !self.privacy.redact_logs {
            return Err(AppError::validation(
                "Secret redaction is always enforced and cannot be disabled",
            ));
        }
        validate_hhmm(&self.notifications.quiet_hours_start)?;
        validate_hhmm(&self.notifications.quiet_hours_end)?;

        // Detect invalid syntax and canonical duplicate in-app shortcut bindings.
        let mut seen = std::collections::HashMap::<String, String>::new();
        for (action, chord) in &self.shortcuts.bindings {
            let trimmed = chord.trim();
            if trimmed.is_empty() {
                continue;
            }
            let normalized = normalize_shortcut(trimmed).ok_or_else(|| {
                AppError::validation(format!(
                    "Invalid shortcut syntax '{trimmed}' for '{action}'"
                ))
            })?;
            if let Some(existing_action) = seen.insert(normalized, action.clone()) {
                return Err(AppError::validation(format!(
                    "Shortcut '{trimmed}' conflicts between '{existing_action}' and '{action}'"
                )));
            }
        }
        Ok(())
    }
}

fn normalize_shortcut(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let ends_with_plus = trimmed.ends_with("++") || trimmed == "+";
    let body = if trimmed == "+" {
        ""
    } else if let Some(stripped) = trimmed.strip_suffix("++") {
        stripped
    } else {
        trimmed
    };

    let mut mod_k = false;
    let mut meta_k = false;
    let mut ctrl_k = false;
    let mut alt_k = false;
    let mut shift_k = false;
    let mut key: Option<String> = if ends_with_plus {
        Some("+".to_owned())
    } else {
        None
    };

    if !body.is_empty() {
        for part in body.split('+') {
            let token = part.trim().to_ascii_lowercase();
            if token.is_empty() {
                return None;
            }
            match token.as_str() {
                "mod" => {
                    if mod_k {
                        return None;
                    }
                    mod_k = true;
                }
                "cmd" | "meta" | "command" => {
                    if meta_k {
                        return None;
                    }
                    meta_k = true;
                }
                "ctrl" | "control" => {
                    if ctrl_k {
                        return None;
                    }
                    ctrl_k = true;
                }
                "alt" | "option" | "opt" => {
                    if alt_k {
                        return None;
                    }
                    alt_k = true;
                }
                "shift" => {
                    if shift_k {
                        return None;
                    }
                    shift_k = true;
                }
                other => {
                    if key.is_some() {
                        return None;
                    }
                    let mapped = match other {
                        "plus" => "+",
                        "space" => " ",
                        "comma" => ",",
                        _ => other,
                    };
                    key = Some(mapped.to_owned());
                }
            }
        }
    }

    let final_key = key?;
    let mut parts = Vec::new();
    if mod_k {
        parts.push("mod");
    }
    if ctrl_k {
        parts.push("ctrl");
    }
    if meta_k {
        parts.push("meta");
    }
    if alt_k {
        parts.push("alt");
    }
    if shift_k {
        parts.push("shift");
    }
    parts.push(&final_key);
    Some(parts.join("+"))
}

fn validate_hhmm(value: &str) -> AppResult<()> {
    let parts: Vec<&str> = value.split(':').collect();
    if parts.len() != 2
        || parts[0].len() != 2
        || parts[1].len() != 2
        || !parts[0].bytes().all(|b| b.is_ascii_digit())
        || !parts[1].bytes().all(|b| b.is_ascii_digit())
    {
        return Err(AppError::validation(format!(
            "Invalid time '{value}', expected HH:MM"
        )));
    }
    let h: u32 = parts[0]
        .parse()
        .map_err(|_| AppError::validation(format!("Invalid hour in '{value}'")))?;
    let m: u32 = parts[1]
        .parse()
        .map_err(|_| AppError::validation(format!("Invalid minute in '{value}'")))?;
    if h >= 24 || m >= 60 {
        return Err(AppError::validation(format!(
            "Time out of range: '{value}'"
        )));
    }
    Ok(())
}

const SETTINGS_KEYS: &[&str] = &[
    "general",
    "appearance",
    "notifications",
    "privacy",
    "shortcuts",
    "advanced",
];

fn parse_section<T: for<'de> Deserialize<'de>>(key: &str, json: &str) -> Option<T> {
    match serde_json::from_str::<T>(json) {
        Ok(val) => Some(val),
        Err(err) => {
            tracing::warn!(
                section = %key,
                error = %err,
                "Corrupt settings JSON in SQLite; using defaults for this section"
            );
            None
        }
    }
}

#[derive(Clone)]
pub struct SettingsService {
    db: Database,
    events: Arc<dyn EventBus>,
}

impl SettingsService {
    pub fn new(db: Database, events: Arc<dyn EventBus>) -> Self {
        Self { db, events }
    }

    pub fn load(&self) -> AppResult<AppSettings> {
        let mut settings = AppSettings::default();
        let conn = self.db.lock()?;
        for key in SETTINGS_KEYS {
            let raw: Option<String> = conn
                .query_row(
                    "SELECT value_json FROM settings WHERE key = ?1",
                    params![key],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(json) = raw {
                match *key {
                    "general" => {
                        if let Some(v) = parse_section(key, &json) {
                            settings.general = v;
                        }
                    }
                    "appearance" => {
                        if let Some(v) = parse_section(key, &json) {
                            settings.appearance = v;
                        }
                    }
                    "notifications" => {
                        if let Some(v) = parse_section(key, &json) {
                            settings.notifications = v;
                        }
                    }
                    "privacy" => {
                        if let Some(v) = parse_section(key, &json) {
                            settings.privacy = v;
                        }
                    }
                    "shortcuts" => {
                        if let Some(v) = parse_section(key, &json) {
                            settings.shortcuts = v;
                        }
                    }
                    "advanced" => {
                        if let Some(v) = parse_section(key, &json) {
                            settings.advanced = v;
                        }
                    }
                    _ => {}
                }
            }
        }
        // Always-on security invariant: even a hand-edited DB row cannot report redaction disabled.
        settings.privacy.redact_logs = true;
        Ok(settings)
    }

    pub fn save(&self, settings: &AppSettings) -> AppResult<AppSettings> {
        settings.validate()?;
        let now = Utc::now().to_rfc3339();
        let mut conn = self.db.lock()?;
        let tx = conn.transaction()?;

        let entries = [
            ("general", serde_json::to_string(&settings.general)?),
            ("appearance", serde_json::to_string(&settings.appearance)?),
            (
                "notifications",
                serde_json::to_string(&settings.notifications)?,
            ),
            ("privacy", serde_json::to_string(&settings.privacy)?),
            ("shortcuts", serde_json::to_string(&settings.shortcuts)?),
            ("advanced", serde_json::to_string(&settings.advanced)?),
        ];

        for (key, value_json) in entries {
            tx.execute(
                "INSERT INTO settings (key, value_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
                params![key, value_json, now],
            )?;
        }
        tx.commit()?;
        drop(conn);

        self.events.publish(DomainEvent::SettingsUpdated {
            changed_keys: SETTINGS_KEYS.iter().map(|s| (*s).to_owned()).collect(),
        });
        Ok(settings.clone())
    }

    pub fn reset_defaults(&self) -> AppResult<AppSettings> {
        let defaults = AppSettings::default();
        self.save(&defaults)
    }

    /// Exports non-secret settings as formatted JSON.
    pub fn export_json(&self) -> AppResult<String> {
        let settings = self.load()?;
        let wrapper = serde_json::json!({
            "schema": "juno.settings.v1",
            "exported_at": Utc::now().to_rfc3339(),
            "contains_secrets": false,
            "settings": settings,
        });
        Ok(serde_json::to_string_pretty(&wrapper)?)
    }
}
