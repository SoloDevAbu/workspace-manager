import { Displays } from "./Displays";
import { useEffect, useRef, useState } from "react";
import { count } from "./model";
import { Results, rect, rows } from "./RunningApps";

import type { Workspace } from "./model";
import {
  beginCapture,
  cancelCapture,
  saveCapture,
  loadLayout,
  clearLayout,
  type Layout,
} from "./native";

type Finish = (item?: Workspace) => void;
export function Capture({
  item,
  finish,
}: {
  item: Workspace | null;
  finish: Finish;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const [scan, setScan] = useState<Awaited<ReturnType<typeof beginCapture>>>();
  const [chosen, set] = useState(new Set<object>());
  const [name, rename] = useState("");
  const [review, show] = useState(false);
  const [error, warn] = useState("");
  const [busy, lock] = useState(false);
  const [version, retry] = useState(0);
  useEffect(() => {
    const el = ref.current!;
    el.showModal();
    return () => el.close();
  }, []);
  useEffect(() => {
    let active = true;
    let expiry: ReturnType<typeof setTimeout> | undefined;
    let key: string | undefined;
    const cancel = () => {
      if (key) void cancelCapture(key).catch(() => {});
      key = undefined;
    };
    beginCapture().then(
      (data) => {
        key = data[0];
        if (active) {
          setScan(data);
          expiry = setTimeout(() => {
            cancel();
            setScan(undefined);
            set(new Set());
            warn("Preview expired. Scan again to choose windows.");
          }, 300000);
        } else cancel();
      },
      () => {
        if (active)
          warn("Couldn’t read the desktop. Check window access and try again.");
      },
    );
    return () => {
      active = false;
      clearTimeout(expiry);
      cancel();
    };
  }, [version]);
  const report = scan?.[1];
  const apps = report?.apps ?? [];
  const selection = apps.flatMap((a, app) => {
    const windows = a.windows.flatMap((w, i) => (chosen.has(w) ? [i] : []));
    return windows.length || chosen.has(a.pids) ? [{ app, windows }] : [];
  });
  const total = selection.reduce((n, a) => n + a.windows.length, 0);
  async function save() {
    if (!scan || busy) return;
    lock(true);
    try {
      finish(await saveCapture(scan[0], selection, item ?? name.trim()));
    } catch (e) {
      warn(typeof e === "string" ? e : "Save failed");
      lock(false);
    }
  }
  const close = () => {
    if (!busy) finish();
  };
  return (
    <dialog
      ref={ref}
      className="running capture"
      aria-label="Capture current desktop"
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
    >
      <header>
        <h2>{review ? "Review layout" : "Capture current desktop"}</h2>
        <button disabled={busy} onClick={close}>
          Cancel
        </button>
      </header>
      <p>
        {item?.name ?? "New workspace"} · Review within 5 minutes. Selected
        apps, executable locations and window geometry stay on this device.
        Window titles aren’t saved.
      </p>
      {error && (
        <p role="alert">
          {error}{" "}
          <button
            onClick={() => {
              warn("");
              show(false);
              setScan(undefined);
              set(new Set());
              retry(version + 1);
            }}
          >
            Scan again
          </button>
        </p>
      )}
      {!error && !scan && <p role="status">Scanning desktop…</p>}
      {report && (
        <>
          <header>
            <strong aria-live="polite">
              {count(selection.length, "app")} · {count(total, "window")}{" "}
              selected
            </strong>
            {review ? (
              <button
                disabled={busy}
                onClick={() => {
                  show(false);
                  warn("");
                }}
              >
                Back
              </button>
            ) : (
              <>
                <button
                  title="Include every app, even when filtered"
                  onClick={() =>
                    set(new Set<object>(apps.flatMap<object>(rows)))
                  }
                >
                  Select all
                </button>
                <button onClick={() => set(new Set())}>Deselect all</button>
              </>
            )}
            <button
              className="primary"
              disabled={
                busy || !selection.length || (review && !item && !name.trim())
              }
              onClick={() => {
                if (review) void save();
                else {
                  show(true);
                  ref.current?.scrollTo(0, 0);
                }
              }}
            >
              {review
                ? item?.layout
                  ? "Replace layout"
                  : "Save layout"
                : "Review"}
            </button>
          </header>
          {review ? (
            <>
              {!item && (
                <label>
                  Workspace name
                  <input
                    autoFocus
                    value={name}
                    maxLength={80}
                    onChange={(e) => rename(e.target.value)}
                  />
                </label>
              )}
              {item?.layout && (
                <p className="guidance">
                  This replaces the saved layout. Configured resources stay the
                  same.
                </p>
              )}
              {(report.access === "Limited" ||
                report.issues.length > 0 ||
                selection.some(
                  (s) =>
                    !apps[s.app].identity ||
                    !s.windows.length ||
                    s.windows.some(
                      (i) =>
                        !apps[s.app].windows[i].bounds ||
                        apps[s.app].windows[i].display === null ||
                        !apps[s.app].windows[i].state,
                    ),
                )) && (
                <p className="guidance">
                  Partial capture. Some identities, windows or properties may be
                  missing.
                </p>
              )}
              {selection.map(({ app, windows }) => (
                <section className="guidance" key={app}>
                  <strong>{apps[app].name || "Unknown application"}</strong> ·{" "}
                  {apps[app].identity ?? "Identity unavailable"}
                  {windows.map((i) => (
                    <p key={i}>
                      {apps[app].windows[i].title || "Untitled"} ·{" "}
                      {rect(apps[app].windows[i].bounds)}
                    </p>
                  ))}
                </section>
              ))}
            </>
          ) : (
            <Results report={report} pick={{ chosen, set }} />
          )}
        </>
      )}
    </dialog>
  );
}

export function Saved({ item, finish }: { item: Workspace; finish: Finish }) {
  const [data, set] = useState<Layout>();
  const [Editor, edit] = useState<typeof import("./editor/Editor").default>();
  const [remove, ask] = useState(false);
  const [error, fail] = useState(false);
  const key = item.layout!.id;
  useEffect(() => {
    loadLayout(key).then(set, () => fail(true));
  }, [key]);
  return (
    <section>
      {error && (
        <p role="alert">
          Layout unavailable. Reopen this workspace and try again.
        </p>
      )}
      {data ? (
        <>
          <strong>
            {data.os} · {data.units} ·{" "}
            {new Date(item.layout!.captured).toLocaleString()}
          </strong>
          {(data.access === "Limited" || data.issues.length > 0) && (
            <p>Partial detection at capture</p>
          )}
          <button
            type="button"
            onClick={() =>
              void import("./editor/Editor").then(
                (m) => edit(() => m.default),
                () => fail(true),
              )
            }
          >
            Edit layout
          </button>
          {Editor && (
            <Editor
              item={item}
              layout={data}
              close={() => edit(undefined)}
              finish={finish}
            />
          )}
          <Displays data={data} item={item} />
          {data.apps.map((a) => (
            <details className="guidance" key={a.id}>
              <summary>
                {a.name || "Unknown application"} ·{" "}
                {count(a.windows.length, "window")}
              </summary>
              <small>
                {a.kind} · {a.identity}
              </small>
              {a.windows.map((w) => (
                <p key={w.id}>
                  {w.state ?? "Unknown"} · {rect(w.bounds)} · Display{" "}
                  {data.displays.findIndex((d) => d.id === w.display) + 1 ||
                    "?"}
                </p>
              ))}
            </details>
          ))}
          <button
            type="button"
            className={remove ? "danger" : "delete-layout"}
            onClick={() => {
              if (!remove) ask(true);
              else
                void clearLayout(item.id, key).then(finish, () => fail(true));
            }}
          >
            {remove ? "Confirm layout deletion" : "Delete layout"}
          </button>
          {remove && (
            <button type="button" onClick={() => ask(false)}>
              Keep layout
            </button>
          )}
        </>
      ) : (
        !error && "Loading layout…"
      )}
    </section>
  );
}
