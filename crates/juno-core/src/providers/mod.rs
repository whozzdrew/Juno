pub mod client;
pub mod types;

pub use types::{
    AddManualModelInput, CompletionRequest, CreateProviderInput, DiscoveredModel, LlmImagePart,
    LlmMessage, ModelRecord, PricingSource, ProviderHealth, ProviderKind, ProviderRecord,
    ProviderTestResult, StreamResult, UpdateProviderInput, UsageStats, is_loopback_url,
    validate_base_url,
};

use crate::credentials::{SecretStore, compute_last4};
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use crate::security::SecretRedactor;
use crate::settings::SettingsService;
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use secrecy::SecretString;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Clone)]
pub struct ProviderManager {
    db: Database,
    secrets: Arc<dyn SecretStore>,
    redactor: Arc<SecretRedactor>,
    settings: SettingsService,
    events: Arc<dyn EventBus>,
}

impl ProviderManager {
    pub fn new(
        db: Database,
        secrets: Arc<dyn SecretStore>,
        redactor: Arc<SecretRedactor>,
        settings: SettingsService,
        events: Arc<dyn EventBus>,
    ) -> Self {
        Self {
            db,
            secrets,
            redactor,
            settings,
            events,
        }
    }

    pub fn list_providers(&self) -> AppResult<Vec<ProviderRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, kind, display_name, base_url, secret_ref, secret_last4, has_secret,
                    enabled, health_status, last_latency_ms, last_checked_at, last_error, created_at, updated_at
             FROM providers ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([], map_provider_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_provider(&self, id: &str) -> AppResult<Option<ProviderRecord>> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT id, kind, display_name, base_url, secret_ref, secret_last4, has_secret,
                    enabled, health_status, last_latency_ms, last_checked_at, last_error, created_at, updated_at
             FROM providers WHERE id = ?1",
            params![id],
            map_provider_row,
        )
        .optional()
        .map_err(AppError::from)
    }

    pub fn create_provider(&self, input: CreateProviderInput) -> AppResult<ProviderRecord> {
        let display_name = input.display_name.trim();
        if display_name.is_empty() || display_name.chars().count() > 80 {
            return Err(AppError::validation(
                "Provider display name must be 1–80 characters",
            ));
        }
        let base_url = validate_base_url(input.kind, input.base_url.as_deref().unwrap_or(""))?;
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let enabled = input.enabled.unwrap_or(true);

        let mut secret_ref = None;
        let mut secret_last4 = None;
        let mut has_secret = false;

        if let Some(raw_key) = input.api_key.as_deref().map(str::trim)
            && !raw_key.is_empty()
        {
            let key_ref = format!("provider_key:{id}");
            let secret = SecretString::from(raw_key.to_owned());
            self.secrets.set(&key_ref, &secret)?;
            self.redactor.register_secret(&secret);
            secret_ref = Some(key_ref);
            secret_last4 = compute_last4(raw_key);
            has_secret = true;
        } else if input.kind.requires_api_key() {
            return Err(AppError::validation(format!(
                "{} requires an API key (stored strictly in OS Keychain).",
                input.kind.label()
            )));
        }

        let conn = self.db.lock()?;
        if let Err(err) = conn.execute(
            "INSERT INTO providers (
                id, kind, display_name, base_url, secret_ref, secret_last4, has_secret,
                enabled, health_status, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'unknown', ?9, ?9)",
            params![
                id,
                input.kind.as_str(),
                display_name,
                base_url,
                secret_ref,
                secret_last4,
                i32::from(has_secret),
                i32::from(enabled),
                now,
            ],
        ) {
            drop(conn);
            if let Some(ref kr) = secret_ref {
                let _ = self.secrets.delete(kr);
            }
            return Err(AppError::from(err));
        }
        drop(conn);

        self.events.publish(DomainEvent::Custom {
            topic: "providers_updated".to_owned(),
            data: serde_json::json!({ "provider_id": id }),
        });

        self.get_provider(&id)?
            .ok_or_else(|| AppError::internal("Created provider missing"))
    }

    pub fn update_provider(&self, input: UpdateProviderInput) -> AppResult<ProviderRecord> {
        let existing = self
            .get_provider(&input.id)?
            .ok_or_else(|| AppError::not_found(format!("Provider '{}' not found", input.id)))?;

        let display_name = match input.display_name {
            Some(ref n) => {
                let trimmed = n.trim();
                if trimmed.is_empty() || trimmed.chars().count() > 80 {
                    return Err(AppError::validation(
                        "Provider display name must be 1–80 characters",
                    ));
                }
                trimmed.to_owned()
            }
            None => existing.display_name.clone(),
        };

        let base_url = match input.base_url {
            Some(ref u) => validate_base_url(existing.kind, u)?,
            None => existing
                .base_url
                .clone()
                .unwrap_or_else(|| existing.kind.default_base_url().to_owned()),
        };

        let enabled = input.enabled.unwrap_or(existing.enabled);
        let mut secret_ref = existing.secret_ref.clone();
        let mut secret_last4 = existing.secret_last4.clone();
        let mut has_secret = existing.has_secret;

        if input.clear_api_key.unwrap_or(false) {
            if let Some(ref kr) = existing.secret_ref {
                if let Ok(Some(old)) = self.secrets.get_internal(kr) {
                    self.redactor
                        .unregister_secret(secrecy::ExposeSecret::expose_secret(&old));
                }
                self.secrets.delete(kr)?;
            }
            secret_ref = None;
            secret_last4 = None;
            has_secret = false;
        } else if let Some(raw_key) = input.api_key.as_deref().map(str::trim)
            && !raw_key.is_empty()
        {
            let kr = existing
                .secret_ref
                .clone()
                .unwrap_or_else(|| format!("provider_key:{}", existing.id));
            let secret = SecretString::from(raw_key.to_owned());
            self.secrets.set(&kr, &secret)?;
            self.redactor.register_secret(&secret);
            secret_ref = Some(kr);
            secret_last4 = compute_last4(raw_key);
            has_secret = true;
        }

        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE providers
             SET display_name = ?1, base_url = ?2, secret_ref = ?3, secret_last4 = ?4,
                 has_secret = ?5, enabled = ?6, updated_at = ?7
             WHERE id = ?8",
            params![
                display_name,
                base_url,
                secret_ref,
                secret_last4,
                i32::from(has_secret),
                i32::from(enabled),
                now,
                input.id,
            ],
        )?;
        drop(conn);

        self.events.publish(DomainEvent::Custom {
            topic: "providers_updated".to_owned(),
            data: serde_json::json!({ "provider_id": input.id }),
        });

        self.get_provider(&input.id)?
            .ok_or_else(|| AppError::internal("Updated provider missing"))
    }

    pub fn delete_provider(&self, id: &str) -> AppResult<()> {
        let existing = self
            .get_provider(id)?
            .ok_or_else(|| AppError::not_found(format!("Provider '{id}' not found")))?;

        if let Some(ref kr) = existing.secret_ref {
            if let Ok(Some(old)) = self.secrets.get_internal(kr) {
                self.redactor
                    .unregister_secret(secrecy::ExposeSecret::expose_secret(&old));
            }
            let _ = self.secrets.delete(kr);
        }

        let conn = self.db.lock()?;
        conn.execute("DELETE FROM providers WHERE id = ?1", params![id])?;
        drop(conn);

        self.events.publish(DomainEvent::Custom {
            topic: "providers_updated".to_owned(),
            data: serde_json::json!({ "provider_id": id }),
        });
        Ok(())
    }

    pub fn list_models(&self, provider_id: Option<&str>) -> AppResult<Vec<ModelRecord>> {
        let conn = self.db.lock()?;
        let mut out = Vec::new();
        if let Some(pid) = provider_id {
            let mut stmt = conn.prepare(
                "SELECT id, provider_id, model_key, display_name, context_window, supports_tools,
                        supports_vision, supports_reasoning, supports_streaming, supports_structured_output,
                        input_cost_per_mtok, output_cost_per_mtok, pricing_source, is_manual, is_default,
                        enabled, discovered_at
                 FROM models WHERE provider_id = ?1 ORDER BY is_default DESC, display_name ASC",
            )?;
            for r in stmt.query_map(params![pid], map_model_row)? {
                out.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, provider_id, model_key, display_name, context_window, supports_tools,
                        supports_vision, supports_reasoning, supports_streaming, supports_structured_output,
                        input_cost_per_mtok, output_cost_per_mtok, pricing_source, is_manual, is_default,
                        enabled, discovered_at
                 FROM models ORDER BY is_default DESC, display_name ASC",
            )?;
            for r in stmt.query_map([], map_model_row)? {
                out.push(r?);
            }
        }
        Ok(out)
    }

    pub fn get_model(&self, model_id: &str) -> AppResult<Option<ModelRecord>> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT id, provider_id, model_key, display_name, context_window, supports_tools,
                    supports_vision, supports_reasoning, supports_streaming, supports_structured_output,
                    input_cost_per_mtok, output_cost_per_mtok, pricing_source, is_manual, is_default,
                    enabled, discovered_at
             FROM models WHERE id = ?1",
            params![model_id],
            map_model_row,
        )
        .optional()
        .map_err(AppError::from)
    }

    pub fn add_manual_model(&self, input: AddManualModelInput) -> AppResult<ModelRecord> {
        let key = input.model_key.trim();
        let name = input.display_name.trim();
        if key.is_empty() || name.is_empty() {
            return Err(AppError::validation(
                "Model ID and display name are required",
            ));
        }
        if input
            .input_cost_per_mtok
            .is_some_and(|v| !v.is_finite() || v < 0.0)
            || input
                .output_cost_per_mtok
                .is_some_and(|v| !v.is_finite() || v < 0.0)
        {
            return Err(AppError::validation(
                "Model pricing must be non-negative finite numbers",
            ));
        }
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let source = if input.input_cost_per_mtok.is_some() || input.output_cost_per_mtok.is_some()
        {
            PricingSource::Manual
        } else {
            PricingSource::Unknown
        };
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO models (
                id, provider_id, model_key, display_name, context_window, supports_tools,
                supports_vision, supports_reasoning, supports_streaming, supports_structured_output,
                input_cost_per_mtok, output_cost_per_mtok, pricing_source, is_manual, is_default,
                enabled, discovered_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 1, 0, 1, ?14)
             ON CONFLICT(provider_id, model_key) DO UPDATE SET
                display_name = excluded.display_name,
                context_window = excluded.context_window,
                supports_tools = excluded.supports_tools,
                supports_vision = excluded.supports_vision,
                supports_reasoning = excluded.supports_reasoning,
                supports_streaming = excluded.supports_streaming,
                supports_structured_output = excluded.supports_structured_output,
                input_cost_per_mtok = excluded.input_cost_per_mtok,
                output_cost_per_mtok = excluded.output_cost_per_mtok,
                pricing_source = excluded.pricing_source,
                enabled = 1",
            params![
                id,
                input.provider_id,
                key,
                name,
                input.context_window,
                i32::from(input.supports_tools),
                i32::from(input.supports_vision),
                i32::from(input.supports_reasoning),
                i32::from(input.supports_streaming),
                i32::from(input.supports_structured_output),
                input.input_cost_per_mtok,
                input.output_cost_per_mtok,
                source.as_str(),
                now,
            ],
        )?;
        let actual_id: String = conn.query_row(
            "SELECT id FROM models WHERE provider_id = ?1 AND model_key = ?2",
            params![input.provider_id, key],
            |r| r.get(0),
        )?;
        drop(conn);
        self.get_model(&actual_id)?
            .ok_or_else(|| AppError::internal("Manual model missing after insert"))
    }

    pub fn set_default_model(&self, model_id: &str) -> AppResult<()> {
        let mut conn = self.db.lock()?;
        let tx = conn.transaction()?;
        let exists: Option<String> = tx
            .query_row(
                "SELECT id FROM models WHERE id = ?1",
                params![model_id],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_none() {
            return Err(AppError::not_found(format!("Model '{model_id}' not found")));
        }
        tx.execute("UPDATE models SET is_default = 0", [])?;
        tx.execute(
            "UPDATE models SET is_default = 1 WHERE id = ?1",
            params![model_id],
        )?;
        tx.execute(
            "UPDATE router_config SET default_model_id = ?1, updated_at = ?2 WHERE id = 1",
            params![model_id, Utc::now().to_rfc3339()],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_model(&self, model_id: &str) -> AppResult<()> {
        let conn = self.db.lock()?;
        conn.execute("DELETE FROM models WHERE id = ?1", params![model_id])?;
        Ok(())
    }

    pub fn enforce_network_policy(&self, base_url: &str) -> AppResult<()> {
        let privacy = self.settings.load()?.privacy;
        if privacy.local_only_mode && !is_loopback_url(base_url) {
            return Err(AppError::permission_denied(
                "Local-only mode is enabled in Settings → Privacy. Outbound cloud provider requests are blocked; disable Local-only mode or use a local endpoint (e.g. Ollama on 127.0.0.1).",
            ));
        }
        Ok(())
    }

    pub fn load_api_key(&self, provider: &ProviderRecord) -> AppResult<Option<SecretString>> {
        let Some(ref kr) = provider.secret_ref else {
            return Ok(None);
        };
        let secret = self.secrets.get_internal(kr)?;
        if let Some(ref s) = secret {
            self.redactor.register_secret(s);
        }
        Ok(secret)
    }

    pub async fn test_and_discover(&self, provider_id: &str) -> AppResult<ProviderTestResult> {
        let provider = self
            .get_provider(provider_id)?
            .ok_or_else(|| AppError::not_found(format!("Provider '{provider_id}' not found")))?;
        let base_url = provider
            .base_url
            .clone()
            .unwrap_or_else(|| provider.kind.default_base_url().to_owned());

        if let Err(err) = self.enforce_network_policy(&base_url) {
            self.record_health(
                provider_id,
                ProviderHealth::Offline,
                None,
                Some(&err.message),
            )?;
            return Ok(ProviderTestResult {
                provider_id: provider_id.to_owned(),
                health_status: ProviderHealth::Offline,
                latency_ms: None,
                discovered_models: 0,
                error: Some(err.message),
            });
        }

        let api_key = self.load_api_key(&provider)?;
        if provider.kind.requires_api_key() && api_key.is_none() {
            let msg = format!(
                "{} API key is missing from OS Keychain.",
                provider.kind.label()
            );
            self.record_health(provider_id, ProviderHealth::AuthError, None, Some(&msg))?;
            return Ok(ProviderTestResult {
                provider_id: provider_id.to_owned(),
                health_status: ProviderHealth::AuthError,
                latency_ms: None,
                discovered_models: 0,
                error: Some(msg),
            });
        }

        match client::discover_models(provider.kind, &base_url, api_key.as_ref(), &self.redactor)
            .await
        {
            Ok((discovered, latency_ms)) => {
                let count = discovered.len();
                self.upsert_discovered_models(provider_id, &discovered)?;
                self.record_health(provider_id, ProviderHealth::Healthy, Some(latency_ms), None)?;
                Ok(ProviderTestResult {
                    provider_id: provider_id.to_owned(),
                    health_status: ProviderHealth::Healthy,
                    latency_ms: Some(latency_ms),
                    discovered_models: count,
                    error: None,
                })
            }
            Err(err) => {
                let health = match err.code {
                    crate::error::ErrorCode::PermissionDenied => ProviderHealth::AuthError,
                    crate::error::ErrorCode::RateLimited => ProviderHealth::Degraded,
                    _ => ProviderHealth::Offline,
                };
                self.record_health(provider_id, health, None, Some(&err.message))?;
                Ok(ProviderTestResult {
                    provider_id: provider_id.to_owned(),
                    health_status: health,
                    latency_ms: None,
                    discovered_models: 0,
                    error: Some(err.message),
                })
            }
        }
    }

    pub async fn stream_chat<F>(
        &self,
        provider_id: &str,
        req: &CompletionRequest,
        cancel: &CancellationToken,
        on_delta: F,
    ) -> AppResult<StreamResult>
    where
        F: FnMut(&str),
    {
        let provider = self
            .get_provider(provider_id)?
            .ok_or_else(|| AppError::not_found(format!("Provider '{provider_id}' not found")))?;
        if !provider.enabled {
            return Err(AppError::provider_not_configured(format!(
                "Provider '{}' is disabled.",
                provider.display_name
            )));
        }
        let base_url = provider
            .base_url
            .clone()
            .unwrap_or_else(|| provider.kind.default_base_url().to_owned());
        self.enforce_network_policy(&base_url)?;
        let api_key = self.load_api_key(&provider)?;
        client::stream_completion(
            provider.kind,
            &base_url,
            api_key.as_ref(),
            req,
            cancel,
            &self.redactor,
            on_delta,
        )
        .await
    }

    fn record_health(
        &self,
        provider_id: &str,
        status: ProviderHealth,
        latency_ms: Option<i64>,
        error: Option<&str>,
    ) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let safe_err = error.map(|e| self.redactor.redact(e));
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE providers
             SET health_status = ?1, last_latency_ms = ?2, last_checked_at = ?3,
                 last_error = ?4, updated_at = ?3
             WHERE id = ?5",
            params![status.as_str(), latency_ms, now, safe_err, provider_id],
        )?;
        Ok(())
    }

    fn upsert_discovered_models(
        &self,
        provider_id: &str,
        models: &[DiscoveredModel],
    ) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let mut conn = self.db.lock()?;
        let tx = conn.transaction()?;
        for m in models {
            let id = Uuid::now_v7().to_string();
            tx.execute(
                "INSERT INTO models (
                    id, provider_id, model_key, display_name, context_window, supports_tools,
                    supports_vision, supports_reasoning, supports_streaming, supports_structured_output,
                    input_cost_per_mtok, output_cost_per_mtok, pricing_source, is_manual, is_default,
                    enabled, discovered_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 0, 0, 1, ?14)
                 ON CONFLICT(provider_id, model_key) DO UPDATE SET
                    display_name = excluded.display_name,
                    context_window = COALESCE(excluded.context_window, models.context_window),
                    supports_tools = CASE WHEN models.is_manual = 1 THEN models.supports_tools ELSE excluded.supports_tools END,
                    supports_vision = CASE WHEN models.is_manual = 1 THEN models.supports_vision ELSE excluded.supports_vision END,
                    supports_reasoning = CASE WHEN models.is_manual = 1 THEN models.supports_reasoning ELSE excluded.supports_reasoning END,
                    input_cost_per_mtok = COALESCE(excluded.input_cost_per_mtok, models.input_cost_per_mtok),
                    output_cost_per_mtok = COALESCE(excluded.output_cost_per_mtok, models.output_cost_per_mtok),
                    pricing_source = CASE WHEN models.pricing_source = 'manual' THEN 'manual' ELSE excluded.pricing_source END,
                    discovered_at = excluded.discovered_at",
                params![
                    id,
                    provider_id,
                    m.model_key,
                    m.display_name,
                    m.context_window,
                    i32::from(m.supports_tools),
                    i32::from(m.supports_vision),
                    i32::from(m.supports_reasoning),
                    i32::from(m.supports_streaming),
                    i32::from(m.supports_structured_output),
                    m.input_cost_per_mtok,
                    m.output_cost_per_mtok,
                    m.pricing_source.as_str(),
                    now,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn estimate_cost(
        &self,
        model: &ModelRecord,
        input_tokens: i64,
        output_tokens: i64,
        confirmed: Option<f64>,
    ) -> (Option<f64>, crate::analytics::CostKind) {
        if let Some(c) = confirmed
            && c.is_finite()
            && c >= 0.0
        {
            return (Some(c), crate::analytics::CostKind::Confirmed);
        }
        if let (Some(in_rate), Some(out_rate)) =
            (model.input_cost_per_mtok, model.output_cost_per_mtok)
        {
            let cost = ((input_tokens.max(0) as f64) * in_rate
                + (output_tokens.max(0) as f64) * out_rate)
                / 1_000_000.0;
            if cost.is_finite() && cost >= 0.0 {
                return (Some(cost), crate::analytics::CostKind::Estimated);
            }
        }
        (None, crate::analytics::CostKind::Unknown)
    }
}

fn map_provider_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProviderRecord> {
    let kind_raw: String = row.get(1)?;
    let kind = ProviderKind::parse(&kind_raw).unwrap_or(ProviderKind::CustomOpenai);
    let has_secret_i: i32 = row.get(6)?;
    let enabled_i: i32 = row.get(7)?;
    let health_raw: String = row.get(8)?;
    Ok(ProviderRecord {
        id: row.get(0)?,
        kind,
        display_name: row.get(2)?,
        base_url: row.get(3)?,
        secret_ref: row.get(4)?,
        secret_last4: row.get(5)?,
        has_secret: has_secret_i != 0,
        enabled: enabled_i != 0,
        health_status: ProviderHealth::parse(&health_raw),
        last_latency_ms: row.get(9)?,
        last_checked_at: row.get(10)?,
        last_error: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

fn map_model_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ModelRecord> {
    let source_raw: String = row.get(12)?;
    Ok(ModelRecord {
        id: row.get(0)?,
        provider_id: row.get(1)?,
        model_key: row.get(2)?,
        display_name: row.get(3)?,
        context_window: row.get(4)?,
        supports_tools: row.get::<_, i32>(5)? != 0,
        supports_vision: row.get::<_, i32>(6)? != 0,
        supports_reasoning: row.get::<_, i32>(7)? != 0,
        supports_streaming: row.get::<_, i32>(8)? != 0,
        supports_structured_output: row.get::<_, i32>(9)? != 0,
        input_cost_per_mtok: row.get(10)?,
        output_cost_per_mtok: row.get(11)?,
        pricing_source: PricingSource::parse(&source_raw),
        is_manual: row.get::<_, i32>(13)? != 0,
        is_default: row.get::<_, i32>(14)? != 0,
        enabled: row.get::<_, i32>(15)? != 0,
        discovered_at: row.get(16)?,
    })
}
