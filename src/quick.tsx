import { createRoot } from "react-dom/client";
import { useState, useRef, useMemo, useEffect } from "react";
import { Search, Star } from "lucide-react";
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
function index({ items, recent }: Catalog) {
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
  return rows.concat(commands, edit).map((r) => ({
    ...r,
    match: (
      (r.id === r.item?.id ? "restore workspace " : "") + r.label
    ).toLowerCase(),
  }));
}

function Quick() {
  const [data, set] = useState<Catalog>();
  const [query, search] = useState("");
  const [at, select] = useState(0);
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
  const [limit, more] = useState(24);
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
        if (e.key === "Escape") {
          e.preventDefault();
          run("dismiss");
        }
      }}
    >
      <label>
        <Search />
        <input
          type="search"
          role="combobox"
          aria-label="Find workspace or command"
          placeholder="Find a workspace or command…"
          ref={field}
          aria-controls="results"
          aria-expanded="true"
          aria-activedescendant={rows[at]?.id}
          autoComplete="off"
          value={query}
          onChange={(e) => {
            search(e.target.value);
            select(0);
          }}
          onKeyDown={(e) => {
            if (!rows.length) return;
            if (e.key === "Enter" && !e.repeat && !e.nativeEvent.isComposing)
              run(rows[at].id);
            if (["ArrowUp", "ArrowDown"].includes(e.key)) {
              e.preventDefault();
              select(
                (at + rows.length + (e.key === "ArrowUp" ? -1 : 1)) %
                  rows.length,
              );
            }
          }}
        />
        <button onClick={() => run("dismiss")}>Esc</button>
      </label>
      <div
        onScroll={(e) => {
          const el = e.currentTarget;
          if (
            el.scrollHeight - el.scrollTop - el.clientHeight < 80 &&
            limit < rows.length
          )
            more(limit + 24);
        }}
        role="listbox"
        id="results"
        aria-label="Results"
      >
        {error ||
          (!data
            ? "Loading…"
            : !rows.length
              ? "No matching workspaces or commands"
              : rows
                  .slice(0, Math.max(limit, at + 1))
                  .map(({ id, item, label, recent }, i) => (
                    <div
                      role="option"
                      id={id}
                      key={id}
                      aria-selected={at === i}
                      ref={(el) => {
                        if (el && at === i)
                          el.scrollIntoView({ block: "nearest" });
                      }}
                      onMouseDown={(e) => e.preventDefault()}
                      onClick={() => run(id)}
                    >
                      {item ? (
                        <Badge item={item} />
                      ) : (
                        <span className="badge">↗</span>
                      )}
                      <b>{label}</b>
                      {id === item?.id && item.favorite && (
                        <Star aria-label="Favorite" />
                      )}
                      {recent && <small>Recent</small>}
                      {data.keys[id] && <kbd>{data.keys[id]}</kbd>}
                    </div>
                  )))}
      </div>
      <footer>
        <span>↑ ↓ &nbsp; Navigate</span>
        <span>
          ↵ &nbsp;{" "}
          {rows[at]?.id === rows[at]?.item?.id && rows.length
            ? "Restore"
            : "Select"}
        </span>
      </footer>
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
