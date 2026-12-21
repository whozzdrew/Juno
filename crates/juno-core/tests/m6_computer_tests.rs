use std::sync::Arc;

use juno_core::{
    CoreConfig, JunoCore,
    computer::{ComputerActionInput, ComputerSettings},
    credentials::InMemorySecretStore,
    permissions::{PermissionDomain, RuleDecision},
};
use tempfile::TempDir;

fn new_core() -> (TempDir, JunoCore) {
    let dir = TempDir::new().expect("tempdir");
    let cfg = CoreConfig {
        app_data_dir: dir.path().to_path_buf(),
        db_filename: "juno.db".to_owned(),
    };
    let core = JunoCore::boot(cfg, Arc::new(InMemorySecretStore::new())).expect("boot core");
    (dir, core)
}

#[test]
fn computer_settings_session_takeover_approval_gate_and_domain_isolation() {
    let (_dir, core) = new_core();

    // Persist computer settings.
    let saved = core
        .computer
        .save_settings(&ComputerSettings {
            ai_cursor_enabled: true,
            verify_actions_with_screenshot: false,
            max_action_retries: 3,
            ..ComputerSettings::default()
        })
        .expect("save settings");
    assert_eq!(saved.max_action_retries, 3);
    assert!(
        !core
            .computer
            .load_settings()
            .expect("load")
            .verify_actions_with_screenshot
    );

    // Granting Browser domain does NOT grant Computer domain (strict isolation).
    core.permissions
        .set_global_domain_decision(PermissionDomain::Browser, RuleDecision::Allow, None)
        .expect("allow browser");
    core.permissions
        .set_global_domain_decision(PermissionDomain::Computer, RuleDecision::Deny, None)
        .expect("deny computer");
    assert!(
        core.computer
            .start_session("Should be blocked", None, None, None)
            .is_err()
    );

    // Allow Computer session (Ask policy permits session creation, gates mutating input via ApprovalQueue).
    core.permissions
        .set_global_domain_decision(PermissionDomain::Computer, RuleDecision::Ask, None)
        .expect("ask computer");
    let sess = core
        .computer
        .start_session("Inspect Finder", Some("1".into()), None, None)
        .expect("start session");
    assert_eq!(sess.status, "active");
    assert!(core.computer.is_session_runnable(&sess.id).unwrap());

    // Mutating click requires approval under Ask policy.
    let click = ComputerActionInput {
        session_id: sess.id.clone(),
        action_type: "click".into(),
        target_app: Some("Finder".into()),
        target_label: Some("Open Folder".into()),
        x: Some(120.0),
        y: Some(240.0),
        x2: None,
        y2: None,
        text: Some("sk-secret-token-should-be-redacted-1234567890".into()),
        hotkey: None,
        sensitive: None,
    };
    let approval_id = core
        .computer
        .require_approval_if_needed(&click)
        .expect("check approval");
    assert!(approval_id.is_some());

    // Recorded action redacts secret text.
    let rec = core
        .computer
        .record_action(
            &click,
            "waiting_approval",
            "skipped",
            None,
            approval_id,
            None,
            12,
        )
        .expect("record action");
    let payload_str = rec.payload_redacted_json.to_string();
    assert!(!payload_str.contains("sk-secret-token-should-be-redacted"));

    // Pause -> not runnable; Resume -> runnable; Panic takeover -> stopped immediately.
    core.computer
        .update_session_status(&sess.id, "paused", None)
        .expect("pause");
    assert!(!core.computer.is_session_runnable(&sess.id).unwrap());
    core.computer
        .update_session_status(&sess.id, "active", None)
        .expect("resume");
    assert!(core.computer.is_session_runnable(&sess.id).unwrap());

    let stopped = core.computer.panic_stop_all().expect("panic stop");
    assert_eq!(stopped, 1);
    assert!(!core.computer.is_session_runnable(&sess.id).unwrap());
}
