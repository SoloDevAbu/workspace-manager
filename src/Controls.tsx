import { useState } from "react";
import { saveAccess, recording, type Access } from "./native";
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
  const actions = [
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
      <h2>Global shortcuts</h2>
      <p>
        Use two or more modifiers with a letter, number or Space. Escape
        cancels.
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
    </>
  );
}
