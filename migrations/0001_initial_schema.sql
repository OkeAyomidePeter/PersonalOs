-- 0001_initial_schema.sql
-- Core schema for Personal OS: capabilities, knowledge, techniques,
-- assessments and evidence, objectives and projects, reviews, XP, settings.
-- All identifiers are canonical lowercase UUID strings. All timestamps are
-- signed UTC Unix milliseconds. User content is never seeded by migrations.

CREATE TABLE attributes (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT NULL,
    status TEXT NOT NULL CHECK (status IN ('active', 'archived')),
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    archived_at_ms INTEGER NULL
);

CREATE INDEX idx_attributes_status_order_name
    ON attributes (status, sort_order, name);

CREATE TABLE competencies (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT NULL,
    status TEXT NOT NULL CHECK (status IN ('active', 'maintenance', 'dormant', 'archived')),
    rubric_json TEXT NOT NULL DEFAULT '{"version":1,"criteria":[]}',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    archived_at_ms INTEGER NULL
);

CREATE INDEX idx_competencies_status_name
    ON competencies (status, name);

CREATE TABLE attribute_competencies (
    attribute_id TEXT NOT NULL REFERENCES attributes (id) ON DELETE CASCADE,
    competency_id TEXT NOT NULL REFERENCES competencies (id) ON DELETE CASCADE,
    created_at_ms INTEGER NOT NULL,
    PRIMARY KEY (attribute_id, competency_id)
);

CREATE INDEX idx_attribute_competencies_competency
    ON attribute_competencies (competency_id);

CREATE TABLE competency_relations (
    source_competency_id TEXT NOT NULL REFERENCES competencies (id) ON DELETE CASCADE,
    target_competency_id TEXT NOT NULL REFERENCES competencies (id) ON DELETE CASCADE,
    relation_type TEXT NOT NULL CHECK (relation_type IN ('prerequisite', 'subskill', 'related')),
    created_at_ms INTEGER NOT NULL,
    PRIMARY KEY (source_competency_id, target_competency_id, relation_type),
    CHECK (source_competency_id <> target_competency_id)
);

CREATE INDEX idx_competency_relations_target
    ON competency_relations (target_competency_id, relation_type);

CREATE TABLE knowledge_items (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    kind TEXT NOT NULL CHECK (kind IN ('discipline', 'concept', 'model', 'resource', 'note')),
    description TEXT NULL,
    body_md TEXT NULL,
    source_uri TEXT NULL,
    local_file_path TEXT NULL,
    status TEXT NOT NULL CHECK (status IN ('active', 'archived')),
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    archived_at_ms INTEGER NULL
);

CREATE INDEX idx_knowledge_items_status_kind_title
    ON knowledge_items (status, kind, title);

CREATE TABLE knowledge_relations (
    source_knowledge_id TEXT NOT NULL REFERENCES knowledge_items (id) ON DELETE CASCADE,
    target_knowledge_id TEXT NOT NULL REFERENCES knowledge_items (id) ON DELETE CASCADE,
    relation_label TEXT NOT NULL CHECK (length(trim(relation_label)) > 0),
    created_at_ms INTEGER NOT NULL,
    PRIMARY KEY (source_knowledge_id, target_knowledge_id, relation_label),
    CHECK (source_knowledge_id <> target_knowledge_id)
);

CREATE TABLE knowledge_competencies (
    knowledge_id TEXT NOT NULL REFERENCES knowledge_items (id) ON DELETE CASCADE,
    competency_id TEXT NOT NULL REFERENCES competencies (id) ON DELETE CASCADE,
    created_at_ms INTEGER NOT NULL,
    PRIMARY KEY (knowledge_id, competency_id)
);

CREATE INDEX idx_knowledge_competencies_competency
    ON knowledge_competencies (competency_id);

CREATE TABLE techniques (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT NULL,
    procedure_md TEXT NULL,
    source_label TEXT NULL,
    source_uri TEXT NULL,
    status TEXT NOT NULL CHECK (status IN ('proposed', 'testing', 'adopted', 'rejected', 'retired')),
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    archived_at_ms INTEGER NULL
);

CREATE INDEX idx_techniques_status_name
    ON techniques (status, name);

CREATE TABLE technique_competencies (
    technique_id TEXT NOT NULL REFERENCES techniques (id) ON DELETE CASCADE,
    competency_id TEXT NOT NULL REFERENCES competencies (id) ON DELETE CASCADE,
    created_at_ms INTEGER NOT NULL,
    PRIMARY KEY (technique_id, competency_id)
);

CREATE TABLE technique_trials (
    id TEXT PRIMARY KEY NOT NULL,
    technique_id TEXT NOT NULL REFERENCES techniques (id) ON DELETE RESTRICT,
    trial_at_ms INTEGER NOT NULL,
    context TEXT NULL,
    outcome TEXT NOT NULL CHECK (outcome IN ('worked', 'mixed', 'not_helpful', 'inconclusive')),
    notes TEXT NULL,
    created_at_ms INTEGER NOT NULL
);

CREATE INDEX idx_technique_trials_technique_at
    ON technique_trials (technique_id, trial_at_ms DESC);

CREATE TABLE assessments (
    id TEXT PRIMARY KEY NOT NULL,
    competency_id TEXT NOT NULL REFERENCES competencies (id) ON DELETE RESTRICT,
    kind TEXT NOT NULL CHECK (kind IN ('estimate', 'demonstrated')),
    assessment_type TEXT NOT NULL CHECK (length(trim(assessment_type)) > 0),
    assessed_at_ms INTEGER NOT NULL,
    level_awarded INTEGER NOT NULL CHECK (level_awarded BETWEEN 1 AND 5),
    confidence INTEGER NULL CHECK (confidence BETWEEN 1 AND 5),
    summary TEXT NULL,
    rubric_snapshot_json TEXT NOT NULL DEFAULT '[]',
    is_voided INTEGER NOT NULL DEFAULT 0 CHECK (is_voided IN (0, 1)),
    void_reason TEXT NULL,
    voided_at_ms INTEGER NULL,
    created_at_ms INTEGER NOT NULL,
    CHECK (
        is_voided = 0
        OR (
            void_reason IS NOT NULL
            AND length(trim(void_reason)) > 0
            AND voided_at_ms IS NOT NULL
        )
    )
);

CREATE INDEX idx_assessments_competency_current
    ON assessments (competency_id, is_voided, kind, assessed_at_ms DESC, created_at_ms DESC);

CREATE TABLE evidence (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    evidence_type TEXT NOT NULL CHECK (
        evidence_type IN ('text', 'file', 'link', 'measurement', 'feedback', 'other')
    ),
    description TEXT NULL,
    text_content TEXT NULL,
    external_uri TEXT NULL,
    local_file_path TEXT NULL,
    captured_at_ms INTEGER NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE assessment_evidence (
    assessment_id TEXT NOT NULL REFERENCES assessments (id) ON DELETE CASCADE,
    evidence_id TEXT NOT NULL REFERENCES evidence (id) ON DELETE RESTRICT,
    PRIMARY KEY (assessment_id, evidence_id)
);

CREATE INDEX idx_assessment_evidence_evidence
    ON assessment_evidence (evidence_id);

CREATE TABLE objectives (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    description TEXT NULL,
    status TEXT NOT NULL CHECK (status IN ('active', 'paused', 'completed', 'cancelled', 'archived')),
    start_date TEXT NULL,
    target_date TEXT NULL,
    completed_at_ms INTEGER NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    archived_at_ms INTEGER NULL
);

CREATE INDEX idx_objectives_status_target_date
    ON objectives (status, target_date);

CREATE TABLE objective_competencies (
    objective_id TEXT NOT NULL REFERENCES objectives (id) ON DELETE CASCADE,
    competency_id TEXT NOT NULL REFERENCES competencies (id) ON DELETE CASCADE,
    created_at_ms INTEGER NOT NULL,
    PRIMARY KEY (objective_id, competency_id)
);

CREATE TABLE projects (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    description TEXT NULL,
    status TEXT NOT NULL CHECK (status IN ('active', 'paused', 'completed', 'cancelled', 'archived')),
    start_date TEXT NULL,
    target_date TEXT NULL,
    completed_at_ms INTEGER NULL,
    notes_md TEXT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    archived_at_ms INTEGER NULL
);

CREATE INDEX idx_projects_status_target_date
    ON projects (status, target_date);

CREATE TABLE project_competencies (
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    competency_id TEXT NOT NULL REFERENCES competencies (id) ON DELETE CASCADE,
    created_at_ms INTEGER NOT NULL,
    PRIMARY KEY (project_id, competency_id)
);

CREATE TABLE project_knowledge (
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    knowledge_id TEXT NOT NULL REFERENCES knowledge_items (id) ON DELETE CASCADE,
    created_at_ms INTEGER NOT NULL,
    PRIMARY KEY (project_id, knowledge_id)
);

CREATE TABLE xp_events (
    id TEXT PRIMARY KEY NOT NULL,
    event_type TEXT NOT NULL CHECK (length(trim(event_type)) > 0),
    points INTEGER NOT NULL CHECK (points > 0),
    source_type TEXT NOT NULL CHECK (length(trim(source_type)) > 0),
    source_id TEXT NOT NULL CHECK (length(trim(source_id)) > 0),
    description TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    is_voided INTEGER NOT NULL DEFAULT 0 CHECK (is_voided IN (0, 1)),
    void_reason TEXT NULL,
    voided_at_ms INTEGER NULL,
    CHECK (
        is_voided = 0
        OR (
            void_reason IS NOT NULL
            AND length(trim(void_reason)) > 0
            AND voided_at_ms IS NOT NULL
        )
    )
);

CREATE UNIQUE INDEX idx_xp_events_source_once
    ON xp_events (source_type, source_id, event_type);

CREATE INDEX idx_xp_events_created
    ON xp_events (created_at_ms DESC, is_voided);

CREATE TABLE reviews (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    review_type TEXT NOT NULL CHECK (length(trim(review_type)) > 0),
    review_date TEXT NOT NULL,
    body_md TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX idx_reviews_date_created
    ON reviews (review_date DESC, created_at_ms DESC);

CREATE TABLE review_competencies (
    review_id TEXT NOT NULL REFERENCES reviews (id) ON DELETE CASCADE,
    competency_id TEXT NOT NULL REFERENCES competencies (id) ON DELETE CASCADE,
    PRIMARY KEY (review_id, competency_id)
);

CREATE TABLE app_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    theme_mode TEXT NOT NULL CHECK (theme_mode IN ('light', 'dark')),
    accent_hex TEXT NOT NULL,
    xp_enabled INTEGER NOT NULL CHECK (xp_enabled IN (0, 1)),
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
