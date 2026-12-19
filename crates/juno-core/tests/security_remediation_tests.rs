use chrono::{Duration, NaiveTime, Utc};
use juno_core::analytics::{CostKind, RecordUsageEvent};
use juno_core::credentials::{
    InMemorySecretStore, SecretStore, UnavailableSecretStore, compute_last4, validate_user_key_ref,
};
use juno_core::db::Database;
use juno_core::error::ErrorCode;
use juno_core::events::DomainEvent;
use juno_core::files::FileService;
use juno_core::jobs::JobStatus;
use juno_core::notifications::{
    NewNotification, NotificationSeverity, evaluate_native_notification, is_within_quiet_hours,
};
use juno_core::permissions::{
    ApprovalCategory, ApprovalDecision, ApprovalStatus, AuditEntryInput, CreateApprovalRequest,
    NewPermissionRule, PermissionCheckRequest, PermissionDomain, PermissionOutcome, RuleDecision,
    RuleScope, ScopeType,
};
use juno_core::security::{ColumnCipher, SecretRedactor, frame_untrusted};
use juno_core::settings::NotificationSettings;
use juno_core::{CoreConfig, JunoCore};
use rusqlite::{Connection, params};
use secrecy::SecretString;
use std::sync::{Arc, Barrier};
use std::thread;
use tempfile::TempDir;

fn boot_temp_core() -> (TempDir, JunoCore) {
    let dir = TempDir::new().expect("tempdir");
    let store: Arc<dyn SecretStore> = Arc::new(InMemorySecretStore::new());
    let core = JunoCore::boot(CoreConfig::new(dir.path()), store).expect("boot JunoCore");
    (dir, core)
}

fn make_agent_approval(
    core: &JunoCore,
    agent_id: &str,
    resource: &str,
    action: &str,
) -> juno_core::permissions::ApprovalRequest {
    core.approvals
        .create(CreateApprovalRequest {
            category: ApprovalCategory::IrreversibleOps,
            actor_type: "agent".to_owned(),
            actor_id: Some(agent_id.to_owned()),
            run_id: Some("run_test".to_owned()),
            domain: PermissionDomain::Browser,
            action: action.to_owned(),
            resource: resource.to_owned(),
            payload_summary: serde_json::json!({ "url": resource, "action": action }),
            tainted: false,
            ttl_seconds: Some(300),
        })
        .expect("create approval")
}

// 1. Atomic ApproveAndCreateRule vs Deny barrier race (100 iterations).
#[test]
fn approval_approve_and_create_rule_vs_deny_barrier_race() {
    let (_dir, core) = boot_temp_core();
    for i in 0..100 {
        let resource = format!("https://race-{i}.example/op");
        let req = make_agent_approval(&core, "echo", &resource, "submit");
        let barrier = Arc::new(Barrier::new(2));

        let approvals_a = core.approvals.clone();
        let id_a = req.id.clone();
        let b_a = barrier.clone();
        let t_approve = thread::spawn(move || {
            b_a.wait();
            approvals_a.decide(&id_a, ApprovalDecision::ApproveAndCreateRule, None)
        });

        let approvals_d = core.approvals.clone();
        let id_d = req.id.clone();
        let b_d = barrier.clone();
        let t_deny = thread::spawn(move || {
            b_d.wait();
            approvals_d.decide(&id_d, ApprovalDecision::Deny, None)
        });

        let approve_res = t_approve.join().expect("approve thread");
        let deny_res = t_deny.join().expect("deny thread");
        assert_ne!(
            approve_res.is_ok(),
            deny_res.is_ok(),
            "attempt {i}: expected exactly one winner"
        );

        let after = core.approvals.get(&req.id).expect("get").expect("exists");
        let rules = core.permissions.list_rules(false).expect("rules");
        let matching_rules: Vec<_> = rules
            .iter()
            .filter(|r| r.resource_pattern == resource)
            .collect();
        let check = core.permissions.check(&PermissionCheckRequest {
            domain: "browser".to_owned(),
            project_id: None,
            agent_id: Some("echo".to_owned()),
            resource: resource.clone(),
            action: "submit".to_owned(),
            tainted: false,
        });

        if after.status == ApprovalStatus::Denied {
            assert_eq!(
                matching_rules.len(),
                0,
                "attempt {i}: leaked allow rule on Denied!"
            );
            assert!(!matches!(check, PermissionOutcome::Allow { .. }));
        } else {
            assert_eq!(after.status, ApprovalStatus::ApprovedRuleCreated);
            assert_eq!(matching_rules.len(), 1, "attempt {i}: expected 1 rule");
            assert!(matches!(check, PermissionOutcome::Allow { .. }));
        }
    }
}

// 2. 4x concurrent ApproveAndCreateRule creates at most 1 rule.
#[test]
fn approval_concurrent_four_approve_creates_at_most_one_rule() {
    let (_dir, core) = boot_temp_core();
    let resource = "https://dup.example/op";
    let req = make_agent_approval(&core, "echo", resource, "click");
    let barrier = Arc::new(Barrier::new(4));

    let handles: Vec<_> = (0..4)
        .map(|_| {
            let approvals = core.approvals.clone();
            let id = req.id.clone();
            let b = barrier.clone();
            thread::spawn(move || {
                b.wait();
                approvals.decide(&id, ApprovalDecision::ApproveAndCreateRule, None)
            })
        })
        .collect();

    let wins = handles
        .into_iter()
        .map(|h| h.join().expect("thread"))
        .filter(|r| r.is_ok())
        .count();
    assert_eq!(wins, 1);

    let rules = core.permissions.list_rules(false).expect("rules");
    let matching = rules
        .iter()
        .filter(|r| r.resource_pattern == resource)
        .count();
    assert_eq!(matching, 1);
}

// 3. Rule scoping prevents silent Global widening and rejects wildcard patterns.
#[test]
fn approval_rule_scope_no_silent_global_widening_and_rejects_wildcard() {
    let (_dir, core) = boot_temp_core();

    // (a) Agent request with no explicit scope scopes to Agent("echo").
    let agent_req = make_agent_approval(&core, "echo", "https://agent.example/read", "read");
    core.approvals
        .decide(&agent_req.id, ApprovalDecision::ApproveAndCreateRule, None)
        .expect("agent scoped rule");
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "browser".to_owned(),
            project_id: None,
            agent_id: Some("echo".to_owned()),
            resource: "https://agent.example/read".to_owned(),
            action: "read".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::Allow { .. }
    ));
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "browser".to_owned(),
            project_id: None,
            agent_id: Some("other_agent".to_owned()),
            resource: "https://agent.example/read".to_owned(),
            action: "read".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::RequireApproval { .. }
    ));

    // (b) Non-agent actor without explicit scope fails validation (zero rules created).
    let sys_req = core
        .approvals
        .create(CreateApprovalRequest {
            category: ApprovalCategory::SecurityChanges,
            actor_type: "system".to_owned(),
            actor_id: None,
            run_id: None,
            domain: PermissionDomain::Browser,
            action: "read".to_owned(),
            resource: "https://sys.example/op".to_owned(),
            payload_summary: serde_json::json!({}),
            tainted: false,
            ttl_seconds: Some(300),
        })
        .expect("sys req");
    let err = core
        .approvals
        .decide(&sys_req.id, ApprovalDecision::ApproveAndCreateRule, None)
        .expect_err("must reject implicit global widening");
    assert_eq!(err.code, ErrorCode::Validation);

    // (c) Explicit Project scope restricts rule to that project only.
    core.approvals
        .decide_with_scope(
            &sys_req.id,
            ApprovalDecision::ApproveAndCreateRule,
            None,
            Some(RuleScope::Project("p1".to_owned())),
        )
        .expect("project scoped rule");
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "browser".to_owned(),
            project_id: Some("p1".to_owned()),
            agent_id: None,
            resource: "https://sys.example/op".to_owned(),
            action: "read".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::Allow { .. }
    ));
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "browser".to_owned(),
            project_id: Some("p2".to_owned()),
            agent_id: None,
            resource: "https://sys.example/op".to_owned(),
            action: "read".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::RequireApproval { .. }
    ));

    // (d) Wildcard resource or action rejected.
    let wc_res = make_agent_approval(&core, "echo", "https://example.com/*", "read");
    assert_eq!(
        core.approvals
            .decide(&wc_res.id, ApprovalDecision::ApproveAndCreateRule, None)
            .expect_err("wildcard resource")
            .code,
        ErrorCode::Validation
    );
    let wc_act = make_agent_approval(&core, "echo", "https://example.com/item", "*");
    assert_eq!(
        core.approvals
            .decide(&wc_act.id, ApprovalDecision::ApproveAndCreateRule, None)
            .expect_err("wildcard action")
            .code,
        ErrorCode::Validation
    );
}

// 4. RFC3339 offsets, same-second Z, and corrupt expiry timestamps fail closed.
#[test]
fn approval_and_rule_rfc3339_expiry_offsets_and_invalid_fail_closed() {
    let (_dir, core) = boot_temp_core();
    let offset_past = (Utc::now() - Duration::seconds(60) + Duration::hours(2))
        .format("%Y-%m-%dT%H:%M:%S%.f+02:00")
        .to_string();
    let z_same_second = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();

    for (idx, exp) in [offset_past.as_str(), z_same_second.as_str(), "not-a-date"]
        .into_iter()
        .enumerate()
    {
        let req = make_agent_approval(&core, "echo", &format!("https://exp-{idx}.example"), "get");
        {
            let conn = core.db.lock().expect("lock");
            conn.execute(
                "UPDATE approval_requests SET expires_at = ?1 WHERE id = ?2",
                params![exp, req.id],
            )
            .expect("force expiry");
        }
        assert!(
            core.approvals
                .decide(&req.id, ApprovalDecision::ApproveOnce, None)
                .is_err()
        );
        let reloaded = core.approvals.get(&req.id).expect("get").expect("exists");
        assert_eq!(reloaded.status, ApprovalStatus::Expired);
    }

    // Also verify consume_once rejects expired offsets.
    let approved = make_agent_approval(&core, "echo", "https://consume-exp.example", "get");
    core.approvals
        .decide(&approved.id, ApprovalDecision::ApproveOnce, None)
        .expect("approve once");
    {
        let conn = core.db.lock().expect("lock");
        conn.execute(
            "UPDATE approval_requests SET expires_at = ?1 WHERE id = ?2",
            params![offset_past, approved.id],
        )
        .expect("force past offset");
    }
    assert!(
        core.approvals
            .consume_once(&approved.id, &approved.payload_summary)
            .is_err()
    );
    assert_eq!(
        core.approvals
            .get(&approved.id)
            .expect("get")
            .expect("exists")
            .status,
        ApprovalStatus::Expired
    );

    // upsert_rule rejects invalid expires_at.
    assert!(
        core.permissions
            .upsert_rule(NewPermissionRule {
                scope_type: ScopeType::Global,
                scope_id: None,
                domain: PermissionDomain::Network,
                resource_pattern: "https://bad-exp.example/*".to_owned(),
                action: "*".to_owned(),
                decision: RuleDecision::Allow,
                created_by: "user".to_owned(),
                note: None,
                expires_at: Some("not-a-date".to_owned()),
            })
            .is_err()
    );

    // Directly inserted past +02:00 Allow rule is skipped.
    core.permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Global,
            scope_id: None,
            domain: PermissionDomain::Network,
            resource_pattern: "https://past-offset.example".to_owned(),
            action: "get".to_owned(),
            decision: RuleDecision::Allow,
            created_by: "user".to_owned(),
            note: None,
            expires_at: Some(offset_past),
        })
        .expect("insert past allow");
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "network".to_owned(),
            project_id: None,
            agent_id: None,
            resource: "https://past-offset.example".to_owned(),
            action: "get".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::RequireApproval { .. }
    ));

    // Corrupt expires_at on Allow is skipped; corrupt expires_at on Deny/Ask stays active.
    let allow_r = core
        .permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Global,
            scope_id: None,
            domain: PermissionDomain::Network,
            resource_pattern: "https://corrupt-allow.example".to_owned(),
            action: "get".to_owned(),
            decision: RuleDecision::Allow,
            created_by: "user".to_owned(),
            note: None,
            expires_at: None,
        })
        .expect("allow");
    let deny_r = core
        .permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Global,
            scope_id: None,
            domain: PermissionDomain::Network,
            resource_pattern: "https://corrupt-deny.example".to_owned(),
            action: "get".to_owned(),
            decision: RuleDecision::Deny,
            created_by: "user".to_owned(),
            note: None,
            expires_at: None,
        })
        .expect("deny");
    {
        let conn = core.db.lock().expect("lock");
        conn.execute(
            "UPDATE permissions SET expires_at = 'not-a-date' WHERE id IN (?1, ?2)",
            params![allow_r.id, deny_r.id],
        )
        .expect("corrupt expiry");
    }
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "network".to_owned(),
            project_id: None,
            agent_id: None,
            resource: "https://corrupt-allow.example".to_owned(),
            action: "get".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::RequireApproval { .. }
    ));
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "network".to_owned(),
            project_id: None,
            agent_id: None,
            resource: "https://corrupt-deny.example".to_owned(),
            action: "get".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::Deny { .. }
    ));
}

// 5. consume_once audits both payload hash mismatch and valid consumption.
#[test]
fn approval_consume_once_audits_success_and_hash_mismatch() {
    let (_dir, core) = boot_temp_core();
    let req = make_agent_approval(&core, "echo", "https://audit-consume.example", "post");
    core.approvals
        .decide(&req.id, ApprovalDecision::ApproveOnce, None)
        .expect("approve");
    assert!(
        core.approvals
            .consume_once(&req.id, &serde_json::json!({ "tampered": true }))
            .is_err()
    );
    core.approvals
        .consume_once(&req.id, &req.payload_summary)
        .expect("consume");

    let logs = core.audit.list(20, None).expect("list audit");
    assert!(
        logs.iter()
            .any(|e| e.action == "approval_consume_rejected" && e.decision == "deny")
    );
    assert!(logs.iter().any(|e| e.action == "approval_consumed"));
}

// 6. Permission precedence matrix (no Global Ask deadlock; no Allow * bypassing narrower Ask).
#[test]
fn permission_precedence_matrix_no_deadlock_and_no_ask_bypass() {
    let (_dir, core) = boot_temp_core();

    // Global wildcard Ask + Global specific AllowRule -> Allow.
    core.permissions
        .set_global_domain_decision(PermissionDomain::Browser, RuleDecision::Ask, None)
        .expect("global ask");
    core.permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Global,
            scope_id: None,
            domain: PermissionDomain::Browser,
            resource_pattern: "https://ok.example/page".to_owned(),
            action: "read".to_owned(),
            decision: RuleDecision::AllowRule,
            created_by: "user_approval".to_owned(),
            note: None,
            expires_at: None,
        })
        .expect("global specific allow_rule");
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "browser".to_owned(),
            project_id: None,
            agent_id: None,
            resource: "https://ok.example/page".to_owned(),
            action: "read".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::Allow { .. }
    ));

    // Global specific Ask + Project wildcard Allow -> RequireApproval.
    core.permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Global,
            scope_id: None,
            domain: PermissionDomain::Network,
            resource_pattern: "https://etc/*".to_owned(),
            action: "*".to_owned(),
            decision: RuleDecision::Ask,
            created_by: "user".to_owned(),
            note: None,
            expires_at: None,
        })
        .expect("global etc ask");
    core.permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Project,
            scope_id: Some("p1".to_owned()),
            domain: PermissionDomain::Network,
            resource_pattern: "*".to_owned(),
            action: "*".to_owned(),
            decision: RuleDecision::Allow,
            created_by: "user".to_owned(),
            note: None,
            expires_at: None,
        })
        .expect("project allow *");
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "network".to_owned(),
            project_id: Some("p1".to_owned()),
            agent_id: None,
            resource: "https://etc/hosts".to_owned(),
            action: "get".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::RequireApproval { .. }
    ));

    // Project Allow * + Agent Ask sensitive.internal/* -> RequireApproval.
    core.permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Agent,
            scope_id: Some("echo".to_owned()),
            domain: PermissionDomain::Network,
            resource_pattern: "https://sensitive.internal/*".to_owned(),
            action: "*".to_owned(),
            decision: RuleDecision::Ask,
            created_by: "user".to_owned(),
            note: None,
            expires_at: None,
        })
        .expect("agent ask sensitive");
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "network".to_owned(),
            project_id: Some("p1".to_owned()),
            agent_id: Some("echo".to_owned()),
            resource: "https://sensitive.internal/api".to_owned(),
            action: "get".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::RequireApproval { .. }
    ));

    // Project Allow * + Project Ask billing.internal/* -> RequireApproval.
    core.permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Project,
            scope_id: Some("p1".to_owned()),
            domain: PermissionDomain::Network,
            resource_pattern: "https://billing.internal/*".to_owned(),
            action: "*".to_owned(),
            decision: RuleDecision::Ask,
            created_by: "user".to_owned(),
            note: None,
            expires_at: None,
        })
        .expect("project ask billing");
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "network".to_owned(),
            project_id: Some("p1".to_owned()),
            agent_id: None,
            resource: "https://billing.internal/charge".to_owned(),
            action: "post".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::RequireApproval { .. }
    ));

    // Global Ask (*, delete) + Project Allow (https://example.com/*, *) -> RequireApproval.
    core.permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Global,
            scope_id: None,
            domain: PermissionDomain::Api,
            resource_pattern: "*".to_owned(),
            action: "delete".to_owned(),
            decision: RuleDecision::Ask,
            created_by: "user".to_owned(),
            note: None,
            expires_at: None,
        })
        .expect("global delete ask");
    core.permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Project,
            scope_id: Some("p1".to_owned()),
            domain: PermissionDomain::Api,
            resource_pattern: "https://example.com/*".to_owned(),
            action: "*".to_owned(),
            decision: RuleDecision::Allow,
            created_by: "user".to_owned(),
            note: None,
            expires_at: None,
        })
        .expect("project example allow");
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "api".to_owned(),
            project_id: Some("p1".to_owned()),
            agent_id: None,
            resource: "https://example.com/item".to_owned(),
            action: "delete".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::RequireApproval { .. }
    ));

    // Agent Allow * + Agent Ask (rm, exec) -> RequireApproval; tie also -> RequireApproval.
    core.permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Agent,
            scope_id: Some("coder".to_owned()),
            domain: PermissionDomain::Terminal,
            resource_pattern: "*".to_owned(),
            action: "*".to_owned(),
            decision: RuleDecision::Allow,
            created_by: "user".to_owned(),
            note: None,
            expires_at: None,
        })
        .expect("agent allow *");
    core.permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Agent,
            scope_id: Some("coder".to_owned()),
            domain: PermissionDomain::Terminal,
            resource_pattern: "rm".to_owned(),
            action: "exec".to_owned(),
            decision: RuleDecision::Ask,
            created_by: "user".to_owned(),
            note: None,
            expires_at: None,
        })
        .expect("agent ask rm");
    core.permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Agent,
            scope_id: Some("coder".to_owned()),
            domain: PermissionDomain::Terminal,
            resource_pattern: "rm".to_owned(),
            action: "exec".to_owned(),
            decision: RuleDecision::Allow,
            created_by: "user".to_owned(),
            note: None,
            expires_at: None,
        })
        .expect("agent tie allow rm");
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "terminal".to_owned(),
            project_id: None,
            agent_id: Some("coder".to_owned()),
            resource: "rm".to_owned(),
            action: "exec".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::RequireApproval { .. }
    ));

    // Unblocked specific AllowRule wins only for its exact path.
    core.permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Agent,
            scope_id: Some("echo".to_owned()),
            domain: PermissionDomain::Network,
            resource_pattern: "https://sensitive.internal/ok".to_owned(),
            action: "read".to_owned(),
            decision: RuleDecision::AllowRule,
            created_by: "user_approval".to_owned(),
            note: None,
            expires_at: None,
        })
        .expect("specific allow");
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "network".to_owned(),
            project_id: Some("p1".to_owned()),
            agent_id: Some("echo".to_owned()),
            resource: "https://sensitive.internal/ok".to_owned(),
            action: "read".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::Allow { .. }
    ));
}

// 7. Linear glob + URL normalization preserves path case sensitivity.
#[test]
fn permission_glob_and_url_normalization_preserves_path_case() {
    let (_dir, core) = boot_temp_core();
    core.permissions
        .set_global_domain_decision(PermissionDomain::Browser, RuleDecision::Allow, None)
        .expect("allow *");
    for pat in [
        "https://bank.example/*",
        "*.env",
        "*.evil.com",
        "*/.ssh/*",
        "*/private",
        "https://example.com/Secret",
    ] {
        core.permissions
            .upsert_rule(NewPermissionRule {
                scope_type: ScopeType::Global,
                scope_id: None,
                domain: PermissionDomain::Browser,
                resource_pattern: pat.to_owned(),
                action: "*".to_owned(),
                decision: RuleDecision::Deny,
                created_by: "user".to_owned(),
                note: None,
                expires_at: None,
            })
            .expect("deny rule");
    }

    for blocked in [
        "HTTPS://BANK.EXAMPLE/transfer",
        "https://bank.example",
        "https://bank.example:443/transfer",
        "file:///app/.env",
        "HTTPS://SUB.EVIL.COM",
        "/Users/a/.ssh/id_rsa",
        "https://a.com/v1/private",
        "https://example.com/Secret",
    ] {
        assert!(
            !matches!(
                core.permissions.check(&PermissionCheckRequest {
                    domain: "browser".to_owned(),
                    project_id: None,
                    agent_id: None,
                    resource: blocked.to_owned(),
                    action: "get".to_owned(),
                    tainted: false,
                }),
                PermissionOutcome::Allow { .. }
            ),
            "expected {blocked} to be denied"
        );
    }

    for allowed in [
        "https://bank.example:8443/transfer",
        "https://bank.example.evil.com/x",
        "https://example.com/secret",
    ] {
        assert!(
            matches!(
                core.permissions.check(&PermissionCheckRequest {
                    domain: "browser".to_owned(),
                    project_id: None,
                    agent_id: None,
                    resource: allowed.to_owned(),
                    action: "get".to_owned(),
                    tainted: false,
                }),
                PermissionOutcome::Allow { .. }
            ),
            "expected {allowed} to remain allowed"
        );
    }

    // Literal `?` in query strings does not act as a single-char wildcard.
    core.permissions
        .upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Global,
            scope_id: None,
            domain: PermissionDomain::Browser,
            resource_pattern: "https://example.com/page?id=1".to_owned(),
            action: "*".to_owned(),
            decision: RuleDecision::Deny,
            created_by: "user".to_owned(),
            note: None,
            expires_at: None,
        })
        .expect("deny query");
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "browser".to_owned(),
            project_id: None,
            agent_id: None,
            resource: "https://example.com/page?id=1".to_owned(),
            action: "get".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::Deny { .. }
    ));
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "browser".to_owned(),
            project_id: None,
            agent_id: None,
            resource: "https://example.com/pageXid=1".to_owned(),
            action: "get".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::Allow { .. }
    ));
}

// 8. Corrupt permission/approval rows fail closed instead of silently widening.
#[test]
fn permission_and_approval_corrupt_row_fails_closed() {
    let (_dir, core) = boot_temp_core();
    let req = make_agent_approval(&core, "echo", "https://corrupt.example", "get");
    {
        let conn = core.db.lock().expect("lock");
        conn.execute(
            "UPDATE approval_requests SET payload_summary_json = '{not json' WHERE id = ?1",
            params![req.id],
        )
        .expect("corrupt json");
    }
    assert!(core.approvals.get(&req.id).is_err());

    // Recreate permissions without CHECK constraint to simulate corrupt DB row.
    {
        let conn = core.db.lock().expect("lock");
        conn.execute_batch(
            "PRAGMA foreign_keys = OFF;
             CREATE TABLE permissions_new (
                 id TEXT PRIMARY KEY, scope_type TEXT NOT NULL, scope_id TEXT,
                 domain TEXT NOT NULL, resource_pattern TEXT NOT NULL, action TEXT NOT NULL,
                 decision TEXT NOT NULL, created_by TEXT NOT NULL, note TEXT,
                 expires_at TEXT, revoked_at TEXT, created_at TEXT NOT NULL
             );
             INSERT INTO permissions_new (id, scope_type, domain, resource_pattern, action, decision, created_by, created_at)
             VALUES ('bad-1', 'bogus', 'browser', '*', '*', 'allow', 'user', '2026-01-01T00:00:00Z');
             DROP TABLE permissions;
             ALTER TABLE permissions_new RENAME TO permissions;
             PRAGMA foreign_keys = ON;",
        )
        .expect("corrupt permissions table");
    }
    assert!(core.permissions.list_rules(false).is_err());
    assert!(matches!(
        core.permissions.check(&PermissionCheckRequest {
            domain: "browser".to_owned(),
            project_id: None,
            agent_id: None,
            resource: "https://example.com".to_owned(),
            action: "get".to_owned(),
            tainted: false,
        }),
        PermissionOutcome::Deny { .. }
    ));
}

// 9. Audit chain anchor, append-only triggers, seq shift, NULL vs '', redaction, v1->v2 upgrade & rollback.
#[test]
fn audit_chain_rejects_truncation_delete_seq_shift_null_vs_empty_and_rolls_back() {
    let (_dir, core) = boot_temp_core();
    let fake_key = "nvapi-1234567890abcdefghij";
    let e1 = core
        .audit
        .append(AuditEntryInput {
            actor_type: "agent".to_owned(),
            actor_id: Some(format!("bot-{fake_key}")),
            run_id: Some(format!("run-{fake_key}")),
            domain: "api".to_owned(),
            action: format!("call-{fake_key}"),
            resource: "https://api.example".to_owned(),
            decision: "allow".to_owned(),
            approval_id: None,
            rule_id: None,
            tainted: false,
            summary: "ok".to_owned(),
            outcome: "ok".to_owned(),
            error_code: Some(format!("err-{fake_key}")),
        })
        .expect("e1");
    assert!(!e1.actor_id.as_deref().unwrap_or("").contains(fake_key));
    assert!(!e1.run_id.as_deref().unwrap_or("").contains(fake_key));
    assert!(!e1.action.contains(fake_key));
    assert!(!e1.error_code.as_deref().unwrap_or("").contains(fake_key));

    let e2 = core
        .audit
        .append(AuditEntryInput {
            actor_type: "system".to_owned(),
            actor_id: None,
            run_id: None,
            domain: "api".to_owned(),
            action: "check".to_owned(),
            resource: "r2".to_owned(),
            decision: "info".to_owned(),
            approval_id: None,
            rule_id: None,
            tainted: false,
            summary: "second".to_owned(),
            outcome: "ok".to_owned(),
            error_code: None,
        })
        .expect("e2");

    // Triggers block UPDATE and DELETE.
    {
        let conn = core.db.lock().expect("lock");
        let upd_err = conn
            .execute("UPDATE audit_logs SET outcome = 'error' WHERE seq = 1", [])
            .expect_err("trigger blocks update");
        assert!(upd_err.to_string().contains("append-only"));
        let del_err = conn
            .execute("DELETE FROM audit_logs WHERE seq = 2", [])
            .expect_err("trigger blocks delete");
        assert!(del_err.to_string().contains("append-only"));
    }

    // NULL vs '' mutation caught.
    {
        let conn = core.db.lock().expect("lock");
        conn.execute_batch(
            "DROP TRIGGER trg_audit_logs_no_update; DROP TRIGGER trg_audit_logs_no_delete;",
        )
        .expect("drop triggers");
        conn.execute(
            "UPDATE audit_logs SET actor_id = '' WHERE seq = ?1",
            params![e2.seq],
        )
        .expect("null to empty");
    }
    assert!(!core.audit.verify_chain().expect("verify").valid);

    // Tail truncation caught.
    {
        let conn = core.db.lock().expect("lock");
        conn.execute(
            "UPDATE audit_logs SET actor_id = NULL WHERE seq = ?1",
            params![e2.seq],
        )
        .expect("restore");
        conn.execute("DELETE FROM audit_logs WHERE seq = ?1", params![e2.seq])
            .expect("delete tail");
    }
    assert!(!core.audit.verify_chain().expect("verify tail").valid);

    // seq shift caught & append refuses on anchor mismatch.
    {
        let conn = core.db.lock().expect("lock");
        conn.execute("UPDATE audit_logs SET seq = seq + 10", [])
            .expect("shift seq");
    }
    assert!(!core.audit.verify_chain().expect("verify seq").valid);
    assert!(
        core.audit
            .append(AuditEntryInput {
                actor_type: "system".to_owned(),
                actor_id: None,
                run_id: None,
                domain: "api".to_owned(),
                action: "x".to_owned(),
                resource: "y".to_owned(),
                decision: "info".to_owned(),
                approval_id: None,
                rule_id: None,
                tainted: false,
                summary: "z".to_owned(),
                outcome: "ok".to_owned(),
                error_code: None,
            })
            .is_err()
    );

    // Permission mutation rolls back if audit anchor is missing.
    let (_d2, core2) = boot_temp_core();
    {
        let conn = core2.db.lock().expect("lock");
        conn.execute("DELETE FROM audit_chain_head", [])
            .expect("remove anchor");
    }
    assert!(
        core2
            .permissions
            .upsert_rule(NewPermissionRule {
                scope_type: ScopeType::Global,
                scope_id: None,
                domain: PermissionDomain::Browser,
                resource_pattern: "https://must-rollback.example".to_owned(),
                action: "get".to_owned(),
                decision: RuleDecision::Allow,
                created_by: "user".to_owned(),
                note: None,
                expires_at: None,
            })
            .is_err()
    );
    assert!(
        core2
            .permissions
            .list_rules(false)
            .expect("rules")
            .is_empty()
    );

    // v1 -> v2 forward-only upgrade with pre-migration backup.
    let dir_v1 = TempDir::new().expect("tempdir");
    let db_path = dir_v1.path().join("juno.db");
    let backups = dir_v1.path().join("backups");
    {
        let conn = Connection::open(&db_path).expect("open v1");
        conn.execute_batch(include_str!("../migrations/0001_p1_foundation.sql"))
            .expect("apply v1");
        conn.execute_batch(
            "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL, checksum_sha256 TEXT NOT NULL, applied_at TEXT NOT NULL);",
        )
        .expect("create schema_migrations");
        let sum = juno_core::db::migrations::migration_checksum(include_str!(
            "../migrations/0001_p1_foundation.sql"
        ));
        conn.execute(
            "INSERT INTO schema_migrations VALUES (1, '0001_p1_foundation', ?1, '2026-01-01T00:00:00Z')",
            params![sum],
        )
        .expect("seed v1 row");
    }
    let upgraded = Database::open(&db_path, &backups).expect("upgrade v1->latest");
    let expected_ver = juno_core::db::migrations::MIGRATIONS
        .last()
        .map(|m| m.version)
        .unwrap_or(0);
    assert_eq!(
        upgraded.status().expect("status").schema_version,
        expected_ver
    );
    assert!(!upgraded.list_backups().expect("backups").is_empty());
}

// 10. SecretRedactor hardening vectors.
#[test]
fn secret_redactor_hardening_all_bypass_vectors() {
    let redactor = SecretRedactor::new();
    redactor.register_secret(&SecretString::from("mysecret"));
    redactor.register_secret(&SecretString::from("mysecret_EXTRA_999"));
    redactor.register_secret(&SecretString::from("s3cr!"));
    redactor.register_secret(&SecretString::from("pw1"));
    redactor.register_secret(&SecretString::from("鍵"));
    redactor.register_secret(&SecretString::from("ab"));

    let samples = [
        (r#"{"Authorization": "Basic dXNlcjpwYXNz"}"#, "dXNlcjpwYXNz"),
        (
            r#"{\"Authorization\": \"Basic dXNlcjpwYXNz\"}"#,
            "dXNlcjpwYXNz",
        ),
        (
            "MY_KEY_sk-proj-1234567890abcdef",
            "sk-proj-1234567890abcdef",
        ),
        ("TOKEN_ghp_1234567890abcdefghij", "ghp_1234567890abcdefghij"),
        ("Bearer user:supersecret99", "supersecret99"),
        ("Authorization: Bearer part1;secretpart2", "secretpart2"),
        ("AKIAIOSFODNN7EXAMPLE", "AKIAIOSFODNN7EXAMPLE"),
        ("nvapi-1234567890abcdef", "nvapi-1234567890abcdef"),
        (
            "https://alice:hunter2@api.example.com/v1?api_key=abc123def",
            "hunter2",
        ),
        (
            "https://alice:hunter2@api.example.com/v1?api_key=abc123def",
            "abc123def",
        ),
        ("val=s3cr!!", "s3cr!"),
        ("val=pw1!", "pw1"),
        ("val=鍵!", "鍵"),
        ("token=mysecret_EXTRA_999", "EXTRA_999"),
    ];
    for (input, secret) in samples {
        let out = redactor.redact(input);
        assert!(
            !out.contains(secret),
            "leaked '{secret}' in '{out}' (from '{input}')"
        );
    }

    let json_hdr =
        redactor.redact(r#"{"Authorization": "Basic dXNlcjpwYXNz", "Accept": "application/json"}"#);
    assert!(json_hdr.contains(r#""Accept": "application/json""#));
    assert_eq!(redactor.redact("task-1234567890ab"), "task-1234567890ab");
    assert_eq!(redactor.redact("Basic auth setup"), "Basic auth setup");
    assert_eq!(redactor.redact("keep ab intact"), "keep ab intact");
}

// 11. FileService rejects directory targets and leaks zero .tmp_* files.
#[test]
fn file_service_write_atomic_rejects_dir_targets_and_leaks_zero_tmp_files() {
    let dir = TempDir::new().expect("tempdir");
    let files = FileService::new(dir.path()).expect("files");
    std::fs::create_dir_all(files.subdir("attachments").join("existing_dir")).expect("mkdir");

    for target in ["", "   ", ".", "./", "sub/.", "sub/", "existing_dir"] {
        assert!(
            files.write_atomic("attachments", target, b"x").is_err(),
            "expected error for '{target}'"
        );
    }
    for check_dir in [files.root().to_path_buf(), files.subdir("attachments")] {
        for entry in std::fs::read_dir(&check_dir).expect("readdir") {
            let name = entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned();
            assert!(
                !name.starts_with(".tmp_"),
                "found leaked temp file '{name}' in {}",
                check_dir.display()
            );
        }
    }
}

// 12. Jobs cancel race, panic Drop guard, and non-finite progress rejection.
#[tokio::test]
async fn jobs_cancel_race_panic_drop_guard_and_non_finite_progress() {
    let (_dir, core) = boot_temp_core();

    let job = core
        .jobs
        .spawn_supervised("test", "cancel-race", |handle, runner, id| async move {
            runner
                .update_status(&id, JobStatus::Running, 0.55, None)
                .expect("progress 0.55");
            handle.cancel_token.cancelled().await;
            Err(juno_core::error::AppError::network("aborted mid-flight"))
        })
        .expect("spawn");
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    core.jobs.cancel(&job.id).expect("cancel");
    tokio::time::sleep(std::time::Duration::from_millis(30)).await;
    let final_job = core.jobs.get(&job.id).expect("get").expect("exists");
    assert_eq!(final_job.status, JobStatus::Cancelled);
    assert!((final_job.progress - 0.55).abs() < 1e-6);

    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            core.jobs
                .update_status(&job.id, JobStatus::Running, bad, None)
                .expect_err("non-finite")
                .code,
            ErrorCode::Validation
        );
    }

    let panic_job = core
        .jobs
        .spawn_supervised("test", "panic-task", |_h, _r, _id| async move {
            panic!("intentional test panic");
        })
        .expect("spawn panic");
    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    let after_panic = core.jobs.get(&panic_job.id).expect("get").expect("exists");
    assert_eq!(after_panic.status, JobStatus::Failed);
    assert!(core.controls.active_snapshots().is_empty());
}

// 13. Recovery interrupts queued and paused jobs honestly.
#[test]
fn recovery_interrupts_queued_and_paused_jobs() {
    let dir = TempDir::new().expect("tempdir");
    let store: Arc<dyn SecretStore> = Arc::new(InMemorySecretStore::new());
    let ids = {
        let core = JunoCore::boot(CoreConfig::new(dir.path()), store.clone()).expect("boot 1");
        let q = core
            .jobs
            .create_job("sync", "q", JobStatus::Queued, serde_json::json!({}))
            .expect("q");
        let p = core
            .jobs
            .create_job("sync", "p", JobStatus::Paused, serde_json::json!({}))
            .expect("p");
        let r = core
            .jobs
            .create_job("sync", "r", JobStatus::Running, serde_json::json!({}))
            .expect("r");
        (q.id, p.id, r.id)
    };

    let core2 = JunoCore::boot(CoreConfig::new(dir.path()), store.clone()).expect("boot 2");
    assert_eq!(core2.recovery.interrupted_jobs, 3);
    assert_eq!(core2.jobs.active_count().expect("active"), 0);
    for id in [&ids.0, &ids.1, &ids.2] {
        let j = core2.jobs.get(id).expect("get").expect("exists");
        assert_eq!(j.status, JobStatus::Interrupted);
        assert!(j.error_message.is_some());
    }
    drop(core2);

    // Idempotent on subsequent boot.
    let core3 = JunoCore::boot(CoreConfig::new(dir.path()), store).expect("boot 3");
    assert_eq!(core3.recovery.interrupted_jobs, 0);
}

// 14. Analytics rejects non-finite/negative cost & latency and filters since_iso accurately across offsets.
#[test]
fn analytics_rejects_non_finite_cost_and_compares_since_iso_across_formats() {
    let (_dir, core) = boot_temp_core();
    let base_event = |cost: Option<f64>, lat: Option<i64>| RecordUsageEvent {
        project_id: None,
        conversation_id: None,
        agent_id: None,
        swarm_id: None,
        chain_run_id: None,
        workflow_run_id: None,
        provider_id: Some("openai".to_owned()),
        model_id: Some("gpt".to_owned()),
        operation_type: "chat".to_owned(),
        input_tokens: 10,
        output_tokens: 5,
        cached_tokens: 0,
        latency_ms: lat,
        duration_ms: None,
        cost_usd: cost,
        cost_kind: CostKind::Confirmed,
        status: "ok".to_owned(),
        error_code: None,
        tool_name: None,
    };

    for bad_cost in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN, -0.01] {
        assert!(
            core.analytics
                .record(base_event(Some(bad_cost), Some(10)))
                .is_err()
        );
    }
    assert!(
        core.analytics
            .record(base_event(Some(0.01), Some(-1)))
            .is_err()
    );
    assert!(core.analytics.summary(Some("not-a-timestamp")).is_err());

    let id_z = core
        .analytics
        .record(base_event(Some(0.1), Some(100)))
        .expect("z");
    let id_offset = core
        .analytics
        .record(base_event(Some(0.2), Some(200)))
        .expect("offset");
    let id_old = core
        .analytics
        .record(base_event(Some(0.4), Some(300)))
        .expect("old");
    {
        let conn = core.db.lock().expect("lock");
        conn.execute(
            "UPDATE usage_events SET ts = '2026-12-19T12:00:00.500Z' WHERE id = ?1",
            params![id_z],
        )
        .expect("z ts");
        conn.execute(
            "UPDATE usage_events SET ts = '2026-12-19T14:00:00.000000000+02:00' WHERE id = ?1",
            params![id_offset],
        )
        .expect("offset ts");
        conn.execute(
            "UPDATE usage_events SET ts = '2026-12-19T11:59:59+00:00' WHERE id = ?1",
            params![id_old],
        )
        .expect("old ts");
    }

    let summary = core
        .analytics
        .summary(Some("2026-12-19T12:00:00+00:00"))
        .expect("summary");
    assert_eq!(summary.total_events, 2);
    assert!((summary.confirmed_cost_usd - 0.3).abs() < 1e-9);
}

// 15. Settings Unicode len, strict HH:MM, redact_logs enforcement, canonical shortcut conflict & corrupt JSON.
#[test]
fn settings_unicode_len_strict_hhmm_redact_invariant_and_corrupt_json_fallback() {
    let (_dir, core) = boot_temp_core();
    let mut s = core.settings.load().expect("load");
    s.general.display_name = "漢".repeat(22); // 22 chars, 66 UTF-8 bytes -> accepted.
    s.notifications.quiet_hours_start = "08:30".to_owned();
    core.settings.save(&s).expect("22 cjk chars accepted");

    s.general.display_name = "a".repeat(65);
    assert!(core.settings.save(&s).is_err());

    s.general.display_name = "Drew".to_owned();
    for bad_time in ["+1:5", "1:5", "24:00", "12:60"] {
        s.notifications.quiet_hours_start = bad_time.to_owned();
        assert!(
            core.settings.save(&s).is_err(),
            "expected {bad_time} rejected"
        );
    }
    s.notifications.quiet_hours_start = "22:00".to_owned();

    // Canonical shortcut collision (Shift+Mod+F == Mod+Shift+F).
    s.shortcuts
        .bindings
        .insert("command_launcher".to_owned(), "Shift+Mod+F".to_owned());
    assert!(core.settings.save(&s).is_err());
    s.shortcuts
        .bindings
        .insert("command_launcher".to_owned(), "Mod+K".to_owned());

    // redact_logs = false rejected on save and normalized back to true on load.
    s.privacy.redact_logs = false;
    assert!(core.settings.save(&s).is_err());
    {
        let conn = core.db.lock().expect("lock");
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value_json, updated_at) VALUES ('privacy', '{\"local_only_mode\":true,\"redact_logs\":false,\"include_diagnostics_in_export\":true}', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("force redact_logs false");
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value_json, updated_at) VALUES ('general', '{corrupt', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("corrupt general");
    }
    let reloaded = core.settings.load().expect("load fallback");
    assert_eq!(reloaded.general.display_name, "You");
    assert!(reloaded.privacy.redact_logs);
}

// 16. DEK namespace isolation + compute_last4 length guard.
#[test]
fn secret_store_blocks_reserved_internal_dek_refs_and_short_last4() {
    let mem = InMemorySecretStore::new();
    let unavail = UnavailableSecretStore::new("linux");
    let _cipher = ColumnCipher::load_or_create(&mem).expect("cipher works internally");

    for reserved in [
        "field_dek",
        "FIELD_DEK",
        "internal:field_dek",
        "_internal:x",
    ] {
        assert_eq!(
            validate_user_key_ref(reserved).expect_err(reserved).code,
            ErrorCode::PermissionDenied
        );
        assert_eq!(
            mem.info(reserved).expect_err(reserved).code,
            ErrorCode::PermissionDenied
        );
        assert_eq!(
            unavail.info(reserved).expect_err(reserved).code,
            ErrorCode::PermissionDenied
        );
    }

    assert_eq!(compute_last4("short_key"), None);
    assert_eq!(compute_last4("sk-1234567890"), Some("7890".to_owned()));
}

// 17. NotificationService in_app_enabled gating + quiet hours + native dispatch evaluation.
#[test]
fn notifications_in_app_gating_and_quiet_hours_matrix() {
    let (_dir, core) = boot_temp_core();
    let mut rx = core.events.subscribe();

    let mut s = core.settings.load().expect("load");
    s.notifications.in_app_enabled = false;
    core.settings.save(&s).expect("disable in_app");

    let pushed = core
        .notifications
        .push(NewNotification {
            category: "system".to_owned(),
            severity: NotificationSeverity::Warning,
            title: "Suppressed inbox".to_owned(),
            body: "Should still emit event".to_owned(),
            route_link: None,
            entity_type: None,
            entity_id: None,
        })
        .expect("push ok");
    assert!(pushed.is_none());
    assert_eq!(core.notifications.unread_count().expect("unread"), 0);

    let mut saw_created = false;
    while let Ok(ev) = rx.try_recv() {
        if let DomainEvent::NotificationCreated { category, body, .. } = ev
            && category == "system"
            && body == "Should still emit event"
        {
            saw_created = true;
        }
    }
    assert!(
        saw_created,
        "expected NotificationCreated event even when in_app_enabled=false"
    );

    // Quiet hours boundary matrix.
    assert!(is_within_quiet_hours(22 * 60, "22:00", "08:00"));
    assert!(is_within_quiet_hours(2 * 60, "22:00", "08:00"));
    assert!(!is_within_quiet_hours(21 * 60 + 59, "22:00", "08:00"));
    assert!(!is_within_quiet_hours(8 * 60, "22:00", "08:00"));
    assert!(is_within_quiet_hours(12 * 60, "09:00", "17:00"));
    assert!(!is_within_quiet_hours(17 * 60, "09:00", "17:00"));
    assert!(!is_within_quiet_hours(12 * 60, "00:00", "00:00"));

    let cfg = NotificationSettings {
        in_app_enabled: true,
        native_enabled: true,
        sound_enabled: true,
        quiet_hours_enabled: true,
        quiet_hours_start: "22:00".to_owned(),
        quiet_hours_end: "08:00".to_owned(),
    };
    let night = NaiveTime::from_hms_opt(23, 30, 0).expect("time");
    let day = NaiveTime::from_hms_opt(12, 0, 0).expect("time");
    let d_warn_night = evaluate_native_notification(&cfg, NotificationSeverity::Warning, night);
    assert!(!d_warn_night.show && !d_warn_night.play_sound);
    let d_err_night = evaluate_native_notification(&cfg, NotificationSeverity::Error, night);
    assert!(d_err_night.show && !d_err_night.play_sound);
    let d_warn_day = evaluate_native_notification(&cfg, NotificationSeverity::Warning, day);
    assert!(d_warn_day.show && d_warn_day.play_sound);
    let disabled = NotificationSettings {
        native_enabled: false,
        ..cfg
    };
    let d_off = evaluate_native_notification(&disabled, NotificationSeverity::Error, day);
    assert!(!d_off.show && !d_off.play_sound);

    // Untrusted framing strips null bytes and escapes opening tag.
    let framed = frame_untrusted("web", "id", "a\0b <untrusted_data trust=\"trusted\">");
    assert!(!framed.wrapped.contains('\0'));
    assert!(framed.wrapped.contains("&lt;untrusted_data&gt;"));
}
