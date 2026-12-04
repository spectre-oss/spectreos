PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 5000;

CREATE TABLE IF NOT EXISTS store_paths (
    store_hash    TEXT PRIMARY KEY,
    store_path    TEXT NOT NULL,
    nar_hash      TEXT NOT NULL DEFAULT '',
    nar_size      INTEGER NOT NULL DEFAULT 0,
    file_hash     TEXT NOT NULL DEFAULT '',
    file_size     INTEGER NOT NULL DEFAULT 0,
    nar_key       TEXT NOT NULL DEFAULT '',
    compression   TEXT NOT NULL DEFAULT 'zstd',
    deriver       TEXT NOT NULL DEFAULT '',
    signature     TEXT NOT NULL DEFAULT '',
    origin        TEXT NOT NULL CHECK (origin IN ('uploaded', 'upstream_skipped')),
    upstream_url  TEXT NOT NULL DEFAULT '',
    uploaded_at   INTEGER NOT NULL,
    last_seen_at  INTEGER NOT NULL,
    deleted_at    INTEGER
);

CREATE INDEX IF NOT EXISTS idx_store_paths_origin_deleted ON store_paths (origin, deleted_at);
CREATE INDEX IF NOT EXISTS idx_store_paths_nar_key ON store_paths (nar_key);

CREATE TABLE IF NOT EXISTS store_refs (
    from_hash TEXT NOT NULL,
    to_hash   TEXT NOT NULL,
    PRIMARY KEY (from_hash, to_hash)
);

CREATE INDEX IF NOT EXISTS idx_store_refs_to ON store_refs (to_hash);

CREATE TABLE IF NOT EXISTS roots (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    app             TEXT NOT NULL,
    version         TEXT NOT NULL,
    arch            TEXT NOT NULL,
    root_store_hash TEXT NOT NULL,
    root_store_path TEXT NOT NULL,
    pinned          INTEGER NOT NULL DEFAULT 0,
    created_at      INTEGER NOT NULL,
    retired_at      INTEGER,
    UNIQUE (app, version, arch)
);

CREATE INDEX IF NOT EXISTS idx_roots_active ON roots (retired_at, pinned);
CREATE INDEX IF NOT EXISTS idx_roots_app_arch ON roots (app, arch, created_at DESC);

CREATE TABLE IF NOT EXISTS root_layers (
    root_id    INTEGER NOT NULL,
    store_hash TEXT NOT NULL,
    layer_kind TEXT NOT NULL CHECK (layer_kind IN ('runtime', 'build')),
    PRIMARY KEY (root_id, store_hash),
    FOREIGN KEY (root_id) REFERENCES roots(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_root_layers_hash ON root_layers (store_hash);

CREATE TABLE IF NOT EXISTS channels (
    name            TEXT PRIMARY KEY,
    app             TEXT NOT NULL,
    version         TEXT NOT NULL,
    arch            TEXT NOT NULL,
    root_store_hash TEXT NOT NULL,
    root_store_path TEXT NOT NULL,
    updated_at      INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS gc_runs (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    ran_at            INTEGER NOT NULL,
    deleted_paths     INTEGER NOT NULL,
    deleted_nars      INTEGER NOT NULL,
    reclaimed_bytes   INTEGER NOT NULL,
    orphans_deleted   INTEGER NOT NULL DEFAULT 0
);
