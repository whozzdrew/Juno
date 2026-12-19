use crate::db::Database;
use crate::error::{AppError, AppResult};
use chrono::Utc;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostKind {
    Estimated,
    Confirmed,
    Unknown,
}

impl CostKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Estimated => "estimated",
            Self::Confirmed => "confirmed",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordUsageEvent {
    pub project_id: Option<String>,
    pub conversation_id: Option<String>,
    pub agent_id: Option<String>,
    pub swarm_id: Option<String>,
    pub chain_run_id: Option<String>,
    pub workflow_run_id: Option<String>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub operation_type: String,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cached_tokens: i64,
    pub latency_ms: Option<i64>,
    pub duration_ms: Option<i64>,
    pub cost_usd: Option<f64>,
    pub cost_kind: CostKind,
    pub status: String,
    pub error_code: Option<String>,
    pub tool_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderUsageRow {
    pub provider_id: String,
    pub model_id: String,
    pub event_count: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub confirmed_cost_usd: f64,
    pub estimated_cost_usd: f64,
    pub unknown_cost_events: u64,
    pub avg_latency_ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsSummary {
    pub total_events: u64,
    pub succeeded_events: u64,
    pub failed_events: u64,
    pub cancelled_events: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cached_tokens: u64,
    pub confirmed_cost_usd: f64,
    pub estimated_cost_usd: f64,
    pub unknown_cost_events: u64,
    pub avg_latency_ms: Option<f64>,
    pub by_provider_model: Vec<ProviderUsageRow>,
}

/// Real SQL-backed usage analytics service (zero fabricated rows or placeholder numbers).
#[derive(Clone)]
pub struct AnalyticsService {
    db: Database,
}

impl AnalyticsService {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn record(&self, event: RecordUsageEvent) -> AppResult<String> {
        if event.input_tokens < 0 || event.output_tokens < 0 || event.cached_tokens < 0 {
            return Err(AppError::validation("Token counts cannot be negative"));
        }
        if !matches!(event.status.as_str(), "ok" | "error" | "cancelled") {
            return Err(AppError::validation("Invalid usage event status"));
        }
        let id = Uuid::now_v7().to_string();
        let ts = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO usage_events (
                id, ts, project_id, conversation_id, agent_id, swarm_id, chain_run_id, workflow_run_id,
                provider_id, model_id, operation_type, input_tokens, output_tokens, cached_tokens,
                latency_ms, duration_ms, cost_usd, cost_kind, status, error_code, tool_name
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)",
            params![
                id,
                ts,
                event.project_id,
                event.conversation_id,
                event.agent_id,
                event.swarm_id,
                event.chain_run_id,
                event.workflow_run_id,
                event.provider_id,
                event.model_id,
                event.operation_type,
                event.input_tokens,
                event.output_tokens,
                event.cached_tokens,
                event.latency_ms,
                event.duration_ms,
                event.cost_usd,
                event.cost_kind.as_str(),
                event.status,
                event.error_code,
                event.tool_name,
            ],
        )?;
        Ok(id)
    }

    pub fn summary(&self, since_iso: Option<&str>) -> AppResult<AnalyticsSummary> {
        let conn = self.db.lock()?;
        let since = since_iso.unwrap_or("");

        struct SummaryAgg {
            total_events: i64,
            succeeded_events: i64,
            failed_events: i64,
            cancelled_events: i64,
            input_tokens: i64,
            output_tokens: i64,
            cached_tokens: i64,
            confirmed_cost_usd: f64,
            estimated_cost_usd: f64,
            unknown_cost_events: i64,
            avg_latency_ms: Option<f64>,
        }

        let agg = conn.query_row(
            "SELECT
                COUNT(*),
                COALESCE(SUM(CASE WHEN status = 'ok' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status = 'error' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status = 'cancelled' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(input_tokens), 0),
                COALESCE(SUM(output_tokens), 0),
                COALESCE(SUM(cached_tokens), 0),
                COALESCE(SUM(CASE WHEN cost_kind = 'confirmed' THEN COALESCE(cost_usd, 0.0) ELSE 0.0 END), 0.0),
                COALESCE(SUM(CASE WHEN cost_kind = 'estimated' THEN COALESCE(cost_usd, 0.0) ELSE 0.0 END), 0.0),
                COALESCE(SUM(CASE WHEN cost_kind = 'unknown' THEN 1 ELSE 0 END), 0),
                AVG(latency_ms)
             FROM usage_events
             WHERE (?1 = '' OR ts >= ?1)",
            params![since],
            |r| {
                Ok(SummaryAgg {
                    total_events: r.get(0)?,
                    succeeded_events: r.get(1)?,
                    failed_events: r.get(2)?,
                    cancelled_events: r.get(3)?,
                    input_tokens: r.get(4)?,
                    output_tokens: r.get(5)?,
                    cached_tokens: r.get(6)?,
                    confirmed_cost_usd: r.get(7)?,
                    estimated_cost_usd: r.get(8)?,
                    unknown_cost_events: r.get(9)?,
                    avg_latency_ms: r.get(10)?,
                })
            },
        )?;
        let SummaryAgg {
            total_events,
            succeeded_events,
            failed_events,
            cancelled_events,
            input_tokens,
            output_tokens,
            cached_tokens,
            confirmed_cost_usd,
            estimated_cost_usd,
            unknown_cost_events,
            avg_latency_ms,
        } = agg;

        let mut stmt = conn.prepare(
            "SELECT
                COALESCE(provider_id, 'unassigned'),
                COALESCE(model_id, 'unassigned'),
                COUNT(*),
                COALESCE(SUM(input_tokens), 0),
                COALESCE(SUM(output_tokens), 0),
                COALESCE(SUM(CASE WHEN cost_kind = 'confirmed' THEN COALESCE(cost_usd, 0.0) ELSE 0.0 END), 0.0),
                COALESCE(SUM(CASE WHEN cost_kind = 'estimated' THEN COALESCE(cost_usd, 0.0) ELSE 0.0 END), 0.0),
                COALESCE(SUM(CASE WHEN cost_kind = 'unknown' THEN 1 ELSE 0 END), 0),
                AVG(latency_ms)
             FROM usage_events
             WHERE (?1 = '' OR ts >= ?1)
             GROUP BY COALESCE(provider_id, 'unassigned'), COALESCE(model_id, 'unassigned')
             ORDER BY COUNT(*) DESC
             LIMIT 50",
        )?;

        let rows = stmt.query_map(params![since], |r| {
            Ok(ProviderUsageRow {
                provider_id: r.get(0)?,
                model_id: r.get(1)?,
                event_count: r.get::<_, i64>(2)?.max(0) as u64,
                input_tokens: r.get::<_, i64>(3)?.max(0) as u64,
                output_tokens: r.get::<_, i64>(4)?.max(0) as u64,
                confirmed_cost_usd: r.get(5)?,
                estimated_cost_usd: r.get(6)?,
                unknown_cost_events: r.get::<_, i64>(7)?.max(0) as u64,
                avg_latency_ms: r.get(8)?,
            })
        })?;

        let mut by_provider_model = Vec::new();
        for row in rows {
            by_provider_model.push(row?);
        }

        Ok(AnalyticsSummary {
            total_events: total_events.max(0) as u64,
            succeeded_events: succeeded_events.max(0) as u64,
            failed_events: failed_events.max(0) as u64,
            cancelled_events: cancelled_events.max(0) as u64,
            input_tokens: input_tokens.max(0) as u64,
            output_tokens: output_tokens.max(0) as u64,
            cached_tokens: cached_tokens.max(0) as u64,
            confirmed_cost_usd,
            estimated_cost_usd,
            unknown_cost_events: unknown_cost_events.max(0) as u64,
            avg_latency_ms,
            by_provider_model,
        })
    }
}
