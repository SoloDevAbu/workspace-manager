import "./running.css";
import { WorkspaceCard } from "./WorkspaceCard";
import { useCallback, useEffect, useMemo, useState, useRef } from "react";
import {
  Layers3,
  AppWindow,
  LayoutGrid,
  Star,
  Settings2,
  Clock3,
  Plus,
  Search,
  List,
  Folder,
  Check,
} from "lucide-react";
import {
  select,
  update,
  sorts,
  themes,
  views,
  type Change,
  type Preferences,
  type Workspace,
} from "./model";
import { health, savePreferences, changeWorkspace, smoke } from "./native";
import type { Modal } from "./WorkspaceDialog";
import { Restore, Switched } from "./Restore";
import { lazy, Suspense, useEffectEvent } from "react";
import { automation, connect, quickAction, type Access } from "./native";
const Automation = lazy(() => import("./Automation"));
const details = () => import("./details");
const RunningApps = lazy(async () => ({
  default: (await details()).RunningApps,
}));
const Capture = lazy(async () => ({
  default: (await details()).Capture,
}));
const Controls = lazy(async () => ({ default: (await details()).Controls }));
const WorkspaceDialog = lazy(async () => ({
  default: (await details()).WorkspaceDialog,
}));

type State = Awaited<ReturnType<typeof health>>;
export function App() {
  const [state, set] = useState<State>();
  const [failed, fail] = useState(false);
  function start() {
    health()
      .then(async (data) => {
        // Preview must remain editable if the local server goes offline.
        if (data.status === "Browser preview") await details();
        document.documentElement.dataset.theme = data.prefs.theme;
        set(data);
      })
      .catch(() => fail(true));
  }
  useEffect(() => {
    start();
  }, []);
  if (!state)
    return (
      <main className="center">
        {failed ? (
          <>
            <p role="alert">Local storage unavailable</p>
            <button
              onClick={() => {
                fail(false);
                start();
              }}
            >
              Retry
            </button>
          </>
        ) : (
          <p role="status">Loading workspaces…</p>
        )}
      </main>
    );
  return <Shell initial={state} />;
}
const labels = {
  Name: "Name",
  Created: "Date created",
  Modified: "Last modified",
};
function Shell({ initial }: { initial: State }) {
  const [session, switched] = useState<Access["session"]>();
  const [access, setAccess] = useState<Access>();
  const [items, setItems] = useState(initial.items);
  const [prefs, setPrefs] = useState(initial.prefs);
  const [page, go] = useState("All Workspaces");
  const [query, search] = useState("");
  const [limit, show] = useState(48);
  const [modal, open] = useState<Modal>();
  const [menu, popup] = useState<{
    item: Workspace;
    x: number;
    y: number;
    top?: number;
  }>();
  const [busy, lock] = useState(false);
  const [error, warn] = useState("");
  const [notice, tell] = useState("");
  const menuRef = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement | null>(null);
  const favorites = page === "Favorites";
  const settings = page === "Settings";
  const results = useMemo(
    () => select(items, query, favorites, prefs.sort),
    [items, query, favorites, prefs.sort],
  );
  useEffect(() => {
    if (initial.smoke && !initial.probe) void smoke(initial);
  }, [initial]);
  useEffect(() => {
    if (!notice) return;
    const id = setTimeout(() => tell(""), 2200);
    return () => clearTimeout(id);
  }, [notice]);
  useEffect(() => {
    if (!menu) return;
    menuRef.current?.querySelector("button")?.focus();
    const close = () => popup(undefined);
    function outside(e: Event) {
      if (!menuRef.current?.contains(e.target as Node)) close();
    }
    function key(e: KeyboardEvent) {
      if (e.key === "Escape") {
        close();
        trigger.current?.focus();
      }
    }
    document.addEventListener("pointerdown", outside);
    document.addEventListener("focusin", outside);
    document.addEventListener("keydown", key);
    window.addEventListener("resize", close);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("focusin", outside);
      document.removeEventListener("keydown", key);
      window.removeEventListener("resize", close);
    };
  }, [menu]);
  const dialog = useCallback((value?: Modal) => {
    warn("");
    open(value);
  }, []);
  function navigate(name: string) {
    go(name);
    search("");
    show(48);
    warn("");
  }
  const change = useCallback(
    async (action: Change) => {
      if (busy) return;
      lock(true);
      warn("");
      try {
        const item = await changeWorkspace(action);
        setItems((current) => update(current, action, item));
        if (action.kind === "delete")
          switched((v) =>
            v?.active === action.id
              ? undefined
              : v?.previous === action.id
                ? { ...v, previous: null }
                : v,
          );
        if (action.kind === "delete")
          setAccess((old) => {
            if (!old) return old;
            const keys = { ...old.config.keys };
            delete keys[action.id];
            const switching = structuredClone(old.config.switching);
            if (switching) delete switching.overrides[action.id];
            return {
              ...old,
              failed: old.failed.filter((a) => a !== action.id),
              config: { ...old.config, keys, switching },
            };
          });
        open(undefined);
        if (
          action.kind === "create" ||
          action.kind === "duplicate" ||
          action.kind === "edit"
        ) {
          search("");
          if (favorites && !item?.favorite) go("All Workspaces");
        }
        tell(
          {
            create: "Workspace created",
            edit: "Changes saved",
            duplicate: "Workspace duplicated",
            delete: "Workspace deleted",
            favorite:
              action.kind === "favorite" && action.value
                ? "Added to favorites"
                : "Removed from favorites",
          }[action.kind],
        );
      } catch (e) {
        warn(
          e === "Name already in use"
            ? e
            : "Could not save changes. Please try again.",
        );
      } finally {
        lock(false);
      }
    },
    [busy, favorites],
  );
  async function prefer(patch: Partial<Preferences>) {
    if (busy) return;
    const next = { ...prefs, ...patch };
    if (
      next.theme === prefs.theme &&
      next.sort === prefs.sort &&
      next.view === prefs.view
    )
      return;
    lock(true);
    warn("");
    try {
      await savePreferences(next);
      setPrefs(next);
      document.documentElement.dataset.theme = next.theme;
    } catch {
      warn("Could not save preferences. Please try again.");
    } finally {
      lock(false);
    }
  }
  const more = useCallback((item: Workspace, x: number, y: number) => {
    popup({
      top: trigger.current?.closest("main")?.scrollTop,
      item,
      x: Math.max(8, Math.min(x, innerWidth - 192)),
      y: Math.max(8, Math.min(y, innerHeight - 226)),
    });
  }, []);
  const [target, capture] = useState<Workspace | null>();
  const supported = ["Ready · Windows", "Ready · macOS"].includes(
    initial.status,
  );

  const [active, activate] = useState<Workspace>();
  const [undo, reverse] = useState(false);
  const [offer, request] = useState("");
  const blocked = !!(busy || menu || modal || active || target !== undefined);
  function dispatch(action: string) {
    if (action === "rules") {
      window.dispatchEvent(new Event(action));
      return;
    }
    if (action === "events-failed") {
      tell("Automation unavailable");
      return;
    }
    if (action.startsWith("clear:")) {
      request((v) => (v.split(":")[1] === action.slice(6) ? "" : v));
      return;
    }
    if (action.startsWith("offer:")) {
      if (blocked || document.querySelector("dialog[open]"))
        void automation({ kind: "Skip", ticket: action.split(":")[1] }).catch(
          () => {},
        );
      else request(action);
      return;
    }
    if (action === "close-editor") {
      window.dispatchEvent(new Event("editor-close"));
      return;
    }
    if (action === "conflict") {
      tell("Shortcut already assigned");
      return;
    }
    if (
      busy ||
      modal ||
      active ||
      target !== undefined ||
      document.querySelector("dialog[open]")
    ) {
      tell("Finish the current action first");
      return;
    }
    popup(undefined);
    if (action === "settings" || action === "running")
      navigate(action === "settings" ? "Settings" : "Running Apps");
    else if (action === "capture") capture(null);
    else if (action === "create") {
      navigate("All Workspaces");
      dialog({ mode: "Create" });
    } else {
      const isUndo = action === "undo";
      const id = isUndo
        ? session?.undo && session.active
        : action === "previous"
          ? session?.previous
          : action.replace(/^edit:/, "");
      const item = items.find((w) => w.id === id);
      reverse(isUndo);
      if (item && action.startsWith("edit:")) dialog({ mode: "Edit", item });
      else if (item && (isUndo || item.resources || item.layout))
        activate(item);
      else
        tell(
          action === "unavailable"
            ? "Switcher unavailable"
            : "Workspace unavailable or empty",
        );
    }
  }
  const handle = useEffectEvent(dispatch);
  useEffect(() => {
    if (supported && (!initial.smoke || initial.probe))
      void connect((a) => handle(a))
        .then((access) => {
          setAccess(access);
          if (access.recovery) go("Settings");
          switched(access.session);
          if (initial.probe) void smoke(initial);
        })
        .catch(() => tell("Desktop shortcuts unavailable"));
  }, [supported, initial]);
  const action = supported && (
    <button disabled={busy} onClick={() => capture(null)}>
      Capture current desktop
    </button>
  );
  function finish(item?: Workspace, resources = false) {
    capture(undefined);
    if (item) {
      open(undefined);
      setItems((prev) => [item, ...prev.filter((w) => w.id !== item.id)]);
      navigate("All Workspaces");
      tell(
        resources
          ? "Resources saved"
          : item.layout
            ? "Layout saved"
            : "Layout deleted",
      );
    }
  }
  const create = (
    <button className="primary" onClick={() => dialog({ mode: "Create" })}>
      <Plus />
      Create workspace
    </button>
  );
  const sort = (
    <label className="sort">
      <List />
      <select
        aria-label="Sort by"
        value={prefs.sort}
        onChange={(e) =>
          prefer({ sort: e.target.value as Preferences["sort"] })
        }
      >
        {sorts.map((v) => (
          <option key={v} value={v}>
            {labels[v]}
          </option>
        ))}
      </select>
    </label>
  );
  const toggle = (
    <div className="switch">
      {views.map((view, i) => (
        <button
          key={view}
          aria-pressed={view === prefs.view}
          aria-label={view}
          title={view}
          onClick={() => prefer({ view })}
        >
          {i ? <List /> : <LayoutGrid />}
          {settings && view}
        </button>
      ))}
    </div>
  );
  return (
    <Switched value={switched}>
      <aside>
        <header>
          <Layers3 />
          Workspace Manager
        </header>
        <nav aria-label="Main">
          {access && (
            <button
              title={access.config.keys.switch}
              onClick={() => void quickAction("switch")}
            >
              <Search />
              Quick switcher
            </button>
          )}
          {(
            [
              ["All Workspaces", LayoutGrid],
              ["Favorites", Star],
              ["Running Apps", AppWindow],
              ["Automation", Clock3],
              ["Settings", Settings2],
            ] as const
          ).map(
            ([name, Icon]) =>
              (name !== "Automation" || access) && (
                <button
                  key={name}
                  id={name === "Settings" ? "settings" : undefined}
                  aria-current={page === name ? "page" : undefined}
                  onClick={() => navigate(name)}
                >
                  <Icon />
                  {name}
                </button>
              ),
          )}
        </nav>
        <small role="status">
          <Check />
          {initial.status}
        </small>
      </aside>
      <main
        onScroll={(e) => {
          if (menu && e.currentTarget.scrollTop !== menu.top) popup(undefined);
        }}
      >
        {(page === "Automation" || offer) && (
          <Suspense>
            <Automation
              page={page === "Automation"}
              items={items}
              offer={offer}
              blocked={blocked}
            />
          </Suspense>
        )}
        {page === "Automation" ? null : page === "Running Apps" ? (
          <Suspense fallback={<p role="status">Loading…</p>}>
            <RunningApps action={action} status={initial.status} />
          </Suspense>
        ) : (
          <>
            {" "}
            <header>
              <h1>{page}</h1>
              {!settings && action}
              {!settings && (items.length > 0 || favorites) && create}
            </header>
            {error && !modal && <p role="alert">{error}</p>}
            {settings ? (
              <section className="options">
                <h2>Appearance</h2>
                <div className="switch">
                  {themes.map((theme) => (
                    <button
                      key={theme}
                      aria-pressed={prefs.theme === theme}
                      onClick={() => prefer({ theme })}
                    >
                      {theme}
                    </button>
                  ))}
                </div>
                <h2>Dashboard view</h2>
                {toggle}
                <h2>Default sorting</h2>
                {sort}
                {access && (
                  <Suspense>
                    <Controls
                      access={access}
                      items={items}
                      update={setAccess}
                    />
                  </Suspense>
                )}
              </section>
            ) : (
              <>
                {(session?.previous || session?.undo) && (
                  <div className="keys">
                    {session.previous && (
                      <button onClick={() => dispatch("previous")}>
                        Switch to Previous Workspace
                      </button>
                    )}
                    {session.undo && (
                      <button onClick={() => dispatch("undo")}>
                        Undo Last Switch
                      </button>
                    )}
                  </div>
                )}
                <div className="toolbar">
                  <label className="search">
                    <Search />
                    <input
                      aria-label="Search workspaces"
                      type="search"
                      value={query}
                      onChange={(e) => {
                        search(e.target.value);
                        show(48);
                      }}
                      placeholder="Search workspaces"
                    />
                  </label>
                  {sort}
                  {toggle}
                </div>
                {!results.length ? (
                  <section className="center empty">
                    <div className="stack">
                      {query ? <Search /> : favorites ? <Star /> : <Folder />}
                    </div>
                    <h2>
                      {query
                        ? "No matching workspaces"
                        : favorites
                          ? "No favorites yet"
                          : "No workspaces yet"}
                    </h2>
                    <p>
                      {query
                        ? "Try another name or description."
                        : favorites
                          ? "Select the star on a workspace to keep it here."
                          : "Create a workspace to organize your projects."}
                    </p>
                    {query ? (
                      <button onClick={() => search("")}>Clear search</button>
                    ) : favorites ? (
                      <button onClick={() => navigate("All Workspaces")}>
                        Browse workspaces
                      </button>
                    ) : (
                      create
                    )}
                  </section>
                ) : (
                  <div className={"cards " + prefs.view}>
                    {results.slice(0, limit).map((w) => (
                      <WorkspaceCard
                        key={w.id}
                        w={w}
                        status={
                          w.id === session?.active
                            ? session.partial
                              ? "Partial"
                              : "Active"
                            : ""
                        }
                        sort={prefs.sort}
                        busy={busy}
                        expanded={menu?.item.id === w.id}
                        change={change}
                        more={more}
                        trigger={trigger}
                        dialog={dialog}
                      />
                    ))}
                  </div>
                )}
                {results.length > limit && (
                  <button className="load" onClick={() => show(limit + 48)}>
                    Show more ({results.length - limit})
                  </button>
                )}
              </>
            )}
          </>
        )}
      </main>
      {menu && (
        <div
          className="menu"
          ref={menuRef}
          style={{ top: menu.y, left: menu.x }}
        >
          {supported && (
            <button
              disabled={busy}
              onClick={() => {
                popup(undefined);
                capture(menu.item);
              }}
            >
              {menu.item.layout ? "Update layout" : "Capture"}
            </button>
          )}
          {(["Details", "Edit", "Duplicate", "Delete"] as const).map((mode) => (
            <button
              key={mode}
              onClick={() => {
                popup(undefined);
                trigger.current?.focus();
                if (mode === "Duplicate")
                  void change({ kind: "duplicate", id: menu.item.id });
                else dialog({ mode, item: menu.item });
              }}
            >
              {mode}
            </button>
          ))}
        </div>
      )}
      {target !== undefined && (
        <Suspense fallback={<p role="status">Loading…</p>}>
          <Capture item={target} finish={finish} />
        </Suspense>
      )}
      {active && (
        <Restore
          undo={undo}
          item={active}
          automatic={() => activate(undefined)}
        />
      )}
      {modal && (
        <Suspense fallback={<p role="status">Loading…</p>}>
          <WorkspaceDialog
            modal={modal}
            finish={finish}
            items={items}
            submit={change}
            close={() => dialog()}
            busy={busy}
            error={error}
          />
        </Suspense>
      )}
      {notice && (
        <div className="toast" aria-live="polite">
          <Check />
          {notice}
        </div>
      )}
    </Switched>
  );
}
