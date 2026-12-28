-- 0003_add_engagement.sql
-- IN-CUP engagement sessions and selected factors.

CREATE TABLE engagement_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    task_label TEXT NOT NULL CHECK (length(trim(task_label)) > 0),
    objective_id TEXT NULL REFERENCES objectives (id) ON DELETE SET NULL,
    competency_id TEXT NULL REFERENCES competencies (id) ON DELETE SET NULL,
    status TEXT NOT NULL CHECK (status IN ('active', 'completed', 'partial', 'interrupted')),
    planned_duration_minutes INTEGER NULL CHECK (planned_duration_minutes BETWEEN 1 AND 1440),
    started_at_ms INTEGER NOT NULL,
    ended_at_ms INTEGER NULL,
    actual_duration_seconds INTEGER NULL CHECK (actual_duration_seconds >= 0),
    outcome_notes TEXT NULL,
    created_at_ms INTEGER NOT NULL,
    CHECK (
        (status = 'active' AND ended_at_ms IS NULL)
        OR (status <> 'active' AND ended_at_ms IS NOT NULL)
    )
);

CREATE UNIQUE INDEX idx_engagement_one_active
    ON engagement_sessions (status)
    WHERE status = 'active';

CREATE INDEX idx_engagement_sessions_status_started
    ON engagement_sessions (status, started_at_ms DESC);

CREATE TABLE engagement_session_factors (
    session_id TEXT NOT NULL REFERENCES engagement_sessions (id) ON DELETE CASCADE,
    factor_key TEXT NOT NULL CHECK (
        factor_key IN ('interest', 'novelty', 'challenge', 'urgency', 'passion')
    ),
    intervention TEXT NULL,
    helpfulness INTEGER NULL CHECK (helpfulness BETWEEN 1 AND 5),
    PRIMARY KEY (session_id, factor_key)
);

CREATE INDEX idx_engagement_factors_key_helpfulness
    ON engagement_session_factors (factor_key, helpfulness);
