use crate::state::AppState;
use chrono::Utc;
use juno_core::JunoCore;
use juno_core::db::BackupInfo;
use juno_core::error::AppError;
use juno_core::files::StorageStats;
use juno_core::platform::PlatformBridge;
use serde::Deserialize;
use std::io::Write;
use std::path::Path;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportKind {
    Settings,
    Diagnostics,
}

#[tauri::command]
pub async fn get_storage_stats(state: State<'_, AppState>) -> Result<StorageStats, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.files.storage_stats(core.db.path()))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_backup(state: State<'_, AppState>) -> Result<BackupInfo, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.db.backup_now())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_backups(state: State<'_, AppState>) -> Result<Vec<BackupInfo>, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.db.list_backups())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn vacuum_db(state: State<'_, AppState>) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.db.vacuum())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

/// Pure testable builder honoring `privacy.include_diagnostics_in_export`.
/// Skips collecting platform/overview/storage/audit diagnostics entirely when disabled.
pub(crate) fn build_diagnostics_export(
    core: &JunoCore,
    platform: &dyn PlatformBridge,
) -> Result<String, AppError> {
    let settings = core.settings.load()?;
    let payload = if !settings.privacy.include_diagnostics_in_export {
        serde_json::json!({
            "schema": "juno.diagnostics.v1",
            "exported_at": Utc::now().to_rfc3339(),
            "contains_secrets": false,
            "diagnostics_included": false,
            "diagnostics_omitted_reason": "privacy.include_diagnostics_in_export is disabled in Settings",
            "app_version": env!("CARGO_PKG_VERSION"),
            "settings": settings,
        })
    } else {
        let overview = core.shell_overview()?;
        let storage = core.files.storage_stats(core.db.path())?;
        let capabilities = platform.capabilities();
        let audit_check = core.audit.verify_chain()?;
        serde_json::json!({
            "schema": "juno.diagnostics.v1",
            "exported_at": Utc::now().to_rfc3339(),
            "contains_secrets": false,
            "diagnostics_included": true,
            "app_version": env!("CARGO_PKG_VERSION"),
            "platform": capabilities,
            "overview": overview,
            "storage": storage,
            "recovery": core.recovery,
            "audit_integrity": audit_check,
            "settings": settings,
        })
    };
    let raw = serde_json::to_string_pretty(&payload)?;
    Ok(core.redactor.redact(&raw))
}

/// Produces a sanitized full user data export JSON containing zero secrets.
#[tauri::command]
pub async fn export_all_user_data(state: State<'_, AppState>) -> Result<String, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.export_all_user_data_json())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

/// Wipes user-authored SQLite tables and managed files after verifying the exact confirmation phrase.
#[tauri::command]
pub async fn wipe_all_user_data(
    state: State<'_, AppState>,
    confirmation: String,
) -> Result<u64, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.wipe_all_user_data(&confirmation))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

/// Produces a sanitized diagnostics snapshot containing zero secrets.
#[tauri::command]
pub async fn export_diagnostics_json(state: State<'_, AppState>) -> Result<String, AppError> {
    let core = state.core.clone();
    let platform = state.platform.clone();
    tauri::async_runtime::spawn_blocking(move || build_diagnostics_export(&core, platform.as_ref()))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

/// Opens a native OS Save dialog and atomically writes the requested non-secret export JSON.
/// Returns `Ok(None)` if the user cancelled the save picker.
#[tauri::command]
pub async fn save_export_file(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: ExportKind,
) -> Result<Option<String>, AppError> {
    let core = state.core.clone();
    let platform = state.platform.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (title, default_name, content) = match kind {
            ExportKind::Settings => {
                let raw = core.settings.export_json()?;
                (
                    "Export Juno Settings",
                    "juno-settings.json",
                    core.redactor.redact(&raw),
                )
            }
            ExportKind::Diagnostics => (
                "Export Juno Diagnostics",
                "juno-diagnostics.json",
                build_diagnostics_export(&core, platform.as_ref())?,
            ),
        };

        let chosen = app
            .dialog()
            .file()
            .set_title(title)
            .set_file_name(default_name)
            .add_filter("JSON", &["json"])
            .blocking_save_file();

        let Some(file_path) = chosen else {
            return Ok(None);
        };
        let path = file_path
            .into_path()
            .map_err(|e| AppError::validation(format!("Invalid export destination: {e}")))?;
        write_file_atomic(&path, content.as_bytes())?;
        Ok(Some(path.to_string_lossy().into_owned()))
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

fn write_file_atomic(dest: &Path, bytes: &[u8]) -> Result<(), AppError> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

    let parent = dest
        .parent()
        .ok_or_else(|| AppError::validation("Export path must have a parent directory"))?;
    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| AppError::validation("Export path must include a file name"))?;

    struct Guard {
        path: std::path::PathBuf,
        armed: bool,
    }
    impl Drop for Guard {
        fn drop(&mut self) {
            if self.armed {
                let _ = std::fs::remove_file(&self.path);
            }
        }
    }

    let pid = std::process::id();
    let mut attempt = 0u32;
    let (tmp_path, mut file) = loop {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = Utc::now().timestamp_nanos_opt().unwrap_or(0);
        let candidate = parent.join(format!(".{file_name}.tmp_{pid}_{nanos}_{seq}"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(f) => break (candidate, f),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && attempt < 16 => {
                attempt += 1;
            }
            Err(e) => return Err(e.into()),
        }
    };

    let mut guard = Guard {
        path: tmp_path,
        armed: true,
    };
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&guard.path, dest)?;
    guard.armed = false;
    #[cfg(unix)]
    if let Ok(dir) = std::fs::File::open(parent) {
        let _ = dir.sync_all();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use juno_core::CoreConfig;
    use juno_core::credentials::{InMemorySecretStore, SecretStore};
    use juno_core::platform::PlatformCapabilities;
    use std::sync::Arc;

    struct TestPlatformBridge;

    impl PlatformBridge for TestPlatformBridge {
        fn capabilities(&self) -> PlatformCapabilities {
            PlatformCapabilities {
                os: std::env::consts::OS.to_owned(),
                arch: std::env::consts::ARCH.to_owned(),
                os_version: "test".to_owned(),
                is_macos: false,
                keychain_available: false,
                keychain_backend: "in_memory_test".to_owned(),
                capabilities: Vec::new(),
            }
        }

        fn check_keychain_available(&self) -> bool {
            false
        }
    }

    #[test]
    fn build_diagnostics_export_honors_privacy_toggle() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store: Arc<dyn SecretStore> = Arc::new(InMemorySecretStore::new());
        let core = JunoCore::boot(CoreConfig::new(dir.path()), store).expect("boot");
        let platform = TestPlatformBridge;

        // Default true -> includes all diagnostic sections.
        let full_raw = build_diagnostics_export(&core, &platform).expect("full export");
        let full: serde_json::Value = serde_json::from_str(&full_raw).expect("json");
        assert_eq!(full["diagnostics_included"], true);
        assert_eq!(full["contains_secrets"], false);
        for key in [
            "platform",
            "overview",
            "storage",
            "recovery",
            "audit_integrity",
            "settings",
        ] {
            assert!(full.get(key).is_some(), "missing key {key}");
        }

        // Disabled -> omits system diagnostics completely.
        let mut s = core.settings.load().expect("load");
        s.privacy.include_diagnostics_in_export = false;
        core.settings.save(&s).expect("save");

        let minimal_raw = build_diagnostics_export(&core, &platform).expect("minimal export");
        let minimal: serde_json::Value = serde_json::from_str(&minimal_raw).expect("json");
        assert_eq!(minimal["diagnostics_included"], false);
        assert_eq!(minimal["contains_secrets"], false);
        assert!(minimal.get("diagnostics_omitted_reason").is_some());
        assert!(minimal.get("settings").is_some());
        for key in [
            "platform",
            "overview",
            "storage",
            "recovery",
            "audit_integrity",
        ] {
            assert!(
                minimal.get(key).is_none(),
                "expected diagnostic key {key} to be omitted"
            );
        }
    }
}
