use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::providers::{
    ModelRecord, ProviderHealth, ProviderKind, ProviderManager, is_loopback_url,
};
use crate::settings::SettingsService;
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouterConfig {
    pub default_model_id: Option<String>,
    pub fallback_chain: Vec<String>,
    pub prefer_local: bool,
    pub max_cost_per_mtok: Option<f64>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RouteRequest {
    pub preferred_model_id: Option<String>,
    pub required_context_tokens: Option<i64>,
    pub require_tools: bool,
    pub require_vision: bool,
    pub require_reasoning: bool,
    pub exclude_model_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteDecision {
    pub provider_id: String,
    pub model_id: String,
    pub model_key: String,
    pub display_name: String,
    pub is_fallback: bool,
    pub reason: String,
}

#[derive(Clone)]
pub struct ModelRouter {
    db: Database,
    providers: ProviderManager,
    settings: SettingsService,
}

impl ModelRouter {
    pub fn new(db: Database, providers: ProviderManager, settings: SettingsService) -> Self {
        Self {
            db,
            providers,
            settings,
        }
    }

    pub fn get_config(&self) -> AppResult<RouterConfig> {
        let conn = self.db.lock()?;
        let row = conn
            .query_row(
                "SELECT default_model_id, fallback_chain_json, prefer_local, max_cost_per_mtok, updated_at
                 FROM router_config WHERE id = 1",
                [],
                |r| {
                    let chain_json: String = r.get(1)?;
                    let prefer_local: i32 = r.get(2)?;
                    Ok(RouterConfig {
                        default_model_id: r.get(0)?,
                        fallback_chain: serde_json::from_str(&chain_json).unwrap_or_default(),
                        prefer_local: prefer_local != 0,
                        max_cost_per_mtok: r.get(3)?,
                        updated_at: r.get(4)?,
                    })
                },
            )
            .optional()?;
        Ok(row.unwrap_or_else(|| RouterConfig {
            default_model_id: None,
            fallback_chain: Vec::new(),
            prefer_local: false,
            max_cost_per_mtok: None,
            updated_at: Utc::now().to_rfc3339(),
        }))
    }

    pub fn save_config(
        &self,
        default_model_id: Option<String>,
        fallback_chain: Vec<String>,
        prefer_local: bool,
        max_cost_per_mtok: Option<f64>,
    ) -> AppResult<RouterConfig> {
        if max_cost_per_mtok.is_some_and(|v| !v.is_finite() || v < 0.0) {
            return Err(AppError::validation(
                "max_cost_per_mtok must be a non-negative finite number",
            ));
        }
        let now = Utc::now().to_rfc3339();
        let chain_json = serde_json::to_string(&fallback_chain)?;
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE router_config
             SET default_model_id = ?1, fallback_chain_json = ?2, prefer_local = ?3,
                 max_cost_per_mtok = ?4, updated_at = ?5
             WHERE id = 1",
            params![
                default_model_id,
                chain_json,
                i32::from(prefer_local),
                max_cost_per_mtok,
                now
            ],
        )?;
        drop(conn);
        self.get_config()
    }

    /// Selects the best enabled model satisfying hard capability, budget, and local-only constraints.
    pub fn select(&self, req: &RouteRequest) -> AppResult<RouteDecision> {
        let cfg = self.get_config()?;
        let privacy = self.settings.load()?.privacy;
        let providers = self.providers.list_providers()?;
        let models = self.providers.list_models(None)?;

        if models.is_empty() {
            return Err(AppError::provider_not_configured(
                "No models are configured yet. Add an AI provider and discover or add a model in Settings → AI Providers.",
            ));
        }

        let satisfies = |m: &ModelRecord, is_explicit: bool| -> Result<(), String> {
            if !m.enabled {
                return Err("model disabled".to_owned());
            }
            if req.exclude_model_ids.contains(&m.id) {
                return Err("excluded after prior failure".to_owned());
            }
            let Some(p) = providers.iter().find(|p| p.id == m.provider_id) else {
                return Err("provider missing".to_owned());
            };
            if !p.enabled {
                return Err("provider disabled".to_owned());
            }
            let url = p
                .base_url
                .as_deref()
                .unwrap_or_else(|| p.kind.default_base_url());
            if privacy.local_only_mode && !is_loopback_url(url) {
                return Err("blocked by Local-only mode".to_owned());
            }
            if !is_explicit && matches!(p.health_status, ProviderHealth::AuthError) {
                return Err("provider auth error".to_owned());
            }
            if req.require_vision && !m.supports_vision {
                return Err("does not support vision/images".to_owned());
            }
            if req.require_tools && !m.supports_tools {
                return Err("does not support tool calling".to_owned());
            }
            if req.require_reasoning && !m.supports_reasoning {
                return Err("does not support reasoning mode".to_owned());
            }
            if let Some(min_ctx) = req.required_context_tokens
                && let Some(ctx) = m.context_window
                && ctx < min_ctx
            {
                return Err(format!("context window {ctx} < required {min_ctx}"));
            }
            if !is_explicit
                && let Some(max_cost) = cfg.max_cost_per_mtok
                && let Some(out_cost) = m.output_cost_per_mtok
                && out_cost > max_cost
            {
                return Err(format!("output cost {out_cost} > budget {max_cost}"));
            }
            Ok(())
        };

        // 1. Honor explicit requested model if viable.
        if let Some(ref pref_id) = req.preferred_model_id
            && let Some(m) = models.iter().find(|m| &m.id == pref_id)
        {
            match satisfies(m, true) {
                Ok(()) => {
                    return Ok(RouteDecision {
                        provider_id: m.provider_id.clone(),
                        model_id: m.id.clone(),
                        model_key: m.model_key.clone(),
                        display_name: m.display_name.clone(),
                        is_fallback: false,
                        reason: "Selected explicitly by user/conversation".to_owned(),
                    });
                }
                Err(why) => {
                    // Explicit model unavailable/excluded — continue to fallback chain.
                    let _ = why;
                }
            }
        }

        // 2. Try default model if not excluded.
        if let Some(ref def_id) = cfg.default_model_id
            && let Some(m) = models.iter().find(|m| &m.id == def_id)
            && satisfies(m, false).is_ok()
        {
            let is_fallback = req.preferred_model_id.is_some();
            return Ok(RouteDecision {
                provider_id: m.provider_id.clone(),
                model_id: m.id.clone(),
                model_key: m.model_key.clone(),
                display_name: m.display_name.clone(),
                is_fallback,
                reason: if is_fallback {
                    "Fallback to configured default model".to_owned()
                } else {
                    "Routed to configured default model".to_owned()
                },
            });
        }

        // 3. Try configured fallback chain in order.
        for fb_id in &cfg.fallback_chain {
            if let Some(m) = models.iter().find(|m| &m.id == fb_id)
                && satisfies(m, false).is_ok()
            {
                return Ok(RouteDecision {
                    provider_id: m.provider_id.clone(),
                    model_id: m.id.clone(),
                    model_key: m.model_key.clone(),
                    display_name: m.display_name.clone(),
                    is_fallback: true,
                    reason: "Routed via fallback chain".to_owned(),
                });
            }
        }

        // 4. Score all viable models honestly by health, local preference, latency, and default flag.
        let mut candidates: Vec<(&ModelRecord, i64, String)> = Vec::new();
        for m in &models {
            if satisfies(m, false).is_err() {
                continue;
            }
            let Some(p) = providers.iter().find(|p| p.id == m.provider_id) else {
                continue;
            };
            let mut score = 0i64;
            let mut notes = Vec::new();
            if m.is_default {
                score += 100;
                notes.push("default");
            }
            if p.health_status == ProviderHealth::Healthy {
                score += 50;
                notes.push("healthy");
            } else if p.health_status == ProviderHealth::Offline {
                score -= 40;
            }
            if cfg.prefer_local
                && (p.kind == ProviderKind::Ollama
                    || is_loopback_url(p.base_url.as_deref().unwrap_or("")))
            {
                score += 60;
                notes.push("local");
            }
            if let Some(lat) = p.last_latency_ms {
                score += (5_000 - lat.clamp(0, 5_000)) / 250;
            }
            if notes.is_empty() {
                notes.push("available");
            }
            candidates.push((m, score, format!("Auto-routed ({})", notes.join(", "))));
        }

        candidates.sort_by_key(|c| std::cmp::Reverse(c.1));
        if let Some((best, _, reason)) = candidates.first() {
            return Ok(RouteDecision {
                provider_id: best.provider_id.clone(),
                model_id: best.id.clone(),
                model_key: best.model_key.clone(),
                display_name: best.display_name.clone(),
                is_fallback: req.preferred_model_id.is_some() || !req.exclude_model_ids.is_empty(),
                reason: reason.clone(),
            });
        }

        Err(AppError::provider_not_configured(
            "No connected model satisfies the required capabilities, budget, or privacy settings.",
        ))
    }

    /// Returns ordered fallback candidates after a failure on `failed_model_id`.
    pub fn next_fallback(
        &self,
        req: &RouteRequest,
        failed_model_id: &str,
    ) -> AppResult<RouteDecision> {
        let mut retry_req = req.clone();
        retry_req.preferred_model_id = None;
        if !retry_req
            .exclude_model_ids
            .contains(&failed_model_id.to_owned())
        {
            retry_req.exclude_model_ids.push(failed_model_id.to_owned());
        }
        self.select(&retry_req)
    }
}
