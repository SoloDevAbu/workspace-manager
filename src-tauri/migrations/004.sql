CREATE TABLE resource_lists (
    owner TEXT PRIMARY KEY REFERENCES workspaces(id) ON DELETE CASCADE,
    body TEXT NOT NULL CHECK(json_valid(body) AND json_type(body)='array'
        AND json_array_length(body) BETWEEN 1 AND 500 AND length(CAST(body AS BLOB))<=4194304),
    total INTEGER GENERATED ALWAYS AS (json_array_length(body)) STORED
) STRICT;
