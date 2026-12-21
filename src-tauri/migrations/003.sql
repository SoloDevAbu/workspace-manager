CREATE TABLE snapshots (
    workspace TEXT PRIMARY KEY REFERENCES workspaces(id) ON DELETE CASCADE,
    snapshot TEXT NOT NULL UNIQUE,
    captured INTEGER NOT NULL CHECK(captured >= 0),
    apps INTEGER NOT NULL CHECK(apps > 0),
    windows INTEGER NOT NULL CHECK(windows >= 0)
) STRICT;

CREATE TABLE layouts (
    snapshot TEXT PRIMARY KEY REFERENCES snapshots(snapshot) ON DELETE CASCADE,
    version INTEGER NOT NULL CHECK(version = 1),
    body TEXT NOT NULL CHECK(json_valid(body) AND json_array_length(body,'$.apps') IS NOT NULL AND json_array_length(body,'$.apps') > 0),
    locators TEXT NOT NULL CHECK(json_valid(locators) AND json_type(locators) = 'object')
) STRICT;
