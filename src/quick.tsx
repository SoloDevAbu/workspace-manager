import { createRoot } from "react-dom/client";
import { useState, useRef, useMemo, useEffect, useLayoutEffect } from "react";
import { Search, Star } from "./icons";
import {
  quickAction,
  quickList,
  nativeDesktop,
  type Catalog,
  type Entry,
} from "./native";
import { Badge } from "./Badge";
import "./style.css";
import "./quick.css";

type Row = { id: string; label: string; item?: Entry; recent?: boolean };
const commands: Row[] = [
  { id: "create", label: "Create workspace" },
  { id: "capture", label: "Capture current desktop" },
  { id: "running", label: "Open Running Apps" },
  { id: "settings", label: "Open Settings" },
];
function index({ items, recent, session }: Catalog) {
  const rows: Row[] = [],
    edit: Row[] = [];
  const rank = (w: Entry) =>
    w.favorite ? -1 : recent.includes(w.id) ? recent.indexOf(w.id) : 10;
  for (const item of items.sort(
    (a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name),
  )) {
    if (item.ready)
      rows.push({
        id: item.id,
        label: item.name,
        item,
        recent: recent.includes(item.id),
      });
    edit.push({ id: "edit:" + item.id, label: "Edit " + item.name, item });
  }
  if (session?.previous)
    rows.push({ id: "previous", label: "Switch to Previous Workspace" });
  if (session?.undo) rows.push({ id: "undo", label: "Undo Last Switch" });
  return rows.concat(commands, edit).map((r) => ({
    ...r,
    match: (
      (r.id === r.item?.id ? "restore workspace " : "") + r.label
    ).toLowerCase(),
  }));
}

// The native switcher is 440px tall. Keep the visible page, its neighbors
// and the active descendant mounted, including when keyboard navigation wraps.
const rowHeight = 46;
function Quick() {
  const [data, set] = useState<Catalog>();
  const [query, search] = useState("");
  const [at, select] = useState(0);
  const [first, scroll] = useState(0);
  const active = useRef<HTMLDivElement>(null);
  const [error, warn] = useState("");
  const field = useRef<HTMLInputElement>(null);
  const busy = useRef(false);
  const all = useMemo(() => (data ? index(data) : []), [data]);
  const rows = useMemo(() => {
    const terms = query.toLowerCase().trim().split(/\s+/);
    return query
      ? all.filter((r) => terms.every((t) => r.match.includes(t)))
      : all;
  }, [all, query]);
  useEffect(() => {
    function open(d: Catalog) {
      document.documentElement.dataset.theme = d.theme;
      search("");
      select(0);
      scroll(0);
      warn("");
      set(d);
      busy.current = false;
      field.current?.focus();
    }
    void quickList(open)
      .then(open)
      .catch(() => warn("Switcher unavailable"));
  }, []);
  useEffect(() => {
    if (data?.probe) requestAnimationFrame(() => void quickAction("paint"));
  }, [data]);
  useLayoutEffect(() => {
    active.current?.scrollIntoView({ block: "nearest" });
  }, [rows, at]);
  const visible = Array.from(
    { length: Math.min(24, Math.max(0, rows.length - first)) },
    (_, i) => i + first,
  );
  if (rows[at] && !visible.includes(at)) visible.push(at);
  function run(id: string) {
    if (busy.current && id !== "dismiss") return;
    busy.current = true;
    void quickAction(id).catch(() => {
      busy.current = false;
      warn("Action unavailable");
    });
  }
  return (
    <div
      className="palette"
      onKeyDown={(e) => {
        if (e.key === "Escape" && !e.repeat && !e.nativeEvent.isComposing) {
          e.preventDefault();
          run("dismiss");
        }
      }}
    >
      <header>
        <Search />
        <input
          type="search"
          role="combobox"
          aria-label="Find workspace or command"
          placeholder="Find a workspace or command…"
          ref={field}
          aria-controls="results"
          aria-expanded="true"
          aria-activedescendant={error ? undefined : rows[at]?.id}
          autoComplete="off"
          value={query}
          onChange={(e) => {
            warn("");
            search(e.target.value);
            select(0);
            scroll(0);
          }}
          onKeyDown={(e) => {
            if (error || !rows.length || e.nativeEvent.isComposing) return;
            if (e.key === "Enter" && !e.repeat) run(rows[at].id);
            if (["ArrowUp", "ArrowDown"].includes(e.key)) {
              e.preventDefault();
              select(
                (at + rows.length + (e.key === "ArrowUp" ? -1 : 1)) %
                  rows.length,
              );
            }
          }}
        />
        <button title="Dismiss" onClick={() => run("dismiss")}>
          Esc
        </button>
      </header>
      <div
        onScroll={(e) =>
          scroll(
            Math.max(
              0,
              Math.floor(e.currentTarget.scrollTop / (rowHeight * 8)) * 8 - 8,
            ),
          )
        }
        role="listbox"
        id="results"
        aria-label="Results"
      >
        {error || !rows.length ? (
          <p role="status">
            {error ||
              (data ? "No matching workspaces or commands" : "Loading…")}
          </p>
        ) : (
          <div
            style={{ position: "relative", height: rowHeight * rows.length }}
          >
            {visible.map((i) => {
              const { id, item, label, recent } = rows[i];
              return (
                <div
                  role="option"
                  style={{
                    position: "absolute",
                    width: "100%",
                    height: rowHeight,
                    top: rowHeight * i,
                  }}
                  id={id}
                  key={id}
                  aria-posinset={i + 1}
                  aria-setsize={rows.length}
                  aria-selected={at === i}
                  ref={at === i ? active : null}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => run(id)}
                >
                  {item ? (
                    <Badge item={item} />
                  ) : (
                    <span className="badge Slate" aria-hidden="true">
                      ↗
                    </span>
                  )}
                  <b title={label}>{label}</b>
                  {id === item?.id && item.favorite && (
                    <Star aria-label="Favorite" />
                  )}
                  {data?.session?.active === id ? (
                    <small>{data.session.partial ? "Partial" : "Active"}</small>
                  ) : (
                    recent && <small>Recent</small>
                  )}
                  {data?.keys[id] && <kbd>{data.keys[id]}</kbd>}
                </div>
              );
            })}
          </div>
        )}
      </div>
      {!error && rows.length > 0 && (
        <footer>
          <span>
            <kbd>↑</kbd> <kbd>↓</kbd> Navigate
          </span>
          <span>
            <kbd>↵</kbd>{" "}
            {rows[at]?.item && rows[at].id === rows[at].item.id
              ? "Restore"
              : "Select"}
          </span>
        </footer>
      )}
    </div>
  );
}
createRoot(document.getElementById("root")!).render(
  nativeDesktop() ? (
    <Quick />
  ) : (
    <p>Quick switching requires the desktop app.</p>
  ),
);
