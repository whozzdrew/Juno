use crate::db::Database;
use crate::error::{AppError, AppResult};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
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
        if event.cost_usd.is_some_and(|c| !c.is_finite() || c < 0.0) {
            return Err(AppError::validation(
                "cost_usd must be a finite non-negative number",
            ));
        }
        if event.latency_ms.is_some_and(|v| v < 0) || event.duration_ms.is_some_and(|v| v < 0) {
            return Err(AppError::validation(
                "latency_ms and duration_ms cannot be negative",
            ));
        }
        if !matches!(event.status.as_str(), "ok" | "error" | "cancelled") {
            return Err(AppError::validation("Invalid usage event status"));
        }
        let id = Uuid::now_v7().to_string();
        let ts = Utc::now().to_rfc3339_opts(SecondsFormat::Nanos, true);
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
        let trimmed = since_iso.map(str::trim).filter(|s| !s.is_empty());
        if let Some(raw) = trimmed {
            let since_utc = DateTime::parse_from_rfc3339(raw)
                .map_err(|e| {
                    AppError::validation(format!("Invalid RFC3339 since_iso timestamp: {e}"))
                })?
                .with_timezone(&Utc);
            return self.summary_since_utc(since_utc);
        }

        let conn = self.db.lock()?;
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
             FROM usage_events",
            [],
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
             GROUP BY COALESCE(provider_id, 'unassigned'), COALESCE(model_id, 'unassigned')
             ORDER BY COUNT(*) DESC
             LIMIT 50",
        )?;

        let rows = stmt.query_map([], |r| {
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
            total_events: agg.total_events.max(0) as u64,
            succeeded_events: agg.succeeded_events.max(0) as u64,
            failed_events: agg.failed_events.max(0) as u64,
            cancelled_events: agg.cancelled_events.max(0) as u64,
            input_tokens: agg.input_tokens.max(0) as u64,
            output_tokens: agg.output_tokens.max(0) as u64,
            cached_tokens: agg.cached_tokens.max(0) as u64,
            confirmed_cost_usd: agg.confirmed_cost_usd,
            estimated_cost_usd: agg.estimated_cost_usd,
            unknown_cost_events: agg.unknown_cost_events.max(0) as u64,
            avg_latency_ms: agg.avg_latency_ms,
            by_provider_model,
        })
    }

    /// Exact UTC-instant filter covering mixed `Z`, `+00:00`, arbitrary offsets, and fractional digits.
    fn summary_since_utc(&self, since_utc: DateTime<Utc>) -> AppResult<AnalyticsSummary> {
        // Wide index-friendly floor covering all valid timezone offsets (-12:00..+14:00).
        let floor = (since_utc - Duration::days(1))
            .format("%Y-%m-%d")
            .to_string();
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT
                ts,
                COALESCE(provider_id, 'unassigned'),
                COALESCE(model_id, 'unassigned'),
                input_tokens,
                output_tokens,
                cached_tokens,
                latency_ms,
                cost_usd,
                cost_kind,
                status
             FROM usage_events
             WHERE ts >= ?1",
        )?;

        struct GroupAcc {
            event_count: u64,
            input_tokens: u64,
            output_tokens: u64,
            confirmed_cost_usd: f64,
            estimated_cost_usd: f64,
            unknown_cost_events: u64,
            latency_sum: f64,
            latency_count: u64,
        }

        let mut total_events = 0u64;
        let mut succeeded_events = 0u64;
        let mut failed_events = 0u64;
        let mut cancelled_events = 0u64;
        let mut input_tokens = 0u64;
        let mut output_tokens = 0u64;
        let mut cached_tokens = 0u64;
        let mut confirmed_cost_usd = 0.0f64;
        let mut estimated_cost_usd = 0.0f64;
        let mut unknown_cost_events = 0u64;
        let mut latency_sum = 0.0f64;
        let mut latency_count = 0u64;
        let mut groups = HashMap::<(String, String), GroupAcc>::new();

        let rows = stmt.query_map(params![floor], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, Option<i64>>(6)?,
                r.get::<_, Option<f64>>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, String>(9)?,
            ))
        })?;

        for row in rows {
            let (ts_raw, prov, model, inp, outp, cached, lat, cost, cost_kind, status) = row?;
            let row_utc = DateTime::parse_from_rfc3339(ts_raw.trim())
                .map_err(|e| AppError::storage(format!("Corrupt usage_events.ts '{ts_raw}': {e}")))?
                .with_timezone(&Utc);
            if row_utc < since_utc {
                continue;
            }

            let inp_u = inp.max(0) as u64;
            let outp_u = outp.max(0) as u64;
            let cached_u = cached.max(0) as u64;
            let cost_v = cost.unwrap_or(0.0);

            total_events += 1;
            match status.as_str() {
                "ok" => succeeded_events += 1,
                "error" => failed_events += 1,
                "cancelled" => cancelled_events += 1,
                _ => {}
            }
            input_tokens = input_tokens.saturating_add(inp_u);
            output_tokens = output_tokens.saturating_add(outp_u);
            cached_tokens = cached_tokens.saturating_add(cached_u);

            let entry = groups.entry((prov, model)).or_insert(GroupAcc {
                event_count: 0,
                input_tokens: 0,
                output_tokens: 0,
                confirmed_cost_usd: 0.0,
                estimated_cost_usd: 0.0,
                unknown_cost_events: 0,
                latency_sum: 0.0,
                latency_count: 0,
            });
            entry.event_count += 1;
            entry.input_tokens = entry.input_tokens.saturating_add(inp_u);
            entry.output_tokens = entry.output_tokens.saturating_add(outp_u);

            match cost_kind.as_str() {
                "confirmed" => {
                    confirmed_cost_usd += cost_v;
                    entry.confirmed_cost_usd += cost_v;
                }
                "estimated" => {
                    estimated_cost_usd += cost_v;
                    entry.estimated_cost_usd += cost_v;
                }
                "unknown" => {
                    unknown_cost_events += 1;
                    entry.unknown_cost_events += 1;
                }
                _ => {}
            }

            if let Some(ms) = lat {
                let ms_f = ms as f64;
                latency_sum += ms_f;
                latency_count += 1;
                entry.latency_sum += ms_f;
                entry.latency_count += 1;
            }
        }

        let mut by_provider_model: Vec<ProviderUsageRow> = groups
            .into_iter()
            .map(|((provider_id, model_id), g)| ProviderUsageRow {
                provider_id,
                model_id,
                event_count: g.event_count,
                input_tokens: g.input_tokens,
                output_tokens: g.output_tokens,
                confirmed_cost_usd: g.confirmed_cost_usd,
                estimated_cost_usd: g.estimated_cost_usd,
                unknown_cost_events: g.unknown_cost_events,
                avg_latency_ms: (g.latency_count > 0)
                    .then_some(g.latency_sum / g.latency_count as f64),
            })
            .collect();
        by_provider_model.sort_by_key(|a| std::cmp::Reverse(a.event_count));
        by_provider_model.truncate(50);

        Ok(AnalyticsSummary {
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
            avg_latency_ms: (latency_count > 0).then_some(latency_sum / latency_count as f64),
            by_provider_model,
        })
    }
}
