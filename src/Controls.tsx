import { Safeguards } from "./Safeguards";
import { useState } from "react";
import { saveAccess, recording, type Policy, type Access } from "./native";
import type { Workspace } from "./model";
export default function Controls({
  access,
  items,
  update,
}: {
  access: Access;
  items: Workspace[];
  update: (a: Access) => void;
}) {
  const [action, select] = useState("switch");
  const [listening, listen] = useState(false);
  const [busy, lock] = useState(false);
  const [error, warn] = useState("");
  const { config, failed, tray_available } = access;
  const [scope, choose] = useState("");
  const switching = config.switching;
  const policy = switching && (switching.overrides[scope] ?? switching.global);
  function change(patch?: Partial<Policy>) {
    if (!switching || !policy) return;
    const next = structuredClone(switching);
    if (!scope) Object.assign(next.global, patch);
    else if (patch) next.overrides[scope] = { ...policy, ...patch };
    else delete next.overrides[scope];
    void save({ ...config, switching: next });
  }
  const actions = [
    ["previous", "Switch to Previous Workspace"],
    ["undo", "Undo Last Switch"],
    ["switch", "Quick switcher"],
    ["toggle", "Show or hide Workspace Manager"],
    ["capture", "Capture current desktop"],
    ...items.map((w) => [w.id, "Restore " + w.name]),
  ];
  async function save(next: Access["config"] | null) {
    lock(true);
    warn("");
    try {
      update(await saveAccess(next));
    } catch (e) {
      warn(typeof e === "string" ? e : "Could not save shortcuts");
    } finally {
      lock(false);
    }
  }
  function assign(chord?: string) {
    const keys = { ...config.keys };
    delete keys[action];
    if (chord) {
      if (Object.values(keys).includes(chord)) {
        warn("Shortcut already assigned");
        return;
      }
      keys[action] = chord;
    }
    void save({ ...config, keys });
  }
  function record(active: boolean) {
    listen(active);
    void recording(active).catch(() => {
      listen(false);
      warn("Recorder unavailable");
    });
  }
  return (
    <>
      <section className="settings-group">
        <h2>Global shortcuts</h2>
        <p>
          Choose an action, then record two or more modifiers with a letter,
          number or Space. Esc cancels.
        </p>
        <div className="keys">
          <select
            aria-label="Shortcut action"
            value={action}
            disabled={busy}
            onChange={(e) => {
              select(e.target.value);
              warn("");
            }}
          >
            {actions.map(([id, label]) => (
              <option key={id} value={id}>
                {label}
                {config.keys[id] && " · " + config.keys[id]}
              </option>
            ))}
          </select>
          <button
            disabled={busy}
            aria-pressed={listening}
            onClick={(e) => {
              e.currentTarget.focus();
              record(!listening);
            }}
            onBlur={() => {
              if (listening) record(false);
            }}
            onKeyDown={(e) => {
              if (!listening || e.key === "Tab") return;
              e.preventDefault();
              if (e.repeat) return;
              if (e.key === "Escape") return record(false);
              if (!/^(Key[A-Z]|Digit\d|Space)$/.test(e.code)) return;
              record(false);
              assign(
                [
                  e.ctrlKey && "Ctrl",
                  e.metaKey && "Cmd",
                  e.altKey && "Alt",
                  e.shiftKey && "Shift",
                  e.code.replace(/^(Key|Digit)/, ""),
                ]
                  .filter(Boolean)
                  .join("+"),
              );
            }}
          >
            {listening ? "Press shortcut…" : "Record"}
          </button>
          <button
            disabled={busy || !config.keys[action]}
            onClick={() => assign()}
          >
            Remove
          </button>
          <button disabled={busy} onClick={() => void save(null)}>
            Reset shortcuts
          </button>
        </div>
        {error && <p role="alert">{error}</p>}
        {failed.map((id) => (
          <p role="alert" key={id}>
            {config.keys[id]} unavailable · Select a different shortcut
          </p>
        ))}
      </section>
      {switching && policy && (
        <section className="settings-group">
          <h2>Workspace switching</h2>
          <p>Set defaults or choose a destination to override them.</p>
          <div className="keys">
            <select
              aria-label="Switching rules for"
              disabled={busy}
              value={scope}
              onChange={(e) => choose(e.target.value)}
            >
              <option value="">Global defaults</option>
              {items.map((w) => (
                <option key={w.id} value={w.id}>
                  {w.name}
                </option>
              ))}
            </select>
            <select
              disabled={busy}
              aria-label="Minimize windows"
              value={policy.mode}
              onChange={(e) =>
                change({ mode: e.target.value as Policy["mode"] })
              }
            >
              <option value="Leave">Leave other windows alone</option>
              <option value="Previous">
                Minimize verified previous windows
              </option>
              <option value="Others">Also minimize other eligible apps</option>
            </select>
            {switching.overrides[scope] && (
              <button disabled={busy} onClick={() => change()}>
                Use defaults
              </button>
            )}
          </div>
          <p>
            {policy.mode === "Previous"
              ? "Only unchanged windows unique to the previous workspace are minimized."
              : policy.mode === "Others"
                ? "This can minimize unrelated single windows. Shared apps stay open."
                : "Windows outside the destination stay in place."}
          </p>
          <label className="check">
            <input
              type="checkbox"
              disabled={busy}
              checked={policy.keep}
              onChange={() => change({ keep: !policy.keep })}
            />
            Keep shared apps in place instead of moving them
          </label>
          <label className="check">
            <input
              type="checkbox"
              disabled={busy}
              checked={policy.repeat}
              onChange={() => change({ repeat: !policy.repeat })}
            />
            Ask to reopen shared files, links and directories on each switch
          </label>
          <details>
            <summary>Minimization exclusions</summary>
            <label>
              Never minimize in any workspace
              <input
                key={switching.exclude}
                disabled={busy}
                defaultValue={switching.exclude}
                maxLength={4096}
                placeholder="code.exe, com.apple.Safari"
                onBlur={(e) => {
                  const exclude = e.target.value;
                  if (exclude !== switching.exclude)
                    void save({
                      ...config,
                      switching: { ...switching, exclude },
                    });
                }}
              />
            </label>
            <p>
              Use comma-separated executable names or bundle IDs. Undo affects
              windows only.
            </p>
          </details>
        </section>
      )}
      <section className="settings-group">
        <h2>Background</h2>
        {tray_available ? (
          <label className="check">
            <input
              type="checkbox"
              checked={config.tray}
              disabled={busy}
              onChange={() => void save({ ...config, tray: !config.tray })}
            />
            Keep running in the tray or menu bar when closed
          </label>
        ) : (
          <p role="alert">Tray unavailable. Closing will quit the app.</p>
        )}
      </section>
      <section className="settings-group">
        <h2>Data protection</h2>
        <p>Review recovery, automatic backups and storage limits.</p>
        <Safeguards items={items} prompt={access.recovery} />
      </section>
    </>
  );
}
