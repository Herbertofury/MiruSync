-- Version 1. Media state, now-playing leases, evidence and journal share a transaction.
CREATE TABLE preferences (
    id INTEGER PRIMARY KEY CHECK (id=1),
    library_id TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    threshold INTEGER NOT NULL DEFAULT 50 CHECK (threshold BETWEEN 1 AND 100),
    paused INTEGER NOT NULL DEFAULT 0 CHECK (paused IN (0,1))
) STRICT;
INSERT INTO preferences(id) VALUES (1);
CREATE TABLE overrides (
    scope TEXT NOT NULL CHECK (scope IN ('kind', 'source')),
    value TEXT NOT NULL,
    threshold INTEGER NOT NULL CHECK (threshold BETWEEN 1 AND 100),
    PRIMARY KEY(scope,value)
) STRICT, WITHOUT ROWID;
CREATE TABLE exclusions (
    scope TEXT NOT NULL CHECK (scope IN ('identity','source')),
    value TEXT NOT NULL,
    PRIMARY KEY(scope,value)
) STRICT, WITHOUT ROWID;
CREATE TABLE media (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    kind INTEGER NOT NULL CHECK (kind IN (0,1,2,3)),
    year INTEGER,
    season INTEGER,
    episode INTEGER,
    episode_end INTEGER,
    position_ms INTEGER NOT NULL DEFAULT 0 CHECK (position_ms >= 0),
    duration_ms INTEGER NOT NULL DEFAULT 0 CHECK (duration_ms >= 0),
    viewed_ms INTEGER NOT NULL DEFAULT 0 CHECK (viewed_ms >= 0),
    watched INTEGER NOT NULL DEFAULT 0 CHECK (watched IN (0,1)),
    watching INTEGER NOT NULL DEFAULT 0 CHECK (watching IN (0,1)),
    favorite INTEGER NOT NULL DEFAULT 0 CHECK (favorite IN (0,1)),
    manual_hold INTEGER NOT NULL DEFAULT 0 CHECK (manual_hold IN (0,1)),
    pass_completed INTEGER NOT NULL DEFAULT 0 CHECK (pass_completed IN (0,1)),
    updated_at_ms INTEGER NOT NULL,
    pass INTEGER NOT NULL DEFAULT 1
) STRICT;
CREATE INDEX media_recency ON media(updated_at_ms DESC,id DESC);
CREATE TABLE aliases (
    identity TEXT PRIMARY KEY,
    media_id INTEGER NOT NULL REFERENCES media(id)
) STRICT, WITHOUT ROWID;
CREATE INDEX alias_target ON aliases(media_id);
CREATE TABLE sessions (
    source TEXT NOT NULL,
    session TEXT NOT NULL,
    media_id INTEGER NOT NULL REFERENCES media(id),
    owner TEXT NOT NULL,
    playing INTEGER NOT NULL CHECK (playing IN (0,1)),
    position_ms INTEGER NOT NULL,
    at_ms INTEGER NOT NULL,
    received_at_ms INTEGER NOT NULL,
    rate REAL NOT NULL,
    PRIMARY KEY(source,session)
) STRICT, WITHOUT ROWID;
CREATE INDEX live_sessions ON sessions(media_id, received_at_ms) WHERE playing=1;
CREATE TABLE intervals (
    media_id INTEGER NOT NULL REFERENCES media(id),
    pass INTEGER NOT NULL,
    start_ms INTEGER NOT NULL CHECK(start_ms >= 0),
    end_ms INTEGER NOT NULL CHECK(end_ms > start_ms),
    PRIMARY KEY (media_id, pass, start_ms)
) STRICT, WITHOUT ROWID;
CREATE TABLE journal (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    media_id INTEGER NOT NULL REFERENCES media(id),
    action INTEGER NOT NULL CHECK (action IN (0,1,2)),
    at_ms INTEGER NOT NULL,
    position_ms INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL,
    viewed_ms INTEGER NOT NULL
) STRICT;
CREATE INDEX journal_completion ON journal(media_id, id DESC) WHERE action IN (1,2);
PRAGMA application_id=1296650837; -- ASCII MIRU
PRAGMA user_version=1;
