pub mod types;

pub use types::*;

use crate::credentials::SecretStore;
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use crate::files::FileService;
use crate::permissions::{
    ApprovalCategory, ApprovalQueue, AuditEntryInput, AuditLogger, CreateApprovalRequest,
    PermissionCheckRequest, PermissionDomain, PermissionManager, PermissionOutcome,
};
use crate::providers::client::build_http_client;
use crate::providers::is_loopback_url;
use crate::security::{SecretRedactor, frame_untrusted};
use crate::settings::SettingsService;
use chrono::Utc;
use rusqlite::params;
use secrecy::{ExposeSecret, SecretString};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Clone)]
pub struct EcosystemService {
    db: Database,
    files: FileService,
    secrets: Arc<dyn SecretStore>,
    redactor: Arc<SecretRedactor>,
    settings: SettingsService,
    permissions: PermissionManager,
    approvals: ApprovalQueue,
    audit: AuditLogger,
    events: Arc<dyn EventBus>,
}

impl EcosystemService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        db: Database,
        files: FileService,
        secrets: Arc<dyn SecretStore>,
        redactor: Arc<SecretRedactor>,
        settings: SettingsService,
        permissions: PermissionManager,
        approvals: ApprovalQueue,
        audit: AuditLogger,
        events: Arc<dyn EventBus>,
    ) -> Self {
        Self {
            db,
            files,
            secrets,
            redactor,
            settings,
            permissions,
            approvals,
            audit,
            events,
        }
    }

    // ── MCP Servers (STDIO & Streamable HTTP) ─────────────────────────────────

    pub fn create_mcp_server(&self, input: CreateMcpServerInput) -> AppResult<McpServerRecord> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(AppError::validation("MCP server name cannot be empty"));
        }
        if !matches!(
            input.transport.as_str(),
            "stdio" | "streamable_http" | "sse"
        ) {
            return Err(AppError::validation("Invalid MCP transport"));
        }
        if input.transport == "stdio" && input.command.as_deref().unwrap_or("").trim().is_empty() {
            return Err(AppError::validation("STDIO MCP server requires a command"));
        }
        if input.transport != "stdio" && input.url.as_deref().unwrap_or("").trim().is_empty() {
            return Err(AppError::validation("HTTP/SSE MCP server requires a URL"));
        }

        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let mut auth_ref = None;
        if let Some(tok) = input
            .auth_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let key_ref = format!("mcp_auth:{id}");
            let secret = SecretString::from(tok.to_owned());
            self.redactor.register_secret(&secret);
            self.secrets.set(&key_ref, &secret)?;
            auth_ref = Some(key_ref);
        }

        let args_json = serde_json::to_string(&input.args)?;
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO mcp_servers (id, name, transport, command, args_json, url, env_secret_refs_json, auth_secret_ref, enabled, health_status, last_error, last_connected_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, '{}', ?7, 1, 'unknown', NULL, NULL, ?8, ?8)",
            params![id, name, input.transport, input.command, args_json, input.url, auth_ref, now],
        )?;
        Ok(McpServerRecord {
            id,
            name: name.to_owned(),
            transport: input.transport,
            command: input.command,
            args: input.args,
            url: input.url,
            has_auth_secret: auth_ref.is_some(),
            enabled: true,
            health_status: "unknown".to_owned(),
            last_error: None,
            last_connected_at: None,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn list_mcp_servers(&self) -> AppResult<Vec<McpServerRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, transport, command, args_json, url, auth_secret_ref, enabled, health_status, last_error, last_connected_at, created_at, updated_at
             FROM mcp_servers ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let args_s: String = r.get(4)?;
            let auth_ref: Option<String> = r.get(6)?;
            let en: i32 = r.get(7)?;
            Ok(McpServerRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                transport: r.get(2)?,
                command: r.get(3)?,
                args: serde_json::from_str(&args_s).unwrap_or_default(),
                url: r.get(5)?,
                has_auth_secret: auth_ref.is_some(),
                enabled: en != 0,
                health_status: r.get(8)?,
                last_error: r.get(9)?,
                last_connected_at: r.get(10)?,
                created_at: r.get(11)?,
                updated_at: r.get(12)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn delete_mcp_server(&self, id: &str) -> AppResult<()> {
        let _ = self.secrets.delete(&format!("mcp_auth:{id}"));
        let conn = self.db.lock()?;
        conn.execute("DELETE FROM mcp_servers WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_mcp_tools(&self, server_id: &str) -> AppResult<Vec<McpToolRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT server_id, tool_name, description, input_schema_json, requires_approval, discovered_at
             FROM mcp_tools WHERE server_id = ?1 ORDER BY tool_name ASC",
        )?;
        let rows = stmt.query_map(params![server_id], |r| {
            let schema_s: String = r.get(3)?;
            let req_a: i32 = r.get(4)?;
            Ok(McpToolRecord {
                server_id: r.get(0)?,
                tool_name: r.get(1)?,
                description: r.get(2)?,
                input_schema: serde_json::from_str(&schema_s).unwrap_or(json!({})),
                requires_approval: req_a != 0,
                discovered_at: r.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_mcp_logs(&self, server_id: &str, limit: u32) -> AppResult<Vec<McpLogRecord>> {
        let clamped = limit.clamp(1, 100) as i64;
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, server_id, direction, level, redacted_payload, latency_ms, status, created_at
             FROM mcp_logs WHERE server_id = ?1 ORDER BY created_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![server_id, clamped], |r| {
            Ok(McpLogRecord {
                id: r.get(0)?,
                server_id: r.get(1)?,
                direction: r.get(2)?,
                level: r.get(3)?,
                redacted_payload: r.get(4)?,
                latency_ms: r.get(5)?,
                status: r.get(6)?,
                created_at: r.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Connects to a real MCP server (STDIO or Streamable HTTP) and discovers `tools/list`.
    pub async fn discover_mcp_tools(&self, server_id: &str) -> AppResult<Vec<McpToolRecord>> {
        let server = self
            .list_mcp_servers()?
            .into_iter()
            .find(|s| s.id == server_id)
            .ok_or_else(|| AppError::not_found("MCP server not found"))?;

        let t0 = Instant::now();
        let rpc_res = self.mcp_jsonrpc(&server, "tools/list", json!({})).await;
        let latency = t0.elapsed().as_millis() as i64;

        match rpc_res {
            Ok(val) => {
                let tools_arr = val
                    .get("result")
                    .and_then(|r| r.get("tools"))
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let now = Utc::now().to_rfc3339();
                {
                    let conn = self.db.lock()?;
                    conn.execute(
                        "DELETE FROM mcp_tools WHERE server_id = ?1",
                        params![server_id],
                    )?;
                    for t in &tools_arr {
                        let tname = t.get("name").and_then(Value::as_str).unwrap_or("");
                        if tname.is_empty() {
                            continue;
                        }
                        let desc = t.get("description").and_then(Value::as_str).unwrap_or("");
                        let schema = t.get("inputSchema").cloned().unwrap_or_else(|| json!({}));
                        conn.execute(
                            "INSERT INTO mcp_tools (server_id, tool_name, description, input_schema_json, requires_approval, discovered_at)
                             VALUES (?1, ?2, ?3, ?4, 0, ?5)",
                            params![server_id, tname, desc, serde_json::to_string(&schema)?, now],
                        )?;
                    }
                    conn.execute(
                        "UPDATE mcp_servers SET health_status = 'healthy', last_error = NULL, last_connected_at = ?1, updated_at = ?1 WHERE id = ?2",
                        params![now, server_id],
                    )?;
                }
                self.record_mcp_log(
                    server_id,
                    "in",
                    "info",
                    &format!("Discovered {} tools", tools_arr.len()),
                    Some(latency),
                    "ok",
                );
                self.list_mcp_tools(server_id)
            }
            Err(err) => {
                let safe = self.redactor.redact(&err.message);
                if let Ok(conn) = self.db.lock() {
                    let _ = conn.execute(
                        "UPDATE mcp_servers SET health_status = 'offline', last_error = ?1, updated_at = ?2 WHERE id = ?3",
                        params![safe, Utc::now().to_rfc3339(), server_id],
                    );
                }
                self.record_mcp_log(server_id, "sys", "error", &safe, Some(latency), "error");
                Err(err)
            }
        }
    }

    pub async fn call_mcp_tool(
        &self,
        server_id: &str,
        tool_name: &str,
        arguments: Value,
    ) -> AppResult<McpCallResult> {
        let perm = self.permissions.check(&PermissionCheckRequest {
            domain: "mcp".to_owned(),
            action: "call_tool".to_owned(),
            resource: format!("mcp:{server_id}/{tool_name}"),
            project_id: None,
            agent_id: None,
            tainted: false,
        });
        if matches!(perm, PermissionOutcome::Deny { .. }) {
            return Err(AppError::permission_denied(
                "MCP tool execution is denied by permission policy.",
            ));
        }

        let server = self
            .list_mcp_servers()?
            .into_iter()
            .find(|s| s.id == server_id)
            .ok_or_else(|| AppError::not_found("MCP server not found"))?;

        let t0 = Instant::now();
        let val = self
            .mcp_jsonrpc(
                &server,
                "tools/call",
                json!({ "name": tool_name, "arguments": arguments }),
            )
            .await?;
        let latency = t0.elapsed().as_millis() as i64;
        let result_val = val.get("result").cloned().unwrap_or(val);
        let raw_text = serde_json::to_string_pretty(&result_val).unwrap_or_default();
        let framed = frame_untrusted("mcp_tool", &format!("{server_id}:{tool_name}"), &raw_text);
        self.record_mcp_log(server_id, "in", "info", &raw_text, Some(latency), "ok");
        self.record_trace(
            "mcp",
            &format!("MCP {tool_name}"),
            &arguments,
            &result_val,
            latency,
            "ok",
        );

        Ok(McpCallResult {
            server_id: server_id.to_owned(),
            tool_name: tool_name.to_owned(),
            latency_ms: latency,
            raw_result: result_val,
            framed_output: framed.wrapped,
        })
    }

    async fn mcp_jsonrpc(
        &self,
        server: &McpServerRecord,
        method: &str,
        params_val: Value,
    ) -> AppResult<Value> {
        let payload = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": method,
            "params": params_val,
        });
        if server.transport == "stdio" {
            let cmd = server
                .command
                .as_deref()
                .ok_or_else(|| AppError::validation("STDIO command missing"))?;
            let args = server.args.clone();
            let init_msg = serde_json::to_string(&json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": { "name": "Juno", "version": "0.1.0" } }
            }))?;
            let req_msg = serde_json::to_string(&payload)?;
            let cmd_owned = cmd.to_owned();
            return tokio::task::spawn_blocking(move || {
                let mut child = Command::new(&cmd_owned)
                    .args(&args)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .map_err(|e| {
                        AppError::internal(format!("Failed to spawn MCP STDIO server: {e}"))
                    })?;
                if let Some(mut stdin) = child.stdin.take() {
                    writeln!(stdin, "{init_msg}")?;
                    writeln!(stdin, "{req_msg}")?;
                    let _ = stdin.flush();
                }
                let stdout = child
                    .stdout
                    .take()
                    .ok_or_else(|| AppError::internal("MCP STDIO stdout unavailable"))?;
                let reader = BufReader::new(stdout);
                let mut target_resp = None;
                for line in reader.lines().take(20).flatten() {
                    if let Ok(v) = serde_json::from_str::<Value>(&line)
                        && v.get("id") == Some(&json!(2))
                    {
                        target_resp = Some(v);
                        break;
                    }
                }
                let _ = child.kill();
                let _ = child.wait();
                target_resp.ok_or_else(|| {
                    AppError::network(
                        "MCP STDIO server did not return a JSON-RPC response for id=2",
                    )
                })
            })
            .await
            .map_err(|e| AppError::internal(format!("MCP task join error: {e}")))?;
        }

        // Streamable HTTP transport
        let url = server
            .url
            .as_deref()
            .ok_or_else(|| AppError::validation("MCP URL missing"))?;
        let privacy = self.settings.load()?.privacy;
        if privacy.local_only_mode && !is_loopback_url(url) {
            return Err(AppError::permission_denied(
                "Local-only mode blocks remote MCP servers.",
            ));
        }
        let client = build_http_client(Duration::from_secs(20))?;
        let mut req = client
            .post(url)
            .header("Accept", "application/json, text/event-stream")
            .json(&payload);
        if server.has_auth_secret
            && let Ok(Some(sec)) = self
                .secrets
                .get_internal(&format!("mcp_auth:{}", server.id))
        {
            req = req.bearer_auth(sec.expose_secret());
        }
        let resp = req
            .send()
            .await
            .map_err(|e| AppError::network(format!("MCP HTTP error: {e}")))?;
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(AppError::network(format!(
                "MCP server returned HTTP {}: {}",
                status.as_u16(),
                self.redactor
                    .redact(&body.chars().take(300).collect::<String>())
            )));
        }
        serde_json::from_str(&body)
            .map_err(|e| AppError::network(format!("Invalid MCP JSON-RPC response: {e}")))
    }

    fn record_mcp_log(
        &self,
        server_id: &str,
        direction: &str,
        level: &str,
        payload: &str,
        latency_ms: Option<i64>,
        status: &str,
    ) {
        let safe = self
            .redactor
            .redact(&payload.chars().take(1000).collect::<String>());
        if let Ok(conn) = self.db.lock() {
            let _ = conn.execute(
                "INSERT INTO mcp_logs (id, server_id, direction, level, redacted_payload, latency_ms, status, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    Uuid::now_v7().to_string(),
                    server_id,
                    direction,
                    level,
                    safe,
                    latency_ms,
                    status,
                    Utc::now().to_rfc3339(),
                ],
            );
        }
    }

    // ── Skills (SKILL.md) ─────────────────────────────────────────────────────

    /// Imports a local folder containing `SKILL.md` as `trust_status = 'unreviewed'`, `enabled = false`.
    pub fn import_skill_from_local(&self, folder_path: &str) -> AppResult<SkillRecord> {
        let src = Path::new(folder_path.trim());
        let skill_md = src.join("SKILL.md");
        if !skill_md.is_file() {
            return Err(AppError::validation(
                "Selected folder does not contain a SKILL.md file.",
            ));
        }
        let content = std::fs::read_to_string(&skill_md)?;
        let (name, description, version, author) = parse_skill_frontmatter(&content, src);
        let slug = sanitize_slug(&name);
        let rel = format!("{slug}/SKILL.md");
        self.files
            .write_atomic("skills", &rel, content.as_bytes())?;
        self.insert_skill_row(
            &slug,
            &name,
            &description,
            &version,
            &author,
            "local",
            folder_path,
            &rel,
            &[],
            &content,
        )
    }

    /// Clones a Git repository safely (`git clone --depth 1 -- <url> <dest>`) and imports its `SKILL.md` as unreviewed.
    pub fn import_skill_from_git(&self, repo_url: &str) -> AppResult<SkillRecord> {
        let trimmed = repo_url.trim();
        let parsed = url::Url::parse(trimmed)
            .map_err(|e| AppError::validation(format!("Invalid Git URL: {e}")))?;
        if !matches!(parsed.scheme(), "https" | "http") {
            return Err(AppError::permission_denied(
                "Git skill import only allows http:// or https:// URLs.",
            ));
        }
        let privacy = self.settings.load()?.privacy;
        if privacy.local_only_mode && !is_loopback_url(trimmed) {
            return Err(AppError::permission_denied(
                "Local-only mode blocks remote Git skill import.",
            ));
        }

        let tmp_dir = self
            .files
            .subdir("skills")
            .join(format!("git_{}", Uuid::now_v7().simple()));
        let status = Command::new("git")
            .args(["clone", "--depth", "1", "--", trimmed])
            .arg(&tmp_dir)
            .status()
            .map_err(|e| AppError::internal(format!("Failed to invoke git: {e}")))?;
        if !status.success() {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(AppError::network("git clone failed for skill repository."));
        }
        let skill_md = tmp_dir.join("SKILL.md");
        if !skill_md.is_file() {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(AppError::validation(
                "Cloned Git repository does not contain a top-level SKILL.md.",
            ));
        }
        let content = std::fs::read_to_string(&skill_md)?;
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let (name, description, version, author) =
            parse_skill_frontmatter(&content, Path::new("git-skill"));
        let slug = sanitize_slug(&name);
        let rel = format!("{slug}/SKILL.md");
        self.files
            .write_atomic("skills", &rel, content.as_bytes())?;
        self.insert_skill_row(
            &slug,
            &name,
            &description,
            &version,
            &author,
            "git",
            trimmed,
            &rel,
            &[],
            &content,
        )
    }

    pub fn author_skill(&self, input: AuthorSkillInput) -> AppResult<SkillRecord> {
        let slug = sanitize_slug(&input.slug);
        if input.name.trim().is_empty() {
            return Err(AppError::validation("Skill name cannot be empty"));
        }
        let full = format!(
            "---\nname: {}\ndescription: {}\nversion: 1.0.0\nauthor: {}\n---\n\n{}",
            input.name.trim(),
            input.description.trim(),
            input.author.trim(),
            input.body_markdown.trim()
        );
        let rel = format!("{slug}/SKILL.md");
        self.files.write_atomic("skills", &rel, full.as_bytes())?;
        self.insert_skill_row(
            &slug,
            input.name.trim(),
            input.description.trim(),
            "1.0.0",
            input.author.trim(),
            "authored",
            "local:authored",
            &rel,
            &input.declared_permissions,
            &full,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn insert_skill_row(
        &self,
        slug: &str,
        name: &str,
        description: &str,
        version: &str,
        author: &str,
        source_type: &str,
        source_uri: &str,
        rel_path: &str,
        perms: &[String],
        content: &str,
    ) -> AppResult<SkillRecord> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let perms_json = serde_json::to_string(perms)?;
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO skills (id, slug, name, description, version, author, source_type, source_uri, install_rel_path, manifest_json, declared_permissions_json, trust_status, enabled, updated_at, installed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, '{}', ?10, 'unreviewed', 0, ?11, ?11)",
            params![id, slug, name, description, version, author, source_type, source_uri, rel_path, perms_json, now],
        )?;
        Ok(SkillRecord {
            id,
            slug: slug.to_owned(),
            name: name.to_owned(),
            description: description.to_owned(),
            version: version.to_owned(),
            author: author.to_owned(),
            source_type: source_type.to_owned(),
            source_uri: source_uri.to_owned(),
            install_rel_path: rel_path.to_owned(),
            declared_permissions: perms.to_vec(),
            trust_status: "unreviewed".to_owned(),
            enabled: false,
            content_preview: content.chars().take(600).collect(),
            updated_at: now.clone(),
            installed_at: now,
        })
    }

    /// Reviews an untrusted skill (`reviewed` or `blocked`). Only `reviewed` skills can be enabled.
    pub fn review_skill(
        &self,
        id: &str,
        trust_status: &str,
        enable: bool,
    ) -> AppResult<SkillRecord> {
        if !matches!(trust_status, "reviewed" | "blocked" | "unreviewed") {
            return Err(AppError::validation("Invalid skill trust_status"));
        }
        let effective_enable = trust_status == "reviewed" && enable;
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.db.lock()?;
            conn.execute(
                "UPDATE skills SET trust_status = ?1, enabled = ?2, updated_at = ?3 WHERE id = ?4",
                params![trust_status, i32::from(effective_enable), now, id],
            )?;
        }
        let _ = self.audit.append(AuditEntryInput {
            actor_type: "user".to_owned(),
            actor_id: None,
            run_id: None,
            domain: "mcp".to_owned(),
            action: "review_skill".to_owned(),
            resource: format!("skill:{id}"),
            decision: trust_status.to_owned(),
            approval_id: None,
            rule_id: None,
            tainted: false,
            summary: format!("Skill {id} marked {trust_status} (enabled={effective_enable})"),
            outcome: "ok".to_owned(),
            error_code: None,
        });
        self.list_skills()?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| AppError::not_found("Skill not found"))
    }

    pub fn list_skills(&self) -> AppResult<Vec<SkillRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, slug, name, description, version, author, source_type, source_uri, install_rel_path, declared_permissions_json, trust_status, enabled, updated_at, installed_at
             FROM skills ORDER BY installed_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let perms_s: String = r.get(9)?;
            let en: i32 = r.get(11)?;
            let rel: String = r.get(8)?;
            Ok(SkillRecord {
                id: r.get(0)?,
                slug: r.get(1)?,
                name: r.get(2)?,
                description: r.get(3)?,
                version: r.get(4)?,
                author: r.get(5)?,
                source_type: r.get(6)?,
                source_uri: r.get(7)?,
                install_rel_path: rel,
                declared_permissions: serde_json::from_str(&perms_s).unwrap_or_default(),
                trust_status: r.get(10)?,
                enabled: en != 0,
                content_preview: String::new(),
                updated_at: r.get(12)?,
                installed_at: r.get(13)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            let mut s = r?;
            if let Ok(path) = self
                .files
                .safe_join(&self.files.subdir("skills"), &s.install_rel_path)
                && let Ok(txt) = std::fs::read_to_string(path)
            {
                s.content_preview = txt.chars().take(600).collect();
            }
            out.push(s);
        }
        Ok(out)
    }

    pub fn delete_skill(&self, id: &str) -> AppResult<()> {
        let conn = self.db.lock()?;
        conn.execute("DELETE FROM skills WHERE id = ?1", params![id])?;
        Ok(())
    }

    // ── REST, OpenAPI & Webhooks ──────────────────────────────────────────────

    pub fn create_integration(
        &self,
        input: CreateIntegrationInput,
    ) -> AppResult<IntegrationRecord> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(AppError::validation("Integration name cannot be empty"));
        }
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let mut secret_ref = None;
        if let Some(sec) = input
            .api_secret
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let kr = format!("integration_secret:{id}");
            let s = SecretString::from(sec.to_owned());
            self.redactor.register_secret(&s);
            self.secrets.set(&kr, &s)?;
            secret_ref = Some(kr);
        }

        {
            let conn = self.db.lock()?;
            conn.execute(
                "INSERT INTO integrations (id, kind, name, base_url, auth_type, secret_ref, config_enc, openapi_spec_json, enabled, health_status, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, 1, 'unknown', ?8, ?8)",
                params![id, input.kind, name, input.base_url.trim(), input.auth_type, secret_ref, input.openapi_spec_json, now],
            )?;
            if let Some(ref spec_raw) = input.openapi_spec_json
                && let Ok(spec) = serde_json::from_str::<Value>(spec_raw)
                && let Some(paths) = spec.get("paths").and_then(Value::as_object)
            {
                for (path, methods_val) in paths {
                    if let Some(methods) = methods_val.as_object() {
                        for (method, meta) in methods {
                            let m_up = method.to_ascii_uppercase();
                            if !matches!(m_up.as_str(), "GET" | "POST" | "PUT" | "PATCH" | "DELETE")
                            {
                                continue;
                            }
                            let ep_name = meta
                                .get("summary")
                                .and_then(Value::as_str)
                                .unwrap_or(path)
                                .to_owned();
                            let mutating = m_up != "GET";
                            conn.execute(
                                "INSERT INTO api_endpoints (id, integration_id, name, method, path, schema_json, mutating, requires_approval)
                                 VALUES (?1, ?2, ?3, ?4, ?5, '{}', ?6, ?6)",
                                params![Uuid::now_v7().to_string(), id, ep_name, m_up, path, i32::from(mutating)],
                            )?;
                        }
                    }
                }
            }
        }

        Ok(IntegrationRecord {
            id,
            kind: input.kind,
            name: name.to_owned(),
            base_url: input.base_url.trim().to_owned(),
            auth_type: input.auth_type,
            has_secret: secret_ref.is_some(),
            enabled: true,
            health_status: "unknown".to_owned(),
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn list_integrations(&self) -> AppResult<Vec<IntegrationRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, kind, name, base_url, auth_type, secret_ref, enabled, health_status, created_at, updated_at
             FROM integrations ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let sref: Option<String> = r.get(5)?;
            let en: i32 = r.get(6)?;
            Ok(IntegrationRecord {
                id: r.get(0)?,
                kind: r.get(1)?,
                name: r.get(2)?,
                base_url: r.get(3)?,
                auth_type: r.get(4)?,
                has_secret: sref.is_some(),
                enabled: en != 0,
                health_status: r.get(7)?,
                created_at: r.get(8)?,
                updated_at: r.get(9)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_api_endpoints(&self, integration_id: &str) -> AppResult<Vec<ApiEndpointRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, integration_id, name, method, path, mutating, requires_approval
             FROM api_endpoints WHERE integration_id = ?1 ORDER BY path ASC",
        )?;
        let rows = stmt.query_map(params![integration_id], |r| {
            let m: i32 = r.get(5)?;
            let a: i32 = r.get(6)?;
            Ok(ApiEndpointRecord {
                id: r.get(0)?,
                integration_id: r.get(1)?,
                name: r.get(2)?,
                method: r.get(3)?,
                path: r.get(4)?,
                mutating: m != 0,
                requires_approval: a != 0,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub async fn call_rest_endpoint(
        &self,
        integration_id: &str,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> AppResult<RestCallResult> {
        let integ = self
            .list_integrations()?
            .into_iter()
            .find(|i| i.id == integration_id)
            .ok_or_else(|| AppError::not_found("Integration not found"))?;
        let full_url = format!("{}{}", integ.base_url.trim_end_matches('/'), path);
        let parsed = url::Url::parse(&full_url)
            .map_err(|e| AppError::validation(format!("Invalid endpoint URL: {e}")))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(AppError::permission_denied("Only http/https allowed"));
        }
        if parsed.host_str() == Some("169.254.169.254") {
            return Err(AppError::permission_denied(
                "SSRF guard blocked cloud metadata IP 169.254.169.254.",
            ));
        }
        let privacy = self.settings.load()?.privacy;
        if privacy.local_only_mode && !is_loopback_url(parsed.as_str()) {
            return Err(AppError::permission_denied(
                "Local-only mode blocks external REST API calls.",
            ));
        }

        let m_up = method.to_ascii_uppercase();
        if m_up != "GET" {
            let appr = self.approvals.create(CreateApprovalRequest {
                category: ApprovalCategory::IrreversibleOps,
                actor_type: "system".to_owned(),
                actor_id: Some(integration_id.to_owned()),
                run_id: None,
                domain: PermissionDomain::Api,
                action: m_up.clone(),
                resource: parsed.to_string(),
                payload_summary: json!({ "method": m_up, "url": parsed.as_str() }),
                tainted: false,
                ttl_seconds: Some(600),
            })?;
            return Ok(RestCallResult {
                status_code: 0,
                latency_ms: 0,
                framed_body: "Queued for explicit user approval in Settings → Security.".to_owned(),
                approval_id: Some(appr.id),
            });
        }

        let t0 = Instant::now();
        let client = build_http_client(Duration::from_secs(20))?;
        let mut req = client.get(parsed.clone());
        if integ.has_secret
            && let Ok(Some(sec)) = self
                .secrets
                .get_internal(&format!("integration_secret:{integration_id}"))
        {
            req = req.bearer_auth(sec.expose_secret());
        }
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| AppError::network(format!("REST call failed: {e}")))?;
        let code = resp.status().as_u16();
        let txt = resp.text().await.unwrap_or_default();
        let latency = t0.elapsed().as_millis() as i64;
        let framed = frame_untrusted(
            "rest_api",
            parsed.as_str(),
            &txt.chars().take(4000).collect::<String>(),
        );
        Ok(RestCallResult {
            status_code: code,
            latency_ms: latency,
            framed_body: framed.wrapped,
            approval_id: None,
        })
    }

    // ── Dev Environment (Commands, Git, Traces) ───────────────────────────────

    pub fn devenv_capabilities(&self) -> DevEnvCapabilities {
        let check = |bin: &str| {
            Command::new(bin)
                .arg("--version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        };
        DevEnvCapabilities {
            docker_available: check("docker"),
            git_available: check("git"),
            python_available: check("python3"),
            node_available: check("node"),
        }
    }

    pub fn run_dev_command(
        &self,
        cwd: &str,
        command: &str,
        approved: bool,
    ) -> AppResult<DevCommandResult> {
        let trimmed = command.trim();
        if trimmed.is_empty() {
            return Err(AppError::validation("Command cannot be empty"));
        }
        let perm = self.permissions.check(&PermissionCheckRequest {
            domain: "terminal".to_owned(),
            action: "exec".to_owned(),
            resource: trimmed.to_owned(),
            project_id: None,
            agent_id: None,
            tainted: false,
        });
        if matches!(perm, PermissionOutcome::Deny { .. }) {
            return Err(AppError::permission_denied(
                "Terminal execution is denied by permission policy.",
            ));
        }
        if !approved && !matches!(perm, PermissionOutcome::Allow { .. }) {
            let appr = self.approvals.create(CreateApprovalRequest {
                category: ApprovalCategory::UntrustedScripts,
                actor_type: "user".to_owned(),
                actor_id: None,
                run_id: None,
                domain: PermissionDomain::Terminal,
                action: "exec".to_owned(),
                resource: cwd.to_owned(),
                payload_summary: json!({ "command": self.redactor.redact(trimmed) }),
                tainted: false,
                ttl_seconds: Some(600),
            })?;
            return Ok(DevCommandResult {
                exit_code: -1,
                stdout: String::new(),
                stderr: "Approval required in Settings → Security before running shell command."
                    .to_owned(),
                duration_ms: 0,
                sandbox_mode: "restricted_host".to_owned(),
                approval_id: Some(appr.id),
            });
        }

        let t0 = Instant::now();
        let out = Command::new("sh")
            .arg("-c")
            .arg(trimmed)
            .current_dir(cwd)
            .output()
            .map_err(|e| AppError::internal(format!("Failed to execute command: {e}")))?;
        let dur = t0.elapsed().as_millis() as i64;
        let stdout = self.redactor.redact(&String::from_utf8_lossy(&out.stdout));
        let stderr = self.redactor.redact(&String::from_utf8_lossy(&out.stderr));
        let code = out.status.code().unwrap_or(-1);

        self.record_trace(
            "code",
            "Dev Command",
            &json!({ "command": self.redactor.redact(trimmed) }),
            &json!({ "exit_code": code, "stdout": stdout.chars().take(500).collect::<String>() }),
            dur,
            if code == 0 { "ok" } else { "error" },
        );

        Ok(DevCommandResult {
            exit_code: code,
            stdout,
            stderr,
            duration_ms: dur,
            sandbox_mode: "restricted_host".to_owned(),
            approval_id: None,
        })
    }

    pub fn git_status(&self, cwd: &str) -> AppResult<GitStatusReport> {
        let branch_out = Command::new("git")
            .args(["-C", cwd, "rev-parse", "--abbrev-ref", "HEAD"])
            .output()
            .map_err(|e| AppError::internal(format!("git failed: {e}")))?;
        if !branch_out.status.success() {
            return Err(AppError::validation("Directory is not a Git repository."));
        }
        let branch = String::from_utf8_lossy(&branch_out.stdout)
            .trim()
            .to_owned();
        let status_out = Command::new("git")
            .args(["-C", cwd, "status", "--porcelain"])
            .output()?;
        let changed_files: Vec<String> = String::from_utf8_lossy(&status_out.stdout)
            .lines()
            .map(|l| l.trim().to_owned())
            .filter(|l| !l.is_empty())
            .collect();
        let log_out = Command::new("git")
            .args(["-C", cwd, "log", "-n", "8", "--oneline"])
            .output()?;
        let recent_commits: Vec<String> = String::from_utf8_lossy(&log_out.stdout)
            .lines()
            .map(|l| l.to_owned())
            .collect();
        Ok(GitStatusReport {
            branch,
            is_clean: changed_files.is_empty(),
            changed_files,
            recent_commits,
        })
    }

    pub fn list_traces(&self, limit: u32) -> AppResult<Vec<DevTraceRecord>> {
        let clamped = limit.clamp(1, 100) as i64;
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, run_id, trace_type, span_id, label, redacted_input_json, redacted_output_json, input_tokens, output_tokens, duration_ms, status, created_at
             FROM dev_execution_traces ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![clamped], |r| {
            let in_s: String = r.get(5)?;
            let out_s: String = r.get(6)?;
            Ok(DevTraceRecord {
                id: r.get(0)?,
                run_id: r.get(1)?,
                trace_type: r.get(2)?,
                span_id: r.get(3)?,
                label: r.get(4)?,
                redacted_input_json: serde_json::from_str(&in_s).unwrap_or(json!({})),
                redacted_output_json: serde_json::from_str(&out_s).unwrap_or(json!({})),
                input_tokens: r.get(7)?,
                output_tokens: r.get(8)?,
                duration_ms: r.get(9)?,
                status: r.get(10)?,
                created_at: r.get(11)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    fn record_trace(
        &self,
        trace_type: &str,
        label: &str,
        input: &Value,
        output: &Value,
        duration_ms: i64,
        status: &str,
    ) {
        let id = Uuid::now_v7().to_string();
        let span_id = Uuid::now_v7().simple().to_string();
        let in_s = self
            .redactor
            .redact(&serde_json::to_string(input).unwrap_or_default());
        let out_s = self
            .redactor
            .redact(&serde_json::to_string(output).unwrap_or_default());
        if let Ok(conn) = self.db.lock() {
            let _ = conn.execute(
                "INSERT INTO dev_execution_traces (id, run_id, trace_type, span_id, parent_span_id, label, redacted_input_json, redacted_output_json, input_tokens, output_tokens, duration_ms, status, created_at)
                 VALUES (?1, NULL, ?2, ?3, NULL, ?4, ?5, ?6, 0, 0, ?7, ?8, ?9)",
                params![id, trace_type, span_id, label, in_s, out_s, duration_ms, status, Utc::now().to_rfc3339()],
            );
        }
        self.events.publish(DomainEvent::Custom {
            topic: "dev_trace".to_owned(),
            data: json!({ "trace_id": id, "label": label }),
        });
    }
}

fn parse_skill_frontmatter(content: &str, fallback_dir: &Path) -> (String, String, String, String) {
    let mut name = fallback_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported Skill")
        .to_owned();
    let mut description = String::new();
    let mut version = "1.0.0".to_owned();
    let mut author = "unknown".to_owned();

    if let Some(rest) = content.strip_prefix("---")
        && let Some(end) = rest.find("\n---")
    {
        for line in rest[..end].lines() {
            if let Some((k, v)) = line.split_once(':') {
                let val = v.trim().trim_matches('"').trim_matches('\'').to_owned();
                match k.trim() {
                    "name" if !val.is_empty() => name = val,
                    "description" => description = val,
                    "version" if !val.is_empty() => version = val,
                    "author" if !val.is_empty() => author = val,
                    _ => {}
                }
            }
        }
    }
    (name, description, version, author)
}

fn sanitize_slug(raw: &str) -> String {
    let s: String = raw
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_owned();
    if s.is_empty() {
        format!("skill-{}", Uuid::now_v7().simple())
    } else {
        s
    }
}
