import { showModal } from "./modal";
import { createPortal } from "react-dom";
import { useEffect, useState } from "react";
import { MapView } from "./Displays";
import { Restore } from "./Restore";
import { rect } from "./RunningApps";
import { count, type Workspace } from "./model";
import {
  protect,
  chooseResource,
  type ArchivePreview,
  type Choice,
  type Limits,
  type Previous,
  type Revision,
  type Resource,
  type Layout,
  type ProtectionInfo,
} from "./native";
import "./protection.css";

const date = new Intl.DateTimeFormat(undefined, {
  dateStyle: "medium",
  timeStyle: "short",
});
const time = (n: number) => date.format(n);
const bytes = (n: number) => (n / 1048576).toFixed(2) + " MiB";
const tabs = ["Recovery", "Backups", "Retention"];
function LayoutPreview({
  layout,
  selected,
  change,
}: {
  layout: Layout;
  selected?: string[];
  change?: (ids: string[], on: boolean) => void;
}) {
  const picked = new Set(selected);
  return (
    <>
      <div className="screens guidance">
        <div>
          <MapView title={layout.os} screens={layout.displays} />
        </div>
      </div>
      {layout.apps.map((a) => {
        const ids = a.windows.map((w) => w.id);
        const checked = ids.filter((id) => picked.has(id)).length;
        return (
          <section key={a.id}>
            <label className="check">
              {change && (
                <input
                  type="checkbox"
                  disabled={!ids.length}
                  checked={!!ids.length && checked === ids.length}
                  ref={(el) => {
                    if (el)
                      el.indeterminate = checked > 0 && checked < ids.length;
                  }}
                  onChange={(e) => change(ids, e.target.checked)}
                />
              )}
              <strong>{a.name || a.identity || "Unknown app"}</strong>
            </label>
            {a.windows.map((w, i) => (
              <label className="check" key={w.id}>
                {change && (
                  <input
                    type="checkbox"
                    checked={picked.has(w.id)}
                    onChange={(e) => change([w.id], e.target.checked)}
                  />
                )}
                Window {i + 1} · {w.state ?? "State unavailable"} ·{" "}
                {rect(w.bounds)}
              </label>
            ))}
          </section>
        );
      })}
    </>
  );
}
export default function Protection({
  id,
  items,
  close,
}: {
  id?: string;
  items: Workspace[];
  close: () => void;
}) {
  const [tab, go] = useState(id ? "History" : "Recovery");
  const [info, update] = useState<ProtectionInfo>();
  const [options, edit] = useState<Limits>();
  const [error, warn] = useState("");
  const [note, tell] = useState("");
  const [busy, lock] = useState(false);
  const [rows, list] = useState<Revision[]>([]);
  const [query, search] = useState("");
  const [label, setLabel] = useState("");
  const [revision, show] = useState<Previous & { key: string }>();
  const [checkpoint, preview] = useState<Layout>();
  const [selection, select] = useState<string[]>([]);
  const [name, rename] = useState("");
  const [restore, activate] = useState<Workspace>();
  const [chosen, pick] = useState<string[]>(id ? [id] : []);
  const [archive, read] = useState<ArchivePreview>();
  const [inspected, inspect] = useState<{ index: number; rows: Resource[] }>();
  const [choices, choose] = useState<Choice[]>([]);
  const [settings, include] = useState(false);
  const [confirm, ask] = useState<{
    title: string;
    submit: () => Promise<void>;
  }>();
  const reload = () => location.reload();
  function refresh(next: ProtectionInfo) {
    update(next);
    edit(next.options);
  }
  async function run(task: () => Promise<void>, success = "") {
    if (busy) return;
    lock(true);
    warn("");
    tell("");
    try {
      await task();
      tell(success);
    } catch (e) {
      warn(typeof e === "string" ? e : "Check the backup or try again.");
    } finally {
      lock(false);
    }
  }
  useEffect(() => {
    void protect("Overview", {})
      .then(refresh)
      .catch(() => warn("Storage unavailable"));
    if (id)
      void protect("History", { id })
        .then(list)
        .catch(() => warn("History unavailable"));
  }, [id]);
  useEffect(
    () => () => {
      if (archive)
        void protect("Cancel", { token: archive.token }).catch(() => {});
    },
    [archive],
  );
  function leave() {
    if (busy || restore) return;
    if (confirm) ask(undefined);
    else if (revision) show(undefined);
    else if (archive) read(undefined);
    else if (checkpoint) preview(undefined);
    else if (info?.hold)
      void run(async () => {
        await protect("Resolve", { discard: false });
        reload();
      });
    else close();
  }
  const session = info?.session;
  const active = items.find((w) => w.id === session?.active);
  function patch(x: Partial<Limits>) {
    if (options) edit({ ...options, ...x });
  }
  function numeric(
    key: "days" | "count" | "mib" | "copies" | "minutes",
    title: string,
    max: number,
    min = 1,
  ) {
    return (
      <label>
        {title}
        <input
          type="number"
          value={options?.[key] || ""}
          min={min}
          max={max}
          onChange={(e) => patch({ [key]: Number(e.target.value) })}
        />
      </label>
    );
  }
  function check(key: "recovery" | "backups", text: string) {
    return (
      <label className="check">
        <input
          type="checkbox"
          checked={options?.[key] ?? false}
          onChange={(e) =>
            patch({
              [key]: e.target.checked,
              ...(key === "recovery" && !e.target.checked
                ? { minutes: 0 }
                : {}),
            })
          }
        />
        {text}
      </label>
    );
  }
  function choice(i: number, patch: Partial<Choice>) {
    choose(choices.map((c, n) => (i === n ? { ...c, ...patch } : c)));
  }
  const save = options && (
    <button
      className="primary"
      onClick={() =>
        run(async () => {
          const next = await protect("Options", { value: options });
          if (info?.hold && !next.hold) reload();
          refresh(next);
          preview(undefined);
        }, "Preferences saved")
      }
    >
      Save preferences
    </button>
  );
  const title = items.find((w) => w.id === id)?.name;
  const panel = (
    <dialog
      className="vault"
      aria-label="Workspace protection"
      ref={showModal}
      onCancel={(e) => {
        e.preventDefault();
        e.stopPropagation();
        leave();
      }}
    >
      <header>
        <h2>
          {info?.hold ? "Interrupted session" : title || "Recovery & backups"}
        </h2>
        <button disabled={busy} onClick={leave}>
          {confirm || revision || archive || checkpoint
            ? "Back"
            : info?.hold
              ? "Dismiss"
              : "Close"}
        </button>
      </header>
      <fieldset disabled={busy}>
        {confirm ? (
          <>
            <h3 aria-live="polite">{confirm.title}</h3>
            <p>
              Review the selection before continuing. Launch approvals still
              apply.
            </p>
            <footer>
              <button autoFocus onClick={() => ask(undefined)}>
                Cancel
              </button>
              <button
                className="primary"
                onClick={() => {
                  ask(undefined);
                  void run(confirm.submit);
                }}
              >
                Confirm
              </button>
            </footer>
          </>
        ) : !info || !options ? (
          <p>Loading…</p>
        ) : (
          <>
            {!info.hold && !archive && !revision && !checkpoint && (
              <div className="switch">
                {(id ? ["History", "Backups"] : tabs).map((t) => (
                  <button
                    key={t}
                    aria-pressed={tab === t}
                    onClick={() => {
                      go(t);
                      warn("");
                      tell("");
                    }}
                  >
                    {t}
                  </button>
                ))}
              </div>
            )}
            {tab === "History" &&
              id &&
              (revision ? (
                <>
                  <button onClick={() => show(undefined)}>
                    Back to history
                  </button>
                  <h3>{revision.data.name}</h3>
                  {revision.layout && (
                    <LayoutPreview layout={revision.layout} />
                  )}
                  {revision.resources.map((r, i) => (
                    <p key={i}>
                      {r.kind} · {r.name} {r.target}
                    </p>
                  ))}
                  {!revision.resources.length && !revision.layout && (
                    <p>Empty workspace</p>
                  )}
                  <button
                    className="primary"
                    onClick={() =>
                      ask({
                        title:
                          "Replace this configuration? The current version will be kept.",
                        submit: async () => {
                          await protect("Revert", {
                            id,
                            key: revision.key,
                            current: revision.current,
                          });
                          reload();
                        },
                      })
                    }
                  >
                    Restore version
                  </button>
                  <label>
                    New workspace name
                    <input
                      value={name}
                      maxLength={80}
                      onChange={(e) => rename(e.target.value)}
                    />
                  </label>
                  <button
                    disabled={!name.trim()}
                    onClick={() =>
                      run(async () => {
                        await protect("Revert", {
                          id,
                          key: revision.key,
                          current: revision.current,
                          name,
                        });
                        reload();
                      })
                    }
                  >
                    Save as new workspace
                  </button>
                </>
              ) : (
                <>
                  <p>
                    Previous layouts and resource lists are saved on change.
                    Named points stay protected until released.
                  </p>
                  <div className="toolbar">
                    <input
                      placeholder="Restore point name"
                      aria-label="Restore point name"
                      maxLength={80}
                      value={label}
                      onChange={(e) => setLabel(e.target.value)}
                    />
                    <button
                      disabled={!label.trim()}
                      className="primary"
                      onClick={() =>
                        run(async () => {
                          list(await protect("Point", { id, label }));
                          setLabel("");
                        }, "Restore point saved")
                      }
                    >
                      Save point
                    </button>
                  </div>
                  <input
                    type="search"
                    placeholder="Search history"
                    aria-label="Search history"
                    value={query}
                    onChange={(e) => search(e.target.value)}
                  />
                  {!rows.length && <p>No previous versions yet.</p>}
                  {rows.map((r) => {
                    const text = r.label || "Automatic";
                    const line = [
                      time(r.stamp),
                      count(r.windows, "window"),
                      count(r.resources, "resource"),
                    ].join(" · ");
                    return (
                      (text + " " + line)
                        .toLowerCase()
                        .includes(query.toLowerCase()) && (
                        <section key={r.id}>
                          <header>
                            <strong>{text}</strong>
                            <button
                              onClick={() =>
                                run(async () => {
                                  show({
                                    ...(await protect("Preview", {
                                      id,
                                      key: r.id,
                                    })),
                                    key: r.id,
                                  });
                                })
                              }
                            >
                              Preview
                            </button>
                          </header>
                          <p>{line}</p>
                          {r.label && (
                            <button
                              onClick={() =>
                                ask({
                                  title:
                                    "Release this point to automatic cleanup?",
                                  submit: async () =>
                                    list(
                                      await protect("Release", {
                                        id,
                                        key: r.id,
                                      }),
                                    ),
                                })
                              }
                            >
                              Release protection
                            </button>
                          )}
                        </section>
                      )
                    );
                  })}
                </>
              ))}
            {tab === "Recovery" && (
              <>
                <p>
                  Recover window arrangements only. Unsaved content, tabs and
                  app state cannot be recovered.
                </p>
                {info.hold && (
                  <strong>Automation is paused until you decide.</strong>
                )}
                {active && (active.layout || active.resources) && (
                  <button
                    onClick={() =>
                      ask({
                        title: "Switch to " + active.name + "?",
                        submit: async () => {
                          await protect("Resolve", { discard: false });
                          activate(active);
                        },
                      })
                    }
                  >
                    Restore last workspace · {active.name}
                  </button>
                )}
                {session?.pending &&
                  (!checkpoint ? (
                    <button
                      className="primary"
                      onClick={() =>
                        run(async () => {
                          preview(
                            await protect("Checkpoint", {
                              key: session.pending!,
                            }),
                          );
                          select([]);
                        })
                      }
                    >
                      Preview checkpoint · {time(session.stamp!)}
                    </button>
                  ) : (
                    <>
                      <LayoutPreview
                        layout={checkpoint}
                        selected={selection}
                        change={(ids, on) =>
                          select(
                            on
                              ? [...new Set([...selection, ...ids])]
                              : selection.filter((v) => !ids.includes(v)),
                          )
                        }
                      />
                      <label>
                        Recovered workspace name
                        <input
                          maxLength={80}
                          value={name}
                          onChange={(e) => rename(e.target.value)}
                        />
                      </label>
                      <button
                        className="primary"
                        disabled={!name.trim() || !selection.length}
                        onClick={() =>
                          ask({
                            title:
                              "Save and restore " +
                              count(selection.length, "selected window") +
                              "?",
                            submit: async () =>
                              activate(
                                await protect("Recover", {
                                  name,
                                  selection,
                                  key: session.pending!,
                                }),
                              ),
                          })
                        }
                      >
                        Save & restore selected
                      </button>
                    </>
                  ))}
                {(session?.pending || session?.active) && (
                  <button
                    onClick={() =>
                      ask({
                        title: "Discard the previous recovery offer?",
                        submit: async () => {
                          await protect("Resolve", { discard: true });
                          reload();
                          preview(undefined);
                        },
                      })
                    }
                  >
                    Discard recovery
                  </button>
                )}
                {session?.live && (
                  <small>Last checkpoint · {time(session.live)}</small>
                )}
                {check("recovery", "Remember the last successful workspace")}
                {options.recovery && (
                  <>
                    <label className="check">
                      <input
                        type="checkbox"
                        checked={!!options.minutes}
                        onChange={() =>
                          patch({ minutes: options.minutes ? 0 : 15 })
                        }
                      />
                      Periodically save my desktop layout
                    </label>
                    {!!options.minutes &&
                      numeric(
                        "minutes",
                        "Interval in minutes (5–1440)",
                        1440,
                        5,
                      )}
                    <p>
                      Stores app names, identities, executable paths, display
                      and window geometry locally. No titles or screen images.
                      Turning checkpoints off clears them.
                    </p>
                  </>
                )}
                {save}
              </>
            )}
            {tab === "Retention" && (
              <>
                <p>
                  History · {bytes(info.history)} &nbsp; Checkpoints ·{" "}
                  {bytes(info.checkpoints)} &nbsp; Backups ·{" "}
                  {bytes(info.backups)}
                </p>
                {numeric("count", "Automatic versions per workspace", 500)}
                {numeric("days", "Maximum age in days", 3650)}
                {numeric(
                  "mib",
                  "MiB per workspace and per backup folder",
                  4096,
                )}
                {numeric("copies", "Automatic backup files", 100)}
                <p>
                  The newest copy and named points are retained. Saving applies
                  cleanup.
                </p>
                {save}
              </>
            )}
            {tab === "Backups" && (
              <>
                <p>
                  Unencrypted backups include private paths, URLs, app
                  identities and rule settings. Use a trusted local folder.
                </p>
                {archive ? (
                  <>
                    <h3>{archive.summary.os} · Import preview</h3>
                    <p>
                      Rules import disabled. Replacing also disables existing
                      rules. Copies use independent identities.
                    </p>
                    {archive.summary.items.map((w, i) => {
                      const c = choices[i];
                      return (
                        <section key={i}>
                          <header>
                            <strong>{w.name}</strong>
                            <select
                              aria-label={"Action for " + w.name}
                              value={c.decision}
                              onChange={(e) =>
                                choice(i, {
                                  decision: e.target
                                    .value as Choice["decision"],
                                })
                              }
                            >
                              <option>Copy</option>
                              {w.conflict && <option>Replace</option>}
                              <option>Skip</option>
                            </select>
                          </header>
                          <p>
                            {count(w.windows, "window")} ·{" "}
                            {count(w.resources, "resource")} ·{" "}
                            {count(w.rules, "rule")}
                          </p>
                          {w.existing && (
                            <small>Existing workspace · {w.existing}</small>
                          )}
                          {w.incompatible && (
                            <p>
                              This layout belongs to another platform and will
                              be skipped. Relocate or omit local paths.
                            </p>
                          )}
                          {w.resources > 0 && (
                            <button
                              aria-expanded={inspected?.index === i}
                              onClick={() =>
                                inspected?.index === i
                                  ? inspect(undefined)
                                  : run(async () =>
                                      inspect({
                                        index: i,
                                        rows: await protect("Inspect", {
                                          token: archive.token,
                                          index: i,
                                        }),
                                      }),
                                    )
                              }
                            >
                              Review resources
                            </button>
                          )}
                          {inspected?.index === i &&
                            inspected.rows.map((r, j) => (
                              <div key={j}>
                                <small>
                                  {r.kind} ·{" "}
                                  {j in c.edits
                                    ? (c.edits[j] ?? "Omitted")
                                    : r.target}
                                </small>
                                {r.kind !== "Website" && (
                                  <button
                                    onClick={() =>
                                      run(async () => {
                                        const path = await chooseResource(
                                          r.kind,
                                        );
                                        if (path)
                                          choice(i, {
                                            edits: { ...c.edits, [j]: path },
                                          });
                                      })
                                    }
                                  >
                                    Relocate
                                  </button>
                                )}
                                <button
                                  onClick={() =>
                                    choice(i, {
                                      edits: { ...c.edits, [j]: null },
                                    })
                                  }
                                >
                                  Omit
                                </button>
                              </div>
                            ))}
                        </section>
                      );
                    })}
                    {archive.summary.full && (
                      <label className="check">
                        <input
                          type="checkbox"
                          checked={settings}
                          onChange={() => include(!settings)}
                        />
                        Replace appearance, shortcuts, switching and retention
                        preferences
                      </label>
                    )}
                    <button
                      className="primary"
                      onClick={() =>
                        ask({
                          title: "Import the selected configurations?",
                          submit: async () => {
                            await protect("Import", {
                              token: archive.token,
                              choices,
                              settings,
                            });
                            reload();
                          },
                        })
                      }
                    >
                      Import selected
                    </button>
                    <button onClick={() => read(undefined)}>
                      Cancel import
                    </button>
                  </>
                ) : (
                  <>
                    {items.map((w) => (
                      <label className="check" key={w.id}>
                        <input
                          type="checkbox"
                          checked={chosen.includes(w.id)}
                          onChange={() =>
                            pick(
                              chosen.includes(w.id)
                                ? chosen.filter((v) => v !== w.id)
                                : [...chosen, w.id],
                            )
                          }
                        />
                        {w.name}
                      </label>
                    ))}
                    <div>
                      <button
                        className="primary"
                        disabled={!chosen.length}
                        onClick={() =>
                          run(async () => {
                            await protect("Export", { ids: chosen });
                          }, "Backup saved")
                        }
                      >
                        Export selected
                      </button>
                      <button
                        onClick={() =>
                          run(async () => {
                            await protect("Export", { ids: null });
                          }, "Backup saved")
                        }
                      >
                        Export all & settings
                      </button>
                    </div>
                    <button
                      onClick={() =>
                        run(async () => {
                          const file = await protect("Open", {});
                          include(false);
                          choose(
                            file.summary.items.map(() => ({
                              decision: "Copy",
                              edits: {},
                            })),
                          );
                          inspect(undefined);
                          read(file);
                        })
                      }
                    >
                      Open backup…
                    </button>
                    <h3>Automatic local backups</h3>
                    {check("backups", "Back up configuration changes")}
                    <button
                      onClick={() =>
                        run(async () => {
                          update(await protect("Folder", {}));
                        })
                      }
                    >
                      Choose folder…
                    </button>
                    <small>
                      {info.folder || "No folder selected"}
                      {info.latest && " · Last backup " + time(info.latest)}
                    </small>
                    {save}
                  </>
                )}
              </>
            )}
          </>
        )}
      </fieldset>
      {error || info?.error ? (
        <p role="alert">{error || info?.error}</p>
      ) : (
        <p role="status">{busy ? "Working…" : note}</p>
      )}
      {restore && <Restore item={restore} automatic={reload} />}
    </dialog>
  );
  return createPortal(panel, document.body);
}
