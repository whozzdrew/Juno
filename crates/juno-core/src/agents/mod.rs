pub mod runtime;
pub mod templates;
pub mod types;

pub use templates::builtin_agent_templates;
pub use types::*;

use self::runtime::{AgentRuntimeDeps, execute_agent_run, set_agent_presence};
use crate::analytics::AnalyticsService;
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use crate::files::FileService;
use crate::memory::MemoryService;
use crate::permissions::{AuditLogger, PermissionManager};
use crate::projects::ProjectService;
use crate::providers::ProviderManager;
use crate::router::ModelRouter;
use crate::run_control::RunControlRegistry;
use base64::Engine as _;
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use std::sync::Arc;
use uuid::Uuid;

const AGENT_DEFAULTS_KEY: &str = "agent_defaults";

#[derive(Clone)]
pub struct AgentService {
    db: Database,
    files: FileService,
    events: Arc<dyn EventBus>,
    runtime: AgentRuntimeDeps,
}

impl AgentService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        db: Database,
        files: FileService,
        providers: ProviderManager,
        router: ModelRouter,
        memory: MemoryService,
        projects: ProjectService,
        analytics: AnalyticsService,
        permissions: PermissionManager,
        audit: AuditLogger,
        controls: Arc<RunControlRegistry>,
        events: Arc<dyn EventBus>,
    ) -> Self {
        let runtime = AgentRuntimeDeps {
            db: db.clone(),
            providers,
            router,
            memory,
            projects,
            analytics,
            permissions,
            audit,
            controls,
            events: events.clone(),
        };
        let svc = Self {
            db,
            files,
            events,
            runtime,
        };
        let _ = svc.seed_templates_if_empty();
        svc
    }

    /// Seeds the 7 editable starter templates (Atlas, Nova, Pixel, Coder, Sage, Sentinel, Echo)
    /// once when the `agents` table is empty. Never overwrites user edits.
    pub fn seed_templates_if_empty(&self) -> AppResult<usize> {
        let count: i64 = {
            let conn = self.db.lock()?;
            conn.query_row("SELECT COUNT(*) FROM agents", [], |r| r.get(0))?
        };
        if count > 0 {
            return Ok(0);
        }
        let mut created = 0usize;
        for tpl in builtin_agent_templates() {
            let _ = self.create_internal(tpl, true)?;
            created += 1;
        }
        Ok(created)
    }

    pub fn get_defaults(&self) -> AppResult<AgentDefaultsSettings> {
        let conn = self.db.lock()?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = ?1",
                params![AGENT_DEFAULTS_KEY],
                |r| r.get(0),
            )
            .optional()?;
        Ok(raw
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    pub fn save_defaults(&self, input: &AgentDefaultsSettings) -> AppResult<AgentDefaultsSettings> {
        if !(1..=50).contains(&input.default_max_steps) {
            return Err(AppError::validation(
                "Default max steps must be between 1 and 50",
            ));
        }
        if !(512..=500_000).contains(&input.default_max_tokens_per_run) {
            return Err(AppError::validation(
                "Default max tokens must be between 512 and 500,000",
            ));
        }
        if let Some(b) = input.default_budget_limit_usd
            && (!b.is_finite() || b < 0.0)
        {
            return Err(AppError::validation("Budget limit must be non-negative"));
        }
        let now = Utc::now().to_rfc3339();
        let json = serde_json::to_string(input)?;
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO settings (key, value_json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            params![AGENT_DEFAULTS_KEY, json, now],
        )?;
        Ok(input.clone())
    }

    pub fn list(&self, include_archived: bool) -> AppResult<Vec<AgentRecord>> {
        let ids: Vec<String> = {
            let conn = self.db.lock()?;
            let sql = if include_archived {
                "SELECT id FROM agents ORDER BY is_template_origin DESC, name ASC"
            } else {
                "SELECT id FROM agents WHERE archived_at IS NULL ORDER BY is_template_origin DESC, name ASC"
            };
            let mut stmt = conn.prepare(sql)?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            out
        };
        let mut agents = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(a) = self.get(&id)? {
                agents.push(a);
            }
        }
        Ok(agents)
    }

    pub fn get(&self, id: &str) -> AppResult<Option<AgentRecord>> {
        let conn = self.db.lock()?;
        let row = conn
            .query_row(
                "SELECT id, slug, name, avatar_id, description, personality, role, specialization,
                        system_prompt, provider_id, model_id, memory_enabled, memory_scope_json,
                        max_steps, max_tokens_per_run, budget_limit_usd, current_version,
                        presence_state, is_template_origin, archived_at, created_at, updated_at
                 FROM agents WHERE id = ?1",
                params![id],
                |r| {
                    let scopes_json: String = r.get(12)?;
                    let mem_en: i32 = r.get(11)?;
                    let tpl: i32 = r.get(18)?;
                    let presence_str: String = r.get(17)?;
                    Ok(AgentRecord {
                        id: r.get(0)?,
                        slug: r.get(1)?,
                        name: r.get(2)?,
                        avatar_id: r.get(3)?,
                        avatar: None,
                        description: r.get(4)?,
                        personality: r.get(5)?,
                        role: r.get(6)?,
                        specialization: r.get(7)?,
                        system_prompt: r.get(8)?,
                        provider_id: r.get(9)?,
                        model_id: r.get(10)?,
                        memory_enabled: mem_en != 0,
                        memory_scopes: serde_json::from_str(&scopes_json).unwrap_or_default(),
                        max_steps: r.get(13)?,
                        max_tokens_per_run: r.get(14)?,
                        budget_limit_usd: r.get(15)?,
                        current_version: r.get(16)?,
                        presence_state: AgentPresenceState::from_db(&presence_str),
                        is_template_origin: tpl != 0,
                        tool_grants: Vec::new(),
                        archived_at: r.get(19)?,
                        created_at: r.get(20)?,
                        updated_at: r.get(21)?,
                    })
                },
            )
            .optional()?;
        drop(conn);

        let Some(mut agent) = row else {
            return Ok(None);
        };
        if let Some(ref aid) = agent.avatar_id {
            agent.avatar = self.get_avatar(aid)?;
        }
        agent.tool_grants = self.list_tool_grants(&agent.id)?;
        Ok(Some(agent))
    }

    pub fn create(&self, input: CreateAgentInput) -> AppResult<AgentRecord> {
        self.create_internal(input, false)
    }

    fn create_internal(
        &self,
        input: CreateAgentInput,
        is_template_origin: bool,
    ) -> AppResult<AgentRecord> {
        validate_agent_fields(
            &input.name,
            input.max_steps,
            input.max_tokens_per_run,
            input.budget_limit_usd,
        )?;
        let id = Uuid::now_v7().to_string();
        let slug = self.ensure_unique_slug(input.slug.as_deref().unwrap_or(&input.name))?;
        let now = Utc::now().to_rfc3339();
        let avatar_id = match input.avatar {
            Some(av) => Some(self.save_avatar(av)?.id),
            None => Some(
                self.save_avatar(AvatarInput {
                    kind: AvatarKind::Library,
                    library_key: Some("orbit".to_owned()),
                    primary_color: "#1f2937".to_owned(),
                    accent_color: "#ebe6dc".to_owned(),
                    image_base64: None,
                    mime_type: None,
                    generation_prompt: None,
                })?
                .id,
            ),
        };
        let scopes_json = serde_json::to_string(&input.memory_scopes)?;

        {
            let conn = self.db.lock()?;
            conn.execute(
                "INSERT INTO agents (
                    id, slug, name, avatar_id, description, personality, role, specialization,
                    system_prompt, provider_id, model_id, memory_enabled, memory_scope_json,
                    max_steps, max_tokens_per_run, budget_limit_usd, current_version,
                    presence_state, is_template_origin, archived_at, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, 1, 'idle', ?17, NULL, ?18, ?18)",
                params![
                    id,
                    slug,
                    input.name.trim(),
                    avatar_id,
                    input.description.trim(),
                    input.personality.trim(),
                    input.role.trim(),
                    input.specialization.trim(),
                    input.system_prompt.trim(),
                    input.provider_id,
                    input.model_id,
                    if input.memory_enabled { 1 } else { 0 },
                    scopes_json,
                    input.max_steps,
                    input.max_tokens_per_run,
                    input.budget_limit_usd,
                    if is_template_origin { 1 } else { 0 },
                    now,
                ],
            )?;
        }

        self.replace_tool_grants(&id, &input.tool_grants)?;
        let created = self
            .get(&id)?
            .ok_or_else(|| AppError::internal("Failed to load created agent"))?;
        self.record_version(&created, "Initial version")?;
        self.events.publish(DomainEvent::Custom {
            topic: "agents_changed".to_owned(),
            data: serde_json::json!({ "action": "created", "agent_id": created.id }),
        });
        Ok(created)
    }

    pub fn update(&self, id: &str, input: UpdateAgentInput) -> AppResult<AgentRecord> {
        validate_agent_fields(
            &input.name,
            input.max_steps,
            input.max_tokens_per_run,
            input.budget_limit_usd,
        )?;
        let existing = self
            .get(id)?
            .ok_or_else(|| AppError::not_found(format!("Agent '{id}' not found")))?;
        let next_version = existing.current_version + 1;
        let now = Utc::now().to_rfc3339();

        let avatar_id = match input.avatar {
            Some(av) => Some(self.save_avatar(av)?.id),
            None => existing.avatar_id.clone(),
        };
        let scopes_json = serde_json::to_string(&input.memory_scopes)?;

        {
            let conn = self.db.lock()?;
            conn.execute(
                "UPDATE agents
                 SET name = ?1, avatar_id = ?2, description = ?3, personality = ?4, role = ?5,
                     specialization = ?6, system_prompt = ?7, provider_id = ?8, model_id = ?9,
                     memory_enabled = ?10, memory_scope_json = ?11, max_steps = ?12,
                     max_tokens_per_run = ?13, budget_limit_usd = ?14, current_version = ?15,
                     updated_at = ?16
                 WHERE id = ?17",
                params![
                    input.name.trim(),
                    avatar_id,
                    input.description.trim(),
                    input.personality.trim(),
                    input.role.trim(),
                    input.specialization.trim(),
                    input.system_prompt.trim(),
                    input.provider_id,
                    input.model_id,
                    if input.memory_enabled { 1 } else { 0 },
                    scopes_json,
                    input.max_steps,
                    input.max_tokens_per_run,
                    input.budget_limit_usd,
                    next_version,
                    now,
                    id,
                ],
            )?;
        }

        self.replace_tool_grants(id, &input.tool_grants)?;
        let updated = self
            .get(id)?
            .ok_or_else(|| AppError::internal("Failed to load updated agent"))?;
        let note = input
            .change_note
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Updated configuration");
        self.record_version(&updated, note)?;
        Ok(updated)
    }

    pub fn clone_agent(&self, id: &str, new_name: Option<String>) -> AppResult<AgentRecord> {
        let src = self
            .get(id)?
            .ok_or_else(|| AppError::not_found(format!("Agent '{id}' not found")))?;
        let name = new_name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("{} Copy", src.name));
        let av = src.avatar.map(|a| AvatarInput {
            kind: AvatarKind::Library,
            library_key: a.library_key.or_else(|| Some("orbit".to_owned())),
            primary_color: a.primary_color,
            accent_color: a.accent_color,
            image_base64: None,
            mime_type: None,
            generation_prompt: None,
        });
        self.create(CreateAgentInput {
            slug: None,
            name,
            description: src.description,
            personality: src.personality,
            role: src.role,
            specialization: src.specialization,
            system_prompt: src.system_prompt,
            provider_id: src.provider_id,
            model_id: src.model_id,
            memory_enabled: src.memory_enabled,
            memory_scopes: src.memory_scopes,
            max_steps: src.max_steps,
            max_tokens_per_run: src.max_tokens_per_run,
            budget_limit_usd: src.budget_limit_usd,
            avatar: av,
            tool_grants: src.tool_grants,
        })
    }

    pub fn delete(&self, id: &str) -> AppResult<()> {
        let conn = self.db.lock()?;
        conn.execute("DELETE FROM agents WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_versions(&self, agent_id: &str) -> AppResult<Vec<AgentVersionRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, agent_id, version, snapshot_json, change_note, created_at
             FROM agent_versions WHERE agent_id = ?1 ORDER BY version DESC",
        )?;
        let rows = stmt.query_map(params![agent_id], |r| {
            let snap: String = r.get(3)?;
            Ok(AgentVersionRecord {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                version: r.get(2)?,
                snapshot_json: serde_json::from_str(&snap).unwrap_or(serde_json::json!({})),
                change_note: r.get(4)?,
                created_at: r.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn rollback_version(&self, agent_id: &str, version: i64) -> AppResult<AgentRecord> {
        let snap: serde_json::Value = {
            let conn = self.db.lock()?;
            let raw: String = conn
                .query_row(
                    "SELECT snapshot_json FROM agent_versions WHERE agent_id = ?1 AND version = ?2",
                    params![agent_id, version],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or_else(|| {
                    AppError::not_found(format!("Version {version} not found for agent"))
                })?;
            serde_json::from_str(&raw)?
        };

        let existing = self
            .get(agent_id)?
            .ok_or_else(|| AppError::not_found("Agent not found"))?;
        let tool_grants: Vec<AgentToolGrant> = snap
            .get("tool_grants")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or(existing.tool_grants);
        let memory_scopes: Vec<String> = snap
            .get("memory_scopes")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or(existing.memory_scopes);

        self.update(
            agent_id,
            UpdateAgentInput {
                name: snap
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&existing.name)
                    .to_owned(),
                description: snap
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&existing.description)
                    .to_owned(),
                personality: snap
                    .get("personality")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&existing.personality)
                    .to_owned(),
                role: snap
                    .get("role")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&existing.role)
                    .to_owned(),
                specialization: snap
                    .get("specialization")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&existing.specialization)
                    .to_owned(),
                system_prompt: snap
                    .get("system_prompt")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&existing.system_prompt)
                    .to_owned(),
                provider_id: existing.provider_id,
                model_id: existing.model_id,
                memory_enabled: snap
                    .get("memory_enabled")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(existing.memory_enabled),
                memory_scopes,
                max_steps: snap
                    .get("max_steps")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(existing.max_steps),
                max_tokens_per_run: snap
                    .get("max_tokens_per_run")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(existing.max_tokens_per_run),
                budget_limit_usd: snap
                    .get("budget_limit_usd")
                    .and_then(|v| v.as_f64())
                    .or(existing.budget_limit_usd),
                avatar: None,
                tool_grants,
                change_note: Some(format!("Rolled back to v{version}")),
            },
        )
    }

    /// Exports a sanitized JSON bundle containing zero secrets, API keys, or local paths.
    pub fn export_bundle(&self, agent_id: &str) -> AppResult<AgentExportBundle> {
        let a = self
            .get(agent_id)?
            .ok_or_else(|| AppError::not_found(format!("Agent '{agent_id}' not found")))?;
        let (lib_key, primary, accent) = match a.avatar {
            Some(av) => (av.library_key, av.primary_color, av.accent_color),
            None => (
                Some("orbit".to_owned()),
                "#1f2937".to_owned(),
                "#ebe6dc".to_owned(),
            ),
        };
        Ok(AgentExportBundle {
            format_version: 1,
            slug: a.slug,
            name: a.name,
            description: a.description,
            personality: a.personality,
            role: a.role,
            specialization: a.specialization,
            system_prompt: a.system_prompt,
            memory_enabled: a.memory_enabled,
            memory_scopes: a.memory_scopes,
            max_steps: a.max_steps,
            max_tokens_per_run: a.max_tokens_per_run,
            budget_limit_usd: a.budget_limit_usd,
            avatar_library_key: lib_key,
            avatar_primary_color: primary,
            avatar_accent_color: accent,
            tool_grants: a.tool_grants,
        })
    }

    pub fn import_bundle(&self, bundle: AgentExportBundle) -> AppResult<AgentRecord> {
        if bundle.format_version != 1 {
            return Err(AppError::validation(format!(
                "Unsupported agent bundle format_version {}",
                bundle.format_version
            )));
        }
        self.create(CreateAgentInput {
            slug: Some(bundle.slug),
            name: bundle.name,
            description: bundle.description,
            personality: bundle.personality,
            role: bundle.role,
            specialization: bundle.specialization,
            system_prompt: bundle.system_prompt,
            provider_id: None,
            model_id: None,
            memory_enabled: bundle.memory_enabled,
            memory_scopes: bundle.memory_scopes,
            max_steps: bundle.max_steps,
            max_tokens_per_run: bundle.max_tokens_per_run,
            budget_limit_usd: bundle.budget_limit_usd,
            avatar: Some(AvatarInput {
                kind: AvatarKind::Library,
                library_key: bundle.avatar_library_key,
                primary_color: bundle.avatar_primary_color,
                accent_color: bundle.avatar_accent_color,
                image_base64: None,
                mime_type: None,
                generation_prompt: None,
            }),
            tool_grants: bundle.tool_grants,
        })
    }

    pub async fn run_agent(
        &self,
        agent_id: &str,
        prompt: &str,
        project_id: Option<String>,
        conversation_id: Option<String>,
        parent_run_id: Option<String>,
    ) -> AppResult<AgentRunRecord> {
        let agent = self
            .get(agent_id)?
            .ok_or_else(|| AppError::not_found(format!("Agent '{agent_id}' not found")))?;
        execute_agent_run(
            &self.runtime,
            &agent,
            prompt,
            project_id,
            conversation_id,
            parent_run_id,
        )
        .await
    }

    pub fn cancel_run(&self, run_id: &str) -> bool {
        self.runtime.controls.cancel(run_id)
    }

    pub fn set_presence(&self, agent_id: &str, state: AgentPresenceState) {
        set_agent_presence(&self.runtime, agent_id, state);
    }

    pub fn list_runs(&self, agent_id: Option<&str>, limit: u32) -> AppResult<Vec<AgentRunRecord>> {
        let clamped = limit.clamp(1, 100) as i64;
        let conn = self.db.lock()?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<AgentRunRecord> {
            let trace_str: String = r.get(12)?;
            Ok(AgentRunRecord {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                agent_version: r.get(2)?,
                project_id: r.get(3)?,
                conversation_id: r.get(4)?,
                parent_run_id: r.get(5)?,
                status: r.get(6)?,
                input_prompt: r.get(7)?,
                final_output: r.get(8)?,
                steps_used: r.get(9)?,
                tokens_used: r.get(10)?,
                cost_usd: r.get(11)?,
                trace: serde_json::from_str(&trace_str).unwrap_or_default(),
                error_message: r.get(13)?,
                started_at: r.get(14)?,
                ended_at: r.get(15)?,
            })
        };
        let mut out = Vec::new();
        if let Some(aid) = agent_id {
            let mut stmt = conn.prepare(
                "SELECT id, agent_id, agent_version, project_id, conversation_id, parent_run_id,
                        status, input_prompt, final_output, steps_used, tokens_used, cost_usd,
                        trace_json, error_message, started_at, ended_at
                 FROM agent_runs WHERE agent_id = ?1 ORDER BY started_at DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![aid, clamped], map_row)?;
            for r in rows {
                out.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, agent_id, agent_version, project_id, conversation_id, parent_run_id,
                        status, input_prompt, final_output, steps_used, tokens_used, cost_usd,
                        trace_json, error_message, started_at, ended_at
                 FROM agent_runs ORDER BY started_at DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![clamped], map_row)?;
            for r in rows {
                out.push(r?);
            }
        }
        Ok(out)
    }

    fn save_avatar(&self, input: AvatarInput) -> AppResult<AvatarRecord> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let mut storage_rel_path = None;
        let mut mime_type = input.mime_type.clone();

        if matches!(input.kind, AvatarKind::Uploaded | AvatarKind::AiGenerated)
            && let Some(ref b64) = input.image_base64
        {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(b64.trim())
                .map_err(|e| AppError::validation(format!("Invalid base64 avatar image: {e}")))?;
            if bytes.len() > 4 * 1024 * 1024 {
                return Err(AppError::validation("Avatar image exceeds 4 MB limit"));
            }
            let ext = match mime_type.as_deref() {
                Some("image/jpeg") => "jpg",
                Some("image/webp") => "webp",
                _ => {
                    mime_type = Some("image/png".to_owned());
                    "png"
                }
            };
            let filename = format!("{id}.{ext}");
            self.files.write_atomic("avatars", &filename, &bytes)?;
            storage_rel_path = Some(filename);
        }

        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO avatars (
                id, kind, library_key, primary_color, accent_color,
                storage_rel_path, mime_type, generation_prompt, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                id,
                input.kind.as_str(),
                input.library_key,
                input.primary_color,
                input.accent_color,
                storage_rel_path,
                mime_type,
                input.generation_prompt,
                now,
            ],
        )?;
        drop(conn);
        self.get_avatar(&id)?
            .ok_or_else(|| AppError::internal("Failed to reload saved avatar"))
    }

    fn get_avatar(&self, id: &str) -> AppResult<Option<AvatarRecord>> {
        let conn = self.db.lock()?;
        let rec = conn
            .query_row(
                "SELECT id, kind, library_key, primary_color, accent_color,
                        storage_rel_path, mime_type, generation_prompt, created_at
                 FROM avatars WHERE id = ?1",
                params![id],
                |r| {
                    let kind_s: String = r.get(1)?;
                    Ok(AvatarRecord {
                        id: r.get(0)?,
                        kind: AvatarKind::from_db(&kind_s),
                        library_key: r.get(2)?,
                        primary_color: r.get(3)?,
                        accent_color: r.get(4)?,
                        storage_rel_path: r.get(5)?,
                        mime_type: r.get(6)?,
                        generation_prompt: r.get(7)?,
                        data_url: None,
                        created_at: r.get(8)?,
                    })
                },
            )
            .optional()?;
        drop(conn);

        Ok(rec.map(|mut av| {
            if let Some(ref rel) = av.storage_rel_path
                && let Ok(path) = self.files.safe_join(&self.files.subdir("avatars"), rel)
                && let Ok(bytes) = std::fs::read(path)
            {
                let mime = av.mime_type.as_deref().unwrap_or("image/png");
                let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
                av.data_url = Some(format!("data:{mime};base64,{b64}"));
            }
            av
        }))
    }

    fn list_tool_grants(&self, agent_id: &str) -> AppResult<Vec<AgentToolGrant>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT tool_key, enabled, config_json FROM agent_tool_grants WHERE agent_id = ?1 ORDER BY tool_key ASC",
        )?;
        let rows = stmt.query_map(params![agent_id], |r| {
            let en: i32 = r.get(1)?;
            let cfg: String = r.get(2)?;
            Ok(AgentToolGrant {
                tool_key: r.get(0)?,
                enabled: en != 0,
                config_json: serde_json::from_str(&cfg).unwrap_or(serde_json::json!({})),
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    fn replace_tool_grants(&self, agent_id: &str, grants: &[AgentToolGrant]) -> AppResult<()> {
        let conn = self.db.lock()?;
        conn.execute(
            "DELETE FROM agent_tool_grants WHERE agent_id = ?1",
            params![agent_id],
        )?;
        for g in grants {
            let cfg = serde_json::to_string(&g.config_json)?;
            conn.execute(
                "INSERT INTO agent_tool_grants (agent_id, tool_key, enabled, config_json) VALUES (?1, ?2, ?3, ?4)",
                params![agent_id, g.tool_key, if g.enabled { 1 } else { 0 }, cfg],
            )?;
        }
        Ok(())
    }

    fn record_version(&self, agent: &AgentRecord, note: &str) -> AppResult<()> {
        let id = Uuid::now_v7().to_string();
        let snap = serde_json::to_string(agent)?;
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO agent_versions (id, agent_id, version, snapshot_json, change_note, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                agent.id,
                agent.current_version,
                snap,
                note,
                Utc::now().to_rfc3339()
            ],
        )?;
        Ok(())
    }

    fn ensure_unique_slug(&self, raw: &str) -> AppResult<String> {
        let base: String = raw
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .trim_matches('-')
            .to_owned();
        let base = if base.is_empty() {
            "agent".to_owned()
        } else {
            base
        };
        let conn = self.db.lock()?;
        let mut candidate = base.clone();
        for idx in 1..1000 {
            let exists: i64 = conn.query_row(
                "SELECT COUNT(*) FROM agents WHERE slug = ?1",
                params![candidate],
                |r| r.get(0),
            )?;
            if exists == 0 {
                return Ok(candidate);
            }
            candidate = format!("{base}-{idx}");
        }
        Ok(format!("{base}-{}", Uuid::now_v7().simple()))
    }
}

fn validate_agent_fields(
    name: &str,
    max_steps: i64,
    max_tokens: i64,
    budget_limit: Option<f64>,
) -> AppResult<()> {
    if name.trim().is_empty() || name.trim().chars().count() > 80 {
        return Err(AppError::validation(
            "Agent name must be between 1 and 80 characters",
        ));
    }
    if !(1..=50).contains(&max_steps) {
        return Err(AppError::validation("max_steps must be between 1 and 50"));
    }
    if !(512..=500_000).contains(&max_tokens) {
        return Err(AppError::validation(
            "max_tokens_per_run must be between 512 and 500,000",
        ));
    }
    if let Some(b) = budget_limit
        && (!b.is_finite() || b < 0.0)
    {
        return Err(AppError::validation(
            "budget_limit_usd must be non-negative",
        ));
    }
    Ok(())
}
