-- RAVEL schema v3 (PLAN-2 P2-02): xref.to_rva becomes nullable so
-- unresolved indirect sites (kind = 'indirect-site' with to_rva NULL) can
-- be persisted honestly instead of inventing a target RVA. Existing rows
-- are copied unchanged and the ix_xref_to index is recreated.

CREATE TABLE xref_new (
    id TEXT PRIMARY KEY,
    image_id TEXT NOT NULL REFERENCES binary_image(id),
    from_rva INTEGER NOT NULL,
    to_rva INTEGER,
    kind TEXT NOT NULL,
    provenance TEXT NOT NULL,
    confidence TEXT NOT NULL,
    rationale TEXT NOT NULL DEFAULT ''
);
INSERT INTO xref_new (id, image_id, from_rva, to_rva, kind, provenance, confidence, rationale)
    SELECT id, image_id, from_rva, to_rva, kind, provenance, confidence, rationale FROM xref;
DROP TABLE xref;
ALTER TABLE xref_new RENAME TO xref;
CREATE INDEX ix_xref_to ON xref(image_id, to_rva);
