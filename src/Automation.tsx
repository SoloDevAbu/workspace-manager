import { showModal } from "./modal";
import { useState, useEffect, useRef } from "react";
import { Plus } from "./icons";
import { Badge } from "./Badge";
import { automation, type Spec, type RuleAction } from "./native";
import { Restore } from "./Restore";
import type { Workspace } from "./model";
import "./automation.css";

const triggers = {
  Weekly: "Weekly",
  Daily: "Daily",
  Once: "Once",
  Startup: "App starts",
  Login: "Sign in",
  Wake: "Computer wakes",
  Connected: "Display connects",
  Disconnected: "Display disconnects",
  Layout: "Saved display layout becomes available",
};
const days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const timed = (s: Spec) => ["Once", "Daily", "Weekly"].includes(s.trigger);
const stamp = (at: number) =>
  new Date(at * 1000).toLocaleString(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  });
function summary(s: Spec) {
  const label =
    s.trigger === "Weekly"
      ? s.days === 31
        ? "Weekdays"
        : s.days === 96
          ? "Weekends"
          : days.filter((_, i) => s.days & (1 << i)).join(", ")
      : s.trigger === "Once"
        ? s.date
        : triggers[s.trigger];
  return label + (timed(s) ? " · " + s.time : "");
}

export default function Automation({
  page,
  items,
  offer,
  blocked,
}: {
  page: boolean;
  items: Workspace[];
  offer: string;
  blocked: boolean;
}) {
  return (
    <>
      {page && <Rules items={items} />}{" "}
      {offer && (
        <Request key={offer} items={items} offer={offer} blocked={blocked} />
      )}
    </>
  );
}
function Request({
  items,
  offer,
  blocked,
}: {
  items: Workspace[];
  offer: string;
  blocked: boolean;
}) {
  const [, ticket, owner, auto] = offer.split(":");
  const item = items.find((w) => w.id === owner);
  const [state, set] = useState(() =>
    blocked || document.querySelector("dialog[open]")
      ? "skip"
      : auto === "1"
        ? "run"
        : "ask",
  );
  const skip = () => void automation({ kind: "Skip", ticket }).catch(() => {});
  const invalid = !item || !(item.layout || item.resources);
  useEffect(() => {
    if (invalid || state === "skip" || (state === "ask" && blocked))
      void automation({ kind: "Skip", ticket }).catch(() => {});
  }, [invalid, blocked, state, ticket]);
  if (invalid || state === "skip" || state === "done") return null;
  if (state === "run")
    return (
      <Restore ticket={ticket} item={item} automatic={() => set("done")} />
    );
  return (
    <section className="offer" role="status">
      Switch to {item.name}?<button onClick={skip}>Skip</button>
      <button className="primary" onClick={() => set("run")}>
        Switch
      </button>
    </section>
  );
}

type Draft = { id?: string; owner: string; spec: Spec };
function Rules({ items }: { items: Workspace[] }) {
  const [data, set] = useState<Awaited<ReturnType<typeof automation>>>();
  const [draft, edit] = useState<Draft>();
  const [error, warn] = useState("");
  const [busy, lock] = useState(false);
  const version = useRef(0);
  const ready = items.filter((w) => w.resources || w.layout);
  useEffect(() => {
    function refresh() {
      const request = ++version.current;
      void automation({ kind: "List" })
        .then((v) => {
          if (request === version.current) set(v);
        })
        .catch(() => warn("Rules unavailable"));
    }
    refresh();
    window.addEventListener("rules", refresh);
    return () => window.removeEventListener("rules", refresh);
  }, []);
  async function change(action: RuleAction) {
    lock(true);
    warn("");
    const n = ++version.current;
    try {
      const v = await automation(action);
      if (n === version.current) set(v);
      edit(undefined);
    } catch (e) {
      warn(typeof e === "string" ? e : "Could not update rule");
    } finally {
      lock(false);
    }
  }
  const s = draft?.spec;
  function patch(values: Partial<Spec>) {
    if (draft) edit({ ...draft, spec: { ...draft.spec, ...values } });
  }
  const alert = error && <p role="alert">{error}</p>;
  if (!data) return alert || <p role="status">Loading rules…</p>;
  const { rules, paused, login } = data;
  return (
    <section className="rules">
      <header>
        <h1>Automation</h1>
        <button disabled={busy} onClick={() => change({ kind: "Pause" })}>
          {paused ? "Resume" : "Pause all"}
        </button>
        <button
          className="primary"
          disabled={!ready.length || busy}
          onClick={() =>
            edit({
              owner: ready[0].id,
              spec: {
                enabled: true,
                automatic: false,
                time: "09:00",
                days: 31,
                date: "",
                catchup: false,
                trigger: "Weekly",
              },
            })
          }
        >
          <Plus />
          Add rule
        </button>
      </header>
      <p>
        {paused
          ? "Paused · Missed events won’t replay on resume."
          : "Rules run while Workspace Manager is open, including in the tray. Times are local."}
      </p>
      {!draft && alert}
      <label className="check">
        <input
          type="checkbox"
          checked={login}
          disabled={busy}
          onChange={() => change({ kind: "Login", value: !login })}
        />
        Launch Workspace Manager at login
      </label>
      <h2>Activation rules · {rules.length}</h2>
      {!rules.length && (
        <p>
          {ready.length
            ? "Add a schedule or a device event to switch workspaces."
            : "Capture a layout or add resources to a workspace first."}
        </p>
      )}
      {rules.map((r) => {
        const w = items.find((w) => w.id === r.owner);
        const enabled = r.spec.enabled;
        return (
          <div
            className="rule"
            key={r.id}
            role="group"
            aria-label={w?.name + " · " + summary(r.spec)}
          >
            {w && <Badge item={w} />}
            <section>
              <strong>{w?.name}</strong>
              <p>
                {summary(r.spec)} ·{" "}
                {r.spec.automatic ? "Automatic" : "Ask first"}
              </p>
              <small>
                {!enabled
                  ? "Disabled"
                  : !w?.resources && !w?.layout
                    ? "Empty workspace"
                    : r.spec.trigger === "Login" && !login
                      ? "Enable launch at login"
                      : paused
                        ? "Paused"
                        : r.next
                          ? "Next · " + stamp(r.next)
                          : timed(r.spec)
                            ? "No upcoming activation"
                            : "Waiting for event"}
              </small>
              {r.status && (
                <p>
                  <small>
                    {r.status} · {stamp(r.updated)}
                  </small>
                </p>
              )}
            </section>
            <button
              disabled={
                busy || paused || !enabled || !(w?.layout || w?.resources)
              }
              title="Test this rule with confirmation"
              onClick={() => change({ kind: "Test", id: r.id })}
            >
              Test
            </button>
            <button disabled={busy} onClick={() => edit(r)}>
              Edit
            </button>
            <button
              disabled={busy}
              role="switch"
              aria-checked={enabled}
              aria-label={"Enable " + w?.name}
              onClick={() =>
                change({
                  kind: "Save",
                  owner: r.owner,
                  id: r.id,
                  spec: { ...r.spec, enabled: !enabled },
                })
              }
            >
              {enabled ? "On" : "Off"}
            </button>
          </div>
        );
      })}
      {draft && s && (
        <dialog
          aria-label="Rule"
          ref={showModal}
          onCancel={(e) => (busy ? e.preventDefault() : edit(undefined))}
        >
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void change({
                kind: "Save",
                spec: s,
                id: draft.id,
                owner: draft.owner,
              });
            }}
          >
            <h2>{draft.id ? "Edit rule" : "New rule"}</h2>
            <label>
              Workspace
              <select
                required
                value={draft.owner}
                onChange={(e) => edit({ ...draft, owner: e.target.value })}
              >
                {!ready.some((w) => w.id === draft.owner) && (
                  <option value={draft.owner}>Choose a workspace</option>
                )}
                {ready.map((w) => (
                  <option key={w.id} value={w.id}>
                    {w.name}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Trigger
              <select
                value={s.trigger}
                onChange={(e) =>
                  patch({ trigger: e.target.value as Spec["trigger"] })
                }
              >
                {Object.entries(triggers).map(([v, label]) => (
                  <option key={v} value={v}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
            {s.trigger === "Weekly" && (
              <fieldset>
                <legend>Repeat on</legend>
                {days.map((day, i) => (
                  <button
                    type="button"
                    key={day}
                    aria-pressed={!!(s.days & (1 << i))}
                    onClick={() => patch({ days: s.days ^ (1 << i) })}
                  >
                    {day}
                  </button>
                ))}
              </fieldset>
            )}
            {s.trigger === "Weekly" && !s.days && (
              <p role="status">Choose at least one day.</p>
            )}
            {s.trigger === "Once" && (
              <label>
                Date
                <input
                  required
                  type="date"
                  value={s.date}
                  onChange={(e) => patch({ date: e.target.value })}
                />
              </label>
            )}
            {timed(s) && (
              <>
                <label>
                  Local time
                  <input
                    required
                    type="time"
                    value={s.time}
                    onChange={(e) => patch({ time: e.target.value })}
                  />
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={s.catchup}
                    onChange={() => patch({ catchup: !s.catchup })}
                  />
                  Catch up once if less than 24 hours late
                </label>
              </>
            )}
            {s.trigger === "Layout" &&
              !ready.find((w) => w.id === draft.owner)?.layout && (
                <p>Choose a workspace with a captured layout.</p>
              )}
            {s.trigger === "Login" && !login && (
              <p>Enable launch at login separately to use this trigger.</p>
            )}
            <label className="check">
              <input
                type="checkbox"
                checked={s.automatic}
                onChange={() => patch({ automatic: !s.automatic })}
              />
              Switch automatically without asking first
            </label>
            <p>
              App launches and resources still require approval. Tests always
              ask.
            </p>
            {alert}
            <footer>
              {draft.id && (
                <button
                  type="button"
                  className="remove"
                  disabled={busy}
                  onClick={() =>
                    draft.id && change({ kind: "Remove", id: draft.id })
                  }
                >
                  Delete rule
                </button>
              )}
              <button
                type="button"
                disabled={busy}
                onClick={() => edit(undefined)}
              >
                Cancel
              </button>
              <button
                className="primary"
                disabled={
                  busy ||
                  !ready.some(
                    (w) =>
                      w.id === draft.owner &&
                      (s.trigger !== "Layout" || w.layout),
                  ) ||
                  (!s.days && s.trigger === "Weekly")
                }
              >
                Save rule
              </button>
            </footer>
          </form>
        </dialog>
      )}
    </section>
  );
}
