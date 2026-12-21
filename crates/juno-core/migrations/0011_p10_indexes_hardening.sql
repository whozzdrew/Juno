-- 0011_p10_indexes_hardening.sql
-- Phase 10 performance composite indexes for high-frequency operational queries.

CREATE INDEX IF NOT EXISTS idx_p10_usage_events_ts
    ON usage_events (ts DESC);

CREATE INDEX IF NOT EXISTS idx_p10_messages_conv_created
    ON messages (conversation_id, created_at);

CREATE INDEX IF NOT EXISTS idx_p10_tasks_status_due
    ON tasks (status, due_at);

CREATE INDEX IF NOT EXISTS idx_p10_research_sources_session_fetched
    ON research_sources (session_id, fetched_at);

CREATE INDEX IF NOT EXISTS idx_p10_workflow_runs_wf_started
    ON workflow_runs (workflow_id, started_at DESC);

CREATE INDEX IF NOT EXISTS idx_p10_agent_runs_agent_started
    ON agent_runs (agent_id, started_at DESC);

CREATE INDEX IF NOT EXISTS idx_p10_swarm_tasks_swarm_status
    ON swarm_tasks (swarm_id, status);

CREATE INDEX IF NOT EXISTS idx_p10_computer_actions_session_seq
    ON computer_actions (session_id, seq);
