-- 0005_add_onboarding_flag.sql
-- Persist whether first-run onboarding has been completed or skipped.

ALTER TABLE app_settings
    ADD COLUMN onboarding_completed INTEGER NOT NULL DEFAULT 0 CHECK (onboarding_completed IN (0, 1));
