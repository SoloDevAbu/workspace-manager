CREATE TABLE automation (
    id TEXT PRIMARY KEY,
    owner TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    spec TEXT NOT NULL CHECK(json_valid(spec) AND length(spec) <= 512),
    since INTEGER NOT NULL,
    claimed INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT '',
    updated INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX automation_workspace ON automation(owner);
