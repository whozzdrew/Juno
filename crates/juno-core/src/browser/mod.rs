pub mod types;

pub use types::*;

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
use crate::security::frame_untrusted;
use crate::settings::SettingsService;
use chrono::Utc;
use regex::Regex;
use rusqlite::{OptionalExtension, params};
use serde_json::json;
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use uuid::Uuid;

static TITLE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<title[^>]*>(.*?)</title>").unwrap());
static SCRIPT_STYLE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<(script|style|noscript)[^>]*>.*?</(script|style|noscript)>").unwrap()
});
static TAG_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<[^>]+>").unwrap());
static LINK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?is)<a\b[^>]*href=["']([^"']+)["'][^>]*>(.*?)</a>"#).unwrap());
static INPUT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<input\b([^>]+)>").unwrap());
static ATTR_NAME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\bname=["']([^"']+)["']"#).unwrap());
static ATTR_TYPE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\btype=["']([^"']+)["']"#).unwrap());
static ATTR_PLACEHOLDER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\bplaceholder=["']([^"']+)["']"#).unwrap());

/// Pure-Rust built-in browser service enforcing:
/// - Strict `PermissionDomain::Browser` isolation (never shares `computer` permission)
/// - Isolated persistent profiles under `$APP_DATA/browser_profiles/`
/// - Strict URL scheme validation (`http`/`https` only; rejects `file://`, `javascript:`, `tauri://`)
/// - Per-profile domain allowlist/denylist + `privacy.local_only_mode`
/// - `frame_untrusted` on all extracted web page DOM/text
#[derive(Clone)]
pub struct BrowserService {
    db: Database,
    files: FileService,
    settings: SettingsService,
    permissions: PermissionManager,
    approvals: ApprovalQueue,
    audit: AuditLogger,
    events: Arc<dyn EventBus>,
}

impl BrowserService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        db: Database,
        files: FileService,
        settings: SettingsService,
        permissions: PermissionManager,
        approvals: ApprovalQueue,
        audit: AuditLogger,
        events: Arc<dyn EventBus>,
    ) -> Self {
        let svc = Self {
            db,
            files,
            settings,
            permissions,
            approvals,
            audit,
            events,
        };
        let _ = svc.ensure_default_profile();
        svc
    }

    pub fn ensure_default_profile(&self) -> AppResult<BrowserProfileRecord> {
        let existing = self.list_profiles()?;
        if let Some(first) = existing.into_iter().next() {
            return Ok(first);
        }
        self.create_profile(CreateBrowserProfileInput {
            name: "Default Isolated Profile".to_owned(),
            is_external_cdp: false,
            cdp_endpoint: None,
            allowed_domains: Vec::new(),
            denied_domains: Vec::new(),
        })
    }

    pub fn create_profile(
        &self,
        input: CreateBrowserProfileInput,
    ) -> AppResult<BrowserProfileRecord> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(AppError::validation("Browser profile name cannot be empty"));
        }
        if let Some(ref ep) = input.cdp_endpoint
            && !ep.trim().is_empty()
            && !is_loopback_url(ep)
        {
            return Err(AppError::permission_denied(
                "External Chromium CDP endpoints must be loopback-only (127.0.0.1 / localhost).",
            ));
        }

        let id = Uuid::now_v7().to_string();
        let rel = format!("profile_{id}");
        let profile_dir = self.files.subdir("browser_profiles").join(&rel);
        std::fs::create_dir_all(&profile_dir)?;

        let now = Utc::now().to_rfc3339();
        let allow_json = serde_json::to_string(&input.allowed_domains)?;
        let deny_json = serde_json::to_string(&input.denied_domains)?;
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO browser_profiles (id, name, storage_rel_path, is_external_cdp, cdp_endpoint, allowed_domains_json, denied_domains_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            params![
                id,
                name,
                rel,
                i32::from(input.is_external_cdp),
                input.cdp_endpoint,
                allow_json,
                deny_json,
                now,
            ],
        )?;
        Ok(BrowserProfileRecord {
            id,
            name: name.to_owned(),
            storage_rel_path: rel,
            is_external_cdp: input.is_external_cdp,
            cdp_endpoint: input.cdp_endpoint,
            allowed_domains: input.allowed_domains,
            denied_domains: input.denied_domains,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn list_profiles(&self) -> AppResult<Vec<BrowserProfileRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, storage_rel_path, is_external_cdp, cdp_endpoint, allowed_domains_json, denied_domains_json, created_at, updated_at
             FROM browser_profiles ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([], map_profile_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_profile(&self, id: &str) -> AppResult<Option<BrowserProfileRecord>> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT id, name, storage_rel_path, is_external_cdp, cdp_endpoint, allowed_domains_json, denied_domains_json, created_at, updated_at
             FROM browser_profiles WHERE id = ?1",
            params![id],
            map_profile_row,
        )
        .optional()
        .map_err(AppError::from)
    }

    pub fn update_profile_domains(
        &self,
        profile_id: &str,
        allowed_domains: Vec<String>,
        denied_domains: Vec<String>,
        cdp_endpoint: Option<String>,
    ) -> AppResult<BrowserProfileRecord> {
        if let Some(ref ep) = cdp_endpoint
            && !ep.trim().is_empty()
            && !is_loopback_url(ep)
        {
            return Err(AppError::permission_denied(
                "External Chromium CDP endpoints must be loopback-only (127.0.0.1 / localhost).",
            ));
        }
        let allow_json = serde_json::to_string(&allowed_domains)?;
        let deny_json = serde_json::to_string(&denied_domains)?;
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE browser_profiles SET allowed_domains_json = ?1, denied_domains_json = ?2, cdp_endpoint = ?3, updated_at = ?4 WHERE id = ?5",
            params![allow_json, deny_json, cdp_endpoint, now, profile_id],
        )?;
        drop(conn);
        self.get_profile(profile_id)?
            .ok_or_else(|| AppError::not_found("Browser profile not found"))
    }

    /// Validates URL scheme, `local_only_mode`, `PermissionDomain::Browser`, and profile allow/deny lists.
    pub fn validate_navigation_url(&self, profile_id: &str, raw_url: &str) -> AppResult<url::Url> {
        let parsed = url::Url::parse(raw_url.trim())
            .map_err(|e| AppError::validation(format!("Invalid URL: {e}")))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(AppError::permission_denied(format!(
                "Browser blocks non-HTTP(S) scheme '{}://'.",
                parsed.scheme()
            )));
        }
        let host = parsed
            .host_str()
            .ok_or_else(|| AppError::validation("URL must include a hostname"))?
            .to_ascii_lowercase();

        let privacy = self.settings.load()?.privacy;
        if privacy.local_only_mode && !is_loopback_url(parsed.as_str()) {
            return Err(AppError::permission_denied(
                "Local-only mode is enabled in Settings → Privacy. External web browsing is blocked.",
            ));
        }

        // Strict `browser` domain check — completely isolated from `computer`.
        let outcome = self.permissions.check(&PermissionCheckRequest {
            domain: "browser".to_owned(),
            action: "navigate".to_owned(),
            resource: parsed.as_str().to_owned(),
            project_id: None,
            agent_id: None,
            tainted: false,
        });
        if matches!(outcome, PermissionOutcome::Deny { .. }) {
            return Err(AppError::permission_denied(
                "Browser navigation is denied by permission policy in Settings → Security.",
            ));
        }

        if let Some(profile) = self.get_profile(profile_id)? {
            if profile.denied_domains.iter().any(|d| {
                host == d.to_ascii_lowercase()
                    || host.ends_with(&format!(".{}", d.to_ascii_lowercase()))
            }) {
                return Err(AppError::permission_denied(format!(
                    "Domain '{host}' is blocked by profile '{}'.",
                    profile.name
                )));
            }
            if !profile.allowed_domains.is_empty()
                && !profile.allowed_domains.iter().any(|d| {
                    host == d.to_ascii_lowercase()
                        || host.ends_with(&format!(".{}", d.to_ascii_lowercase()))
                })
            {
                return Err(AppError::permission_denied(format!(
                    "Domain '{host}' is not in the allowlist for profile '{}'.",
                    profile.name
                )));
            }
        }
        Ok(parsed)
    }

    pub fn open_tab(&self, profile_id: &str, url: Option<&str>) -> AppResult<BrowserTabRecord> {
        let target_url = match url
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "about:blank")
        {
            Some(u) => self.validate_navigation_url(profile_id, u)?.to_string(),
            None => "about:blank".to_owned(),
        };
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE browser_tabs SET is_active = 0 WHERE profile_id = ?1",
            params![profile_id],
        )?;
        let sort: i64 = conn.query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM browser_tabs WHERE profile_id = ?1",
            params![profile_id],
            |r| r.get(0),
        )?;
        let title = if target_url == "about:blank" {
            "New Tab".to_owned()
        } else {
            target_url.clone()
        };
        conn.execute(
            "INSERT INTO browser_tabs (id, profile_id, title, url, is_active, sort_order, last_screenshot_path, updated_at)
             VALUES (?1, ?2, ?3, ?4, 1, ?5, NULL, ?6)",
            params![id, profile_id, title, target_url, sort, now],
        )?;
        drop(conn);
        if target_url != "about:blank" {
            let _ = self.record_history(profile_id, &target_url, &title);
        }
        Ok(BrowserTabRecord {
            id,
            profile_id: profile_id.to_owned(),
            title,
            url: target_url,
            is_active: true,
            sort_order: sort,
            last_screenshot_path: None,
            updated_at: now,
        })
    }

    pub fn navigate_tab(&self, tab_id: &str, raw_url: &str) -> AppResult<BrowserTabRecord> {
        let conn = self.db.lock()?;
        let profile_id: String = conn
            .query_row(
                "SELECT profile_id FROM browser_tabs WHERE id = ?1",
                params![tab_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::not_found("Browser tab not found"))?;
        drop(conn);

        let parsed = self.validate_navigation_url(&profile_id, raw_url)?;
        let url_str = parsed.to_string();
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.db.lock()?;
            conn.execute(
                "UPDATE browser_tabs SET url = ?1, title = ?2, updated_at = ?3 WHERE id = ?4",
                params![url_str, url_str, now, tab_id],
            )?;
        }
        let _ = self.record_history(&profile_id, &url_str, &url_str);
        self.list_tabs(&profile_id)?
            .into_iter()
            .find(|t| t.id == tab_id)
            .ok_or_else(|| AppError::internal("Failed to reload tab"))
    }

    pub fn close_tab(&self, tab_id: &str) -> AppResult<()> {
        let conn = self.db.lock()?;
        conn.execute("DELETE FROM browser_tabs WHERE id = ?1", params![tab_id])?;
        Ok(())
    }

    pub fn list_tabs(&self, profile_id: &str) -> AppResult<Vec<BrowserTabRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, profile_id, title, url, is_active, sort_order, last_screenshot_path, updated_at
             FROM browser_tabs WHERE profile_id = ?1 ORDER BY sort_order ASC",
        )?;
        let rows = stmt.query_map(params![profile_id], |r| {
            let active: i32 = r.get(4)?;
            Ok(BrowserTabRecord {
                id: r.get(0)?,
                profile_id: r.get(1)?,
                title: r.get(2)?,
                url: r.get(3)?,
                is_active: active != 0,
                sort_order: r.get(5)?,
                last_screenshot_path: r.get(6)?,
                updated_at: r.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn add_bookmark(
        &self,
        profile_id: &str,
        title: &str,
        raw_url: &str,
        folder: Option<&str>,
    ) -> AppResult<BrowserBookmarkRecord> {
        let parsed = self.validate_navigation_url(profile_id, raw_url)?;
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let folder_name = folder.unwrap_or("Bookmarks").trim().to_owned();
        let title_str = if title.trim().is_empty() {
            parsed.to_string()
        } else {
            title.trim().to_owned()
        };
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO browser_bookmarks (id, profile_id, folder, title, url, favicon_url, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6)",
            params![id, profile_id, folder_name, title_str, parsed.as_str(), now],
        )?;
        Ok(BrowserBookmarkRecord {
            id,
            profile_id: profile_id.to_owned(),
            folder: folder_name,
            title: title_str,
            url: parsed.to_string(),
            favicon_url: None,
            created_at: now,
        })
    }

    pub fn list_bookmarks(&self, profile_id: &str) -> AppResult<Vec<BrowserBookmarkRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, profile_id, folder, title, url, favicon_url, created_at
             FROM browser_bookmarks WHERE profile_id = ?1 ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map(params![profile_id], |r| {
            Ok(BrowserBookmarkRecord {
                id: r.get(0)?,
                profile_id: r.get(1)?,
                folder: r.get(2)?,
                title: r.get(3)?,
                url: r.get(4)?,
                favicon_url: r.get(5)?,
                created_at: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn delete_bookmark(&self, id: &str) -> AppResult<()> {
        let conn = self.db.lock()?;
        conn.execute("DELETE FROM browser_bookmarks WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn record_history(&self, profile_id: &str, url: &str, title: &str) -> AppResult<()> {
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO browser_history (id, profile_id, url, title, visited_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![Uuid::now_v7().to_string(), profile_id, url, title, Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }

    pub fn list_history(
        &self,
        profile_id: &str,
        limit: u32,
    ) -> AppResult<Vec<BrowserHistoryRecord>> {
        let clamped = limit.clamp(1, 200) as i64;
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, profile_id, url, title, visited_at FROM browser_history WHERE profile_id = ?1 ORDER BY visited_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![profile_id, clamped], |r| {
            Ok(BrowserHistoryRecord {
                id: r.get(0)?,
                profile_id: r.get(1)?,
                url: r.get(2)?,
                title: r.get(3)?,
                visited_at: r.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_downloads(&self, profile_id: &str) -> AppResult<Vec<BrowserDownloadRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, profile_id, url, storage_rel_path, filename, mime_type, size_bytes, status, error_message, started_at, ended_at
             FROM browser_downloads WHERE profile_id = ?1 ORDER BY started_at DESC LIMIT 50",
        )?;
        let rows = stmt.query_map(params![profile_id], |r| {
            Ok(BrowserDownloadRecord {
                id: r.get(0)?,
                profile_id: r.get(1)?,
                url: r.get(2)?,
                storage_rel_path: r.get(3)?,
                filename: r.get(4)?,
                mime_type: r.get(5)?,
                size_bytes: r.get(6)?,
                status: r.get(7)?,
                error_message: r.get(8)?,
                started_at: r.get(9)?,
                ended_at: r.get(10)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Fetches a real web page over HTTP(S), extracts title, links, form fields, and text,
    /// and wraps untrusted content with `frame_untrusted`.
    pub async fn extract_page_dom(
        &self,
        profile_id: &str,
        raw_url: &str,
    ) -> AppResult<ExtractedPageData> {
        let parsed = self.validate_navigation_url(profile_id, raw_url)?;
        let client = build_http_client(Duration::from_secs(20))?;
        let resp = client
            .get(parsed.clone())
            .send()
            .await
            .map_err(|e| AppError::network(format!("Failed to fetch page: {e}")))?;
        let status_code = resp.status().as_u16();
        let html = resp
            .text()
            .await
            .map_err(|e| AppError::network(format!("Failed to read response body: {e}")))?;

        let title = TITLE_RE
            .captures(&html)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| parsed.to_string());

        let mut links = Vec::new();
        for cap in LINK_RE.captures_iter(&html).take(40) {
            let href = cap[1].trim().to_owned();
            let text = TAG_RE.replace_all(&cap[2], " ").trim().to_owned();
            if !href.is_empty() && !href.to_ascii_lowercase().starts_with("javascript:") {
                links.push(ExtractedLink {
                    text: if text.is_empty() { href.clone() } else { text },
                    href,
                });
            }
        }

        let mut form_fields = Vec::new();
        for cap in INPUT_RE.captures_iter(&html).take(30) {
            let attrs = &cap[1];
            let name = ATTR_NAME_RE
                .captures(attrs)
                .map(|c| c[1].to_owned())
                .unwrap_or_else(|| "unnamed".to_owned());
            let input_type = ATTR_TYPE_RE
                .captures(attrs)
                .map(|c| c[1].to_owned())
                .unwrap_or_else(|| "text".to_owned());
            let placeholder = ATTR_PLACEHOLDER_RE.captures(attrs).map(|c| c[1].to_owned());
            form_fields.push(ExtractedFormField {
                name,
                input_type,
                placeholder,
            });
        }

        let no_scripts = SCRIPT_STYLE_RE.replace_all(&html, " ");
        let plain = TAG_RE.replace_all(&no_scripts, " ");
        let collapsed: String = plain.split_whitespace().collect::<Vec<_>>().join(" ");
        let text_excerpt: String = collapsed.chars().take(4000).collect();
        let framed = frame_untrusted("web_page", parsed.as_str(), &text_excerpt);

        let _ = self.record_history(profile_id, parsed.as_str(), &title);
        let _ = self.audit.append(AuditEntryInput {
            actor_type: "system".to_owned(),
            actor_id: Some(profile_id.to_owned()),
            run_id: None,
            domain: "browser".to_owned(),
            action: "extract_dom".to_owned(),
            resource: parsed.to_string(),
            decision: "allow".to_owned(),
            approval_id: None,
            rule_id: None,
            tainted: true,
            summary: format!(
                "Extracted DOM from {} ({} links, {} fields)",
                parsed,
                links.len(),
                form_fields.len()
            ),
            outcome: "ok".to_owned(),
            error_code: None,
        });

        Ok(ExtractedPageData {
            url: parsed.to_string(),
            status_code,
            title,
            text_excerpt,
            framed_text: framed.wrapped,
            links,
            form_fields,
            fetched_at: Utc::now().to_rfc3339(),
        })
    }

    /// Requests approval before submitting a form to an external URL.
    pub fn request_form_submit_approval(
        &self,
        profile_id: &str,
        raw_url: &str,
        field_names: &[String],
    ) -> AppResult<String> {
        let parsed = self.validate_navigation_url(profile_id, raw_url)?;
        let req = self.approvals.create(CreateApprovalRequest {
            category: ApprovalCategory::SharingPrivateInfo,
            actor_type: "system".to_owned(),
            actor_id: Some(profile_id.to_owned()),
            run_id: None,
            domain: PermissionDomain::Browser,
            action: "submit_form".to_owned(),
            resource: parsed.to_string(),
            payload_summary: json!({ "url": parsed.as_str(), "fields": field_names }),
            tainted: true,
            ttl_seconds: Some(600),
        })?;
        self.events.publish(DomainEvent::Custom {
            topic: "browser_approval_requested".to_owned(),
            data: json!({ "approval_id": req.id, "url": parsed.as_str() }),
        });
        Ok(req.id)
    }

    /// Downloads a URL into `$APP_DATA/attachments/` and records it in `browser_downloads`.
    pub async fn download_url(
        &self,
        profile_id: &str,
        raw_url: &str,
    ) -> AppResult<BrowserDownloadRecord> {
        let parsed = self.validate_navigation_url(profile_id, raw_url)?;
        let id = Uuid::now_v7().to_string();
        let started_at = Utc::now().to_rfc3339();
        let filename = parsed
            .path_segments()
            .and_then(|mut s| s.next_back())
            .filter(|s| !s.is_empty())
            .unwrap_or("download.bin")
            .to_owned();

        let client = build_http_client(Duration::from_secs(30))?;
        let resp = client
            .get(parsed.clone())
            .send()
            .await
            .map_err(|e| AppError::network(format!("Download failed: {e}")))?;
        let mime = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| AppError::network(format!("Failed reading download stream: {e}")))?;
        if bytes.len() > 25 * 1024 * 1024 {
            return Err(AppError::validation("Download exceeds 25 MB safety limit"));
        }
        let rel = format!("dl_{id}_{}", filename.replace(['/', '\\', ' '], "_"));
        self.files.write_atomic("attachments", &rel, &bytes)?;
        let ended_at = Utc::now().to_rfc3339();
        let size_bytes = bytes.len() as i64;

        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO browser_downloads (id, profile_id, url, storage_rel_path, filename, mime_type, size_bytes, status, error_message, started_at, ended_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'completed', NULL, ?8, ?9)",
            params![id, profile_id, parsed.as_str(), rel, filename, mime, size_bytes, started_at, ended_at],
        )?;
        Ok(BrowserDownloadRecord {
            id,
            profile_id: profile_id.to_owned(),
            url: parsed.to_string(),
            storage_rel_path: Some(rel),
            filename,
            mime_type: mime,
            size_bytes,
            status: "completed".to_owned(),
            error_message: None,
            started_at,
            ended_at: Some(ended_at),
        })
    }
}

fn map_profile_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<BrowserProfileRecord> {
    let cdp: i32 = r.get(3)?;
    let allow_s: String = r.get(5)?;
    let deny_s: String = r.get(6)?;
    Ok(BrowserProfileRecord {
        id: r.get(0)?,
        name: r.get(1)?,
        storage_rel_path: r.get(2)?,
        is_external_cdp: cdp != 0,
        cdp_endpoint: r.get(4)?,
        allowed_domains: serde_json::from_str(&allow_s).unwrap_or_default(),
        denied_domains: serde_json::from_str(&deny_s).unwrap_or_default(),
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
    })
}
