CREATE TABLE revisions (
  id TEXT PRIMARY KEY,
  owner TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
  stamp INTEGER NOT NULL,
  label TEXT,
  digest TEXT NOT NULL,
  apps INTEGER NOT NULL, windows INTEGER NOT NULL, resources INTEGER NOT NULL,
  body TEXT NOT NULL CHECK(json_valid(body)),
  bytes INTEGER GENERATED ALWAYS AS (length(CAST(body AS BLOB))) STORED,
  UNIQUE(owner,digest)
) STRICT;
CREATE INDEX revisions_by_date ON revisions(owner,stamp DESC);

CREATE TABLE recovery (
  singleton INTEGER PRIMARY KEY CHECK(singleton=1),
  dirty INTEGER NOT NULL DEFAULT 0,
  active TEXT REFERENCES workspaces(id) ON DELETE SET NULL
) STRICT;
INSERT INTO recovery(singleton) VALUES(1);
CREATE TABLE checkpoints (
  slot TEXT PRIMARY KEY CHECK(slot IN ('live','pending')),
  id TEXT UNIQUE NOT NULL, stamp INTEGER NOT NULL,
  digest TEXT NOT NULL, body TEXT NOT NULL CHECK(json_valid(body))
) STRICT;
CREATE TABLE local_backups (
  id TEXT PRIMARY KEY, stamp INTEGER NOT NULL, folder TEXT NOT NULL,
  bytes INTEGER NOT NULL, digest TEXT NOT NULL
) STRICT;
