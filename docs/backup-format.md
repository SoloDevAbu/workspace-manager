# Local backup format v1

## Using a backup

Choose a **new** .wmb filename for each export. Export selected includes the chosen current configurations and their rules. Export all & settings adds display preferences, keyboard bindings, tray and switching policies and retention preferences. Automatic files use this full format. Use a trusted private local directory. Files are plaintext. Names, descriptions, directory and executable paths, URLs including query strings, display geometry, application identities, shortcuts and schedules may be sensitive. Protect both the local SQLite database and exported files with OS access controls.

Open backup validates the entire file before offering choices. Copy allocates independent IDs and suffixes colliding names. Replace is available on a matching UUID or normalized name and keeps a local pre-change version. When those keys identify different workspaces, rename the conflict before retrying. Skip leaves that workspace alone. A changed destination or expired ten-minute preview requires reopening. Preferences are a separate opt-in replacement. Bindings and overrides follow the imported IDs. Review switching policies before accepting settings from another machine.

All incoming rules and existing rules on replaced workspaces are disabled. Import never launches an application, registers login, changes the backup directory or opts into checkpoints or automatic writes. No undo data, approvals, active session, claimed occurrences, recent list, checkpoint, local version chain, actual documents, window titles, screenshots or live handles are exported. The export represents current configuration. Keep older files to retain previous states independently.

On the other OS the preview explains that native layouts are dropped. Websites remain portable. Relocate application resources, files and directories or omit them. Relocation clears application-specific directory and new-window options. For a moved captured executable, recapture the layout or add a resource through the picker. A restored workspace still uses the native identity and launch review flow.

## Wire format and validation

UTF-8 JSON, at most 64 MiB. The envelope fields are `format` (literal `workspace-manager`), integer `version` (1), `payload` (a JSON string) and `sha256` (lowercase hex SHA-256 over the exact UTF-8 bytes of the decoded string). The digest detects damage. Anyone able to edit a file can recompute it, so it cannot prove who created the file.

The payload contains `os` (Windows or macOS), `entries` and optional `settings`. Each entry has a source workspace UUID `id`, a `version` object with `data` (workspace fields), nullable `image` (layout v1, private locator map and capture time in Unix milliseconds), ordered `resources`, and a sibling `rules` array of declarative specs. Instance UUIDs express relationships only within that layout. Settings contain `display`, `access` and `limits`. Local consent flags and interval take precedence on import. See src-tauri/src/capture/protection/archive.rs for the typed schema.

Reject unsupported versions, checksum mismatch, malformed or duplicate entries, invalid paths, unsafe URLs and options, invalid layout references and inconsistent source platforms. Limits include 5,000 entries, 1,000 rules, 500 resources per workspace and 4,096 placements per image. A single immediate SQLite transaction applies all choices. An error rolls back the batch.

## Retention and interruption

Automatic history defaults to 30 versions per workspace, 90 days and 128 MiB. The newest automatic version survives even if larger. Named points are exempt until released. Pinning the same content again updates its label. Cleanup runs on version changes, release and saving limits. The byte totals describe payloads and registered files, excluding SQLite page overhead. Deleting a workspace cascades to all its local versions.

Automatic files default to seven copies in the selected folder, with the same age and byte limits. Cleanup runs with automatic backup work, retains the newest and checks an owned older file's digest before removal. Manual exports and old destination folders are outside cleanup. A same-directory temporary file is flushed and synced before publication without overwriting an existing path. A crash after publication but before registration may leave an extra unmanaged file. Changes inside the debounce period may await the next run.

Recovery requires prior opt-in. The last successful workspace points to its current saved configuration. A separate 5–1,440 minute interval records detected application identities, private paths, display data and window geometry locally. Dismiss resumes automation and leaves the prior checkpoint available in Settings until superseded. Discard removes the prior offer. Disabling checkpointing clears both slots. A missed scan, inaccessible window or shutdown before the first checkpoint can limit recovery. Unsaved contents, browser tabs and application state cannot be reconstructed.

## Audit safeguards

The v1 wire format is unchanged. Review resources opens only the chosen workspace's list. A replacement preview is invalidated when its destination snapshot or resources change. Settings import cannot reduce existing retention limits while history or automatic backup records exist. Choose shorter limits in Retention explicitly.

Automatic publication checks destination availability and rejects a linked directory at the destination leaf. Windows automatic destinations require a fixed drive. Keep the directory and its parents private. An unchanged manifest digest alone is insufficient to skip publication. The last file must still match. If an older tracked file has changed outside the app, cleanup stops and reports an error. Preserve that file separately and inspect the folder before retrying. An interrupted registration can leave a complete but untracked file. No directory scan guesses ownership.

## Candidate compatibility and limits

The encoder escapes each canonical workspace separately while hashing the original payload bytes. A version 1 reader sees the same envelope. The file limit remains 64 MiB. The decoder enforces collection bounds as it reads, including 5,000 entries, 500 resources per workspace, 1,000 rules per list, 128 displays and 4,096 applications or placements per list. Aggregate and semantic checks still apply. The full decoded configuration must fit in memory. For large configurations export smaller selections and keep a separate copy of settings.

Manual and automatic archive work share a guard. Retry a busy operation after the active one finishes. Opening a newer import review supersedes the older token. Submitting an expired or different token cannot consume the newer review. Automatic publication verifies the written bytes before registration. Unix also syncs the parent directory. If registration or sync fails, preserve previous files and inspect the destination for a complete unregistered copy. Keep backups in a private local folder where other processes cannot replace files during cleanup.
