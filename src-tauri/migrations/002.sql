CREATE TABLE workspaces (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    name_key TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL,
    icon TEXT NOT NULL,
    color TEXT NOT NULL,
    favorite INTEGER NOT NULL CHECK (favorite IN (0,1)),
    created INTEGER NOT NULL,
    modified INTEGER NOT NULL CHECK (modified >= created)
) STRICT;
