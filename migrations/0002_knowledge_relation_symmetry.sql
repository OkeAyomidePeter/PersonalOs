-- Knowledge relation labels are user-authored. A symmetric label is stored
-- once in canonical ID order; a directed label preserves its direction.
ALTER TABLE knowledge_relations
    ADD COLUMN symmetric INTEGER NOT NULL DEFAULT 0 CHECK (symmetric IN (0, 1));
