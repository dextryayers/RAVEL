-- RAVEL schema v1 (PLAN App. F.2). Applied transactionally by project-store.
-- schema_version bookkeeping table is created by the migrator itself.

CREATE TABLE project (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    app_version TEXT NOT NULL
);

CREATE TABLE binary_image (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES project(id),
    sha256 TEXT NOT NULL,
    size INTEGER NOT NULL,
    source_path TEXT NOT NULL,
    format TEXT NOT NULL,
    arch TEXT,
    preferred_base INTEGER NOT NULL DEFAULT 0,
    ir_schema INTEGER NOT NULL DEFAULT 1,
    UNIQUE(project_id, sha256)
);

CREATE TABLE address_space (
    id TEXT PRIMARY KEY,
    image_id TEXT NOT NULL REFERENCES binary_image(id),
    name TEXT NOT NULL,
    base INTEGER NOT NULL
);

CREATE TABLE segment (
    id TEXT PRIMARY KEY,
    image_id TEXT NOT NULL REFERENCES binary_image(id),
    name TEXT NOT NULL,
    rva INTEGER NOT NULL,
    vsize INTEGER NOT NULL,
    file_off INTEGER NOT NULL,
    file_size INTEGER NOT NULL,
    perms INTEGER NOT NULL,
    kind TEXT NOT NULL
);

CREATE TABLE symbol (
    id TEXT PRIMARY KEY,
    image_id TEXT NOT NULL REFERENCES binary_image(id),
    rva INTEGER,
    name TEXT NOT NULL,
    demangled TEXT,
    kind TEXT NOT NULL,
    binding TEXT NOT NULL,
    provenance TEXT NOT NULL,
    confidence TEXT NOT NULL
);

CREATE TABLE string_lit (
    id TEXT PRIMARY KEY,
    image_id TEXT NOT NULL REFERENCES binary_image(id),
    rva INTEGER NOT NULL,
    len INTEGER NOT NULL,
    encoding TEXT NOT NULL,
    text TEXT NOT NULL,
    entropy REAL NOT NULL
);

CREATE TABLE function_t (
    id TEXT PRIMARY KEY,
    image_id TEXT NOT NULL REFERENCES binary_image(id),
    entry_rva INTEGER NOT NULL,
    end_rva INTEGER,
    name TEXT,
    display_name TEXT,
    confidence TEXT NOT NULL,
    rationale TEXT NOT NULL DEFAULT '',
    run_id TEXT,
    supersedes TEXT,
    signature_json TEXT,
    UNIQUE(image_id, entry_rva, run_id)
);

CREATE TABLE basic_block (
    id TEXT PRIMARY KEY,
    function_id TEXT NOT NULL REFERENCES function_t(id),
    start_rva INTEGER NOT NULL,
    end_rva INTEGER NOT NULL
);

CREATE TABLE xref (
    id TEXT PRIMARY KEY,
    image_id TEXT NOT NULL REFERENCES binary_image(id),
    from_rva INTEGER NOT NULL,
    to_rva INTEGER NOT NULL,
    kind TEXT NOT NULL,
    provenance TEXT NOT NULL,
    confidence TEXT NOT NULL,
    rationale TEXT NOT NULL DEFAULT ''
);

CREATE TABLE var_t (
    id TEXT PRIMARY KEY,
    function_id TEXT NOT NULL REFERENCES function_t(id),
    kind TEXT NOT NULL,
    name TEXT,
    type_json TEXT,
    offset INTEGER,
    width INTEGER,
    provenance TEXT NOT NULL,
    confidence TEXT NOT NULL
);

CREATE TABLE data_type (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES project(id),
    name TEXT NOT NULL,
    def_json TEXT NOT NULL,
    builtin INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE annotation (
    id TEXT PRIMARY KEY,
    image_id TEXT NOT NULL REFERENCES binary_image(id),
    rva INTEGER NOT NULL,
    kind TEXT NOT NULL,
    body TEXT NOT NULL,
    actor TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE bookmark (
    id TEXT PRIMARY KEY,
    image_id TEXT NOT NULL REFERENCES binary_image(id),
    rva INTEGER NOT NULL,
    label TEXT NOT NULL,
    actor TEXT NOT NULL
);

CREATE TABLE graph_node (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES project(id),
    kind TEXT NOT NULL,
    image_id TEXT,
    ref_rva INTEGER,
    ref_id TEXT,
    provenance TEXT NOT NULL,
    run_id TEXT,
    version INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE graph_edge (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES project(id),
    src TEXT NOT NULL,
    dst TEXT NOT NULL,
    kind TEXT NOT NULL,
    provenance TEXT NOT NULL,
    confidence TEXT NOT NULL,
    run_id TEXT,
    UNIQUE(src, dst, kind, run_id)
);

CREATE TABLE analysis_run (
    id TEXT PRIMARY KEY,
    image_id TEXT NOT NULL REFERENCES binary_image(id),
    pass TEXT NOT NULL,
    pass_version INTEGER NOT NULL,
    status TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    stats_json TEXT
);

CREATE TABLE evidence (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES project(id),
    kind TEXT NOT NULL,
    ref_json TEXT NOT NULL,
    snippet_hash TEXT NOT NULL
);

CREATE TABLE ai_conversation (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES project(id),
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE ai_finding (
    id TEXT PRIMARY KEY,
    convo_id TEXT NOT NULL REFERENCES ai_conversation(id),
    claim TEXT NOT NULL,
    class TEXT NOT NULL,
    confidence TEXT NOT NULL,
    evidence_json TEXT NOT NULL,
    counter_json TEXT NOT NULL DEFAULT '[]'
);

CREATE TABLE audit_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at INTEGER NOT NULL,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    tier INTEGER,
    decision TEXT NOT NULL,
    detail_json TEXT NOT NULL
);

CREATE TABLE workspace_layout (
    project_id TEXT PRIMARY KEY REFERENCES project(id),
    data_json TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX ix_fn_image_entry ON function_t(image_id, entry_rva);
CREATE INDEX ix_xref_to ON xref(image_id, to_rva);
CREATE INDEX ix_sym_name ON symbol(image_id, name);
CREATE INDEX ix_edge_src ON graph_edge(src, kind);
