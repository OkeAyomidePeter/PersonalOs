-- 0004_add_backup_history.sql
-- Local and Telegram encrypted backup metadata (never stores secrets or passphrases).

CREATE TABLE backup_history (
    id TEXT PRIMARY KEY NOT NULL,
    created_at_ms INTEGER NOT NULL,
    destination TEXT NOT NULL CHECK (destination IN ('local', 'telegram')),
    file_name TEXT NOT NULL,
    file_size_bytes INTEGER NOT NULL CHECK (file_size_bytes >= 0),
    status TEXT NOT NULL CHECK (status IN ('success', 'failed')),
    provider_reference TEXT NULL,
    error_summary TEXT NULL
);

CREATE INDEX idx_backup_history_created
    ON backup_history (created_at_ms DESC);
