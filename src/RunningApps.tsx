import { useEffect, useMemo, useState } from "react";
import { Search, ChevronDown, AppWindow } from "./icons";
import { detectRunning, requestAccessibility } from "./native";
import {
  filterApps,
  problems,
  states,
  type Application,
  type Report,
  type Rect,
} from "./detection";
import { count } from "./model";

export type PickRows = {
  chosen: Set<object>;
  set: (next: Set<object>) => void;
};
export const rows = (a: Application) =>
  a.windows.length ? a.windows : [a.pids];
export function CheckRows({
  pick,
  values,
  label,
}: {
  pick: PickRows;
  values: object[];
  label: string;
}) {
  const { chosen, set } = pick;
  const all = values.every((v) => chosen.has(v));
  return (
    <input
      type="checkbox"
      aria-label={label}
      checked={all}
      ref={(el) => {
        if (el) el.indeterminate = !all && values.some((v) => chosen.has(v));
      }}
      onChange={() => {
        const next = new Set(chosen);
        for (const v of values)
          if (all) next.delete(v);
          else next.add(v);
        set(next);
      }}
    />
  );
}
export function rect(value: Rect | null) {
  return value
    ? `${value.width} × ${value.height} at (${value.x}, ${value.y})`
    : "Bounds unavailable";
}
export function AppRow({
  app,
  expand,
  pick,
}: {
  pick?: PickRows;
  app: Application;
  expand: boolean;
}) {
  const [open, set] = useState(expand);
  return (
    <section className="appRow">
      <div className="groupHeading">
        {pick && (
          <CheckRows
            pick={pick}
            values={rows(app)}
            label={"Select " + (app.name || "application")}
          />
        )}
        <button
          className="appSummary"
          aria-expanded={open}
          onClick={() => set(!open)}
        >
          <span className="appIcon">
            <AppWindow />
          </span>
          <span className="appLabel">
            <strong>{app.name || "Unknown application"}</strong>
            <small>
              {app.identity ?? "Identity unavailable"} · PID{" "}
              {app.pids.join(", ")}
            </small>
          </span>
          <small>{count(app.windows.length, "window")}</small>
          <ChevronDown />
        </button>
      </div>
      {open &&
        (app.windows.length ? (
          app.windows.map((w, i) => (
            <div className="windowRow" key={i}>
              <div>
                {pick && (
                  <CheckRows
                    pick={pick}
                    values={[w]}
                    label={"Select " + (w.title || "window " + (i + 1))}
                  />
                )}{" "}
                <strong>{w.title || "Title unavailable"}</strong>
                <p>
                  PID {w.pid} · {w.state ?? "State unknown"}
                  {w.visible === null
                    ? " · Visibility unknown"
                    : w.visible
                      ? " · Visible"
                      : " · Hidden"}
                </p>
              </div>
              <div>
                <span>
                  {w.display === null
                    ? "Display unknown"
                    : "Display " + (w.display + 1)}
                  {w.dpi !== null && " · " + w.dpi + " DPI"}
                </span>
                <p>{rect(w.bounds)}</p>
              </div>
            </div>
          ))
        ) : (
          <p className="windowRow">No windows reported for this application.</p>
        ))}
    </section>
  );
}
export function Results({ report, pick }: { pick?: PickRows; report: Report }) {
  const [query, search] = useState("");
  const [state, filter] = useState("");
  const [request, message] = useState("");
  const apps = useMemo(
    () => filterApps(report.apps, query, state),
    [report.apps, query, state],
  );
  const windows = apps.reduce((n, a) => n + a.windows.length, 0);
  const limited = report.access === "Limited";
  async function authorize() {
    message("Requesting access…");
    try {
      await requestAccessibility();
      message(
        pick
          ? "Review Accessibility in System Settings, then cancel and start a new capture."
          : "Review Accessibility in System Settings, then refresh to recheck access.",
      );
    } catch {
      message(
        "Could not request access. Check Privacy & Security in System Settings.",
      );
    }
  }
  return (
    <>
      {limited && (
        <section className="guidance">
          <strong>Limited access</strong>
          <p>
            Allow Accessibility in System Settings to include window titles,
            minimized windows and fullscreen states. Screen Recording is not
            needed.
          </p>
          <button
            disabled={request === "Requesting access…"}
            onClick={authorize}
          >
            Request Accessibility access
          </button>
          <p className="app-count" aria-live="polite">
            {request}
          </p>
        </section>
      )}
      {!!report.issues.length && (
        <p className="guidance" role="status">
          Partial results. {report.issues.map((k) => problems[k]).join(" ")}
        </p>
      )}
      <div className="displays" role="group" aria-label="Connected displays">
        {report.displays.map((d, i) => (
          <section key={i}>
            <strong>
              <span
                aria-hidden="true"
                style={{ aspectRatio: d.bounds.width / d.bounds.height }}
              />
              Display {i + 1}
              {d.primary ? " · Primary" : ""}
            </strong>
            <p>
              {rect(d.bounds)} {report.access === "Standard" ? "px" : "pt"} ·{" "}
              {d.scale === null
                ? "Scale unavailable"
                : Math.round(d.scale * 100) + "%"}
            </p>
            <details>
              <summary>Display details</summary>
              <small>Work area · {rect(d.work)}</small>
              {d.id && <small>ID · {d.id}</small>}
            </details>
          </section>
        ))}
      </div>
      <div className="toolbar">
        <label className="search">
          <Search />
          <input
            type="search"
            value={query}
            onChange={(e) => search(e.target.value)}
            aria-label="Search apps and windows"
            placeholder="Search apps and windows"
          />
        </label>
        <label className="sort">
          <select
            aria-label="Window state"
            value={state}
            onChange={(e) => filter(e.target.value)}
          >
            <option value="">All states</option>
            {[...states, "Unknown"].map((value) => (
              <option key={value}>{value}</option>
            ))}
          </select>
        </label>
      </div>
      <p className="app-count" aria-live="polite">
        {count(apps.length, "app")} · {count(windows, "window")} ·{" "}
        {count(report.displays.length, "display")}
      </p>
      {apps.map((app) => (
        <AppRow
          key={app.pids[0] + ":" + !!(query || state)}
          app={app}
          pick={pick}
          expand={!!(query || state)}
        />
      ))}
      {!apps.length && (
        <p className="center empty">
          {!report.apps.length ? (
            "No user applications detected. Open an app and try again."
          ) : (
            <>
              No matches. Try another search or window state.
              <button
                onClick={() => {
                  search("");
                  filter("");
                }}
              >
                Clear filters
              </button>
            </>
          )}
        </p>
      )}
    </>
  );
}

export function RunningApps({
  status,
  action,
}: {
  action?: React.ReactNode;
  status: string;
}) {
  const supported = status === "Ready · Windows" || status === "Ready · macOS";
  const [version, refresh] = useState(0);
  const [result, set] = useState<Report | "error">();
  useEffect(() => {
    if (!supported) return;
    const controller = new AbortController();
    detectRunning(controller.signal).then(
      (data) => {
        if (!controller.signal.aborted) set(data);
      },
      () => {
        if (!controller.signal.aborted) set("error");
      },
    );
    return () => {
      controller.abort();
    };
  }, [supported, version]);
  return (
    <div className="running">
      <header>
        <h1>Running Apps</h1>
        {action}
        {supported && (
          <button
            className="primary"
            disabled={!result}
            onClick={() => {
              set(undefined);
              refresh((v) => v + 1);
            }}
          >
            Refresh
          </button>
        )}
      </header>
      {!supported ? (
        <p className="center empty">
          Native detection is unavailable here. Open the Windows or macOS app to
          inspect and restore windows.
        </p>
      ) : (
        <>
          <p className="caption">
            Refresh to rescan. Only the windows you choose during capture are
            saved.
          </p>
          {!result ? (
            <p role="status">Checking applications and displays…</p>
          ) : result === "error" ? (
            <p role="alert">Detection failed. Refresh to try again.</p>
          ) : (
            <Results report={result} />
          )}
        </>
      )}
    </div>
  );
}
