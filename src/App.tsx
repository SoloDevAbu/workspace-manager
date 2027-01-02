import "./dashboard.css";
import { WorkspaceCard } from "./WorkspaceCard";
import { useCallback, useEffect, useMemo, useState, useRef } from "react";
import {
  History,
  Undo,
  Previous,
  Scan,
  AppWindow,
  LayoutGrid,
  Star,
  Settings2,
  Clock3,
  Plus,
  Search,
  List,
  Folder,
} from "./icons";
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
import {
  dismissGuide,
  health,
  savePreferences,
  changeWorkspace,
  smoke,
} from "./native";
import type { Modal } from "./WorkspaceDialog";
import { Restore, Switched } from "./Restore";
import { lazy, Suspense, useEffectEvent } from "react";
import { automation, connect, quickAction, type Access } from "./native";
const Welcome = lazy(() => import("./Welcome"));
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
            <p>
              Check available disk space and folder permissions, then try again.
            </p>
            <button
              className="primary"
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
  const [guide, guideOpen] = useState(
    !initial.guided && !initial.items.length && !initial.smoke,
  );
  const main = useRef<HTMLElement>(null);
  const recent = page === "Recent";
  const favorites = page === "Favorites";
  const settings = page === "Settings";
  const favoriteCount = useMemo(
    () => items.filter((w) => w.favorite).length,
    [items],
  );
  const results = useMemo(() => {
    const ids = access?.recent;
    if (!recent || !ids) return select(items, query, favorites, prefs.sort);
    const rows = select(
      items.filter((w) => ids.includes(w.id)),
      query,
      false,
      prefs.sort,
    );
    return rows.sort((a, b) => ids.indexOf(a.id) - ids.indexOf(b.id));
  }, [items, query, favorites, prefs.sort, recent, access?.recent]);
  useEffect(() => {
    if (initial.smoke && !initial.probe) void smoke(initial);
  }, [initial]);
  useEffect(() => {
    if (!notice) return;
    const id = setTimeout(() => tell(""), 2200);
    return () => clearTimeout(id);
  }, [notice]);
  useEffect(() => {
    function find(e: KeyboardEvent) {
      if (
        (e.ctrlKey || e.metaKey) &&
        e.key.toLowerCase() === "f" &&
        !document.querySelector("dialog[open]")
      ) {
        const field =
          main.current?.querySelector<HTMLInputElement>(".search input");
        if (field) {
          e.preventDefault();
          field.focus();
          field.select();
        }
      }
    }
    document.addEventListener("keydown", find);
    return () => document.removeEventListener("keydown", find);
  }, []);
  useEffect(() => {
    if (!menu) return;
    menuRef.current
      ?.querySelector<HTMLButtonElement>("button:enabled")
      ?.focus();
    const close = () => popup(undefined);
    function outside(e: Event) {
      if (
        !menuRef.current?.contains(e.target as Node) &&
        !trigger.current?.contains(e.target as Node)
      )
        close();
    }
    function key(e: KeyboardEvent) {
      const keys = ["ArrowDown", "ArrowUp", "Home", "End"];
      if (keys.includes(e.key)) {
        const buttons = Array.from(
          menuRef.current!.querySelectorAll<HTMLButtonElement>(
            "button:enabled",
          ),
        );
        const i = buttons.indexOf(document.activeElement as HTMLButtonElement);
        buttons[
          (e.key === "Home"
            ? 0
            : e.key === "End"
              ? buttons.length - 1
              : i + (e.key === "ArrowDown" ? 1 : -1) + buttons.length) %
            buttons.length
        ]?.focus();
        e.preventDefault();
      }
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
    if (items.length) guideOpen(false);
    main.current?.scrollTo?.(0, 0);
    go(name);
    search("");
    show(48);
    warn("");
  }
  function completeGuide() {
    guideOpen(false);
    void dismissGuide().catch(() => tell("Could not save guide preference"));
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
          guideOpen(false);
          if (recent || (favorites && !item?.favorite)) go("All Workspaces");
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
    [busy, favorites, recent],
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
    popup((open) =>
      open?.item.id === item.id
        ? undefined
        : {
            top: trigger.current?.closest("main")?.scrollTop,
            item,
            x: Math.max(8, Math.min(x, innerWidth - 192)),
            y: Math.max(8, Math.min(y, innerHeight - 226)),
          },
    );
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
    <button className="outline" disabled={busy} onClick={() => capture(null)}>
      <Scan /> Capture current desktop
    </button>
  );
  function finish(item?: Workspace, resources = false) {
    capture(undefined);
    if (item) {
      open(undefined);
      guideOpen(false);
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
  const shortcut =
    access && !access.failed.includes("switch") && access.config.keys.switch;
  const onSwitch = useCallback((view: Access["session"], used?: boolean) => {
    switched(view);
    const id = view?.active;
    if (id && used)
      setAccess(
        (a) =>
          a && {
            ...a,
            recent: [id, ...(a.recent ?? []).filter((v) => v !== id)].slice(
              0,
              5,
            ),
          },
      );
  }, []);
  return (
    <Switched value={onSwitch}>
      <aside>
        <header>
          <svg viewBox="0 0 32 32" aria-hidden="true" fill="currentColor">
            <rect width="32" height="32" rx="8" />
            <path fill="white" d="M6 7h8v18H6zM17 7h9v7h-9z" />
            <path fill="#adceff" d="M17 17h9v8h-9z" />
          </svg>
          Workspace Manager
        </header>
        <nav aria-label="Main">
          {access && (
            <button
              className="quick-open"
              title={
                shortcut ? "Quick switcher · " + shortcut : "Quick switcher"
              }
              aria-label="Quick switcher"
              onClick={() =>
                void quickAction("switch").catch(() =>
                  tell("Switcher unavailable"),
                )
              }
            >
              <Search /> Quick switcher
              {shortcut && <kbd>{shortcut}</kbd>}
            </button>
          )}
          {(
            [
              ["All Workspaces", LayoutGrid],
              ["Favorites", Star],
              ["Recent", History],
              ["Running Apps", AppWindow],
              ["Automation", Clock3],
            ] as const
          ).map(([name, Icon]) => {
            if ((name === "Automation" || name === "Recent") && !access)
              return null;
            return (
              <button
                key={name}
                aria-label={name}
                title={name}
                aria-current={page === name ? "page" : undefined}
                onClick={() => navigate(name)}
              >
                <Icon />
                <span>{name}</span>
                {name === "All Workspaces" && <b>{items.length}</b>}
                {name === "Favorites" && <b>{favoriteCount}</b>}
              </button>
            );
          })}
          {(session?.previous || session?.undo) && (
            <div className="session">
              {session.previous && (
                <button
                  aria-label="Switch to Previous Workspace"
                  title="Switch to Previous Workspace"
                  onClick={() => dispatch("previous")}
                >
                  <Previous />
                  <span>Previous workspace</span>
                </button>
              )}
              {session.undo && (
                <button
                  aria-label="Undo Last Switch"
                  title="Undo Last Switch"
                  onClick={() => dispatch("undo")}
                >
                  <Undo />
                  <span>Undo last switch</span>
                </button>
              )}
            </div>
          )}
          <button
            id="settings"
            title="Settings"
            aria-label="Settings"
            aria-current={settings ? "page" : undefined}
            onClick={() => navigate("Settings")}
          >
            <Settings2 />
            <span>Settings</span>
          </button>
        </nav>
        <small role="status">{initial.status}</small>
      </aside>
      <main
        ref={main}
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
              {settings ? (
                <button
                  className="outline"
                  onClick={() => {
                    navigate("All Workspaces");
                    guideOpen(true);
                  }}
                >
                  Getting started
                </button>
              ) : (
                create
              )}
            </header>
            {error && !modal && <p role="alert">{error}</p>}
            {settings ? (
              <section className="options">
                <section className="settings-group">
                  <h2>Appearance</h2>
                  <header>
                    Theme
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
                  </header>
                  <header>
                    Dashboard view
                    {toggle}
                  </header>
                  <header>
                    Default sorting
                    {sort}
                  </header>
                </section>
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
                {guide && page === "All Workspaces" && !query ? (
                  <>
                    {!items.length && <p className="hint">No workspaces yet</p>}
                    <Suspense fallback={<p>Opening guide…</p>}>
                      <Welcome
                        native={supported}
                        finish={(action) => {
                          completeGuide();
                          if (action === "settings") navigate("Settings");
                          else if (action === "capture") capture(null);
                          else if (action)
                            dialog(
                              typeof action === "string"
                                ? { mode: "Create" }
                                : { mode: "Create", draft: action },
                            );
                          else
                            requestAnimationFrame(() =>
                              main.current
                                ?.querySelector<HTMLButtonElement>(
                                  "header .primary",
                                )
                                ?.focus(),
                            );
                        }}
                      />
                    </Suspense>
                  </>
                ) : (
                  <>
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
                          aria-keyshortcuts="Control+f Meta+f"
                          placeholder="Search workspaces"
                        />
                        {!query && (
                          <kbd>
                            {initial.status.includes("macOS") ? "⌘" : "Ctrl "}F
                          </kbd>
                        )}
                      </label>
                      {!recent && sort}
                      {toggle}
                    </div>
                    {!results.length ? (
                      <section className="center empty">
                        <div className="stack">
                          {query ? (
                            <Search />
                          ) : favorites ? (
                            <Star />
                          ) : (
                            <Folder />
                          )}
                        </div>
                        <h2>
                          {query
                            ? "No matching workspaces"
                            : favorites
                              ? "No favorites yet"
                              : recent
                                ? "No recent workspaces"
                                : "No workspaces yet"}
                        </h2>
                        <p>
                          {query
                            ? "Try another name or description."
                            : favorites
                              ? "Select the star on a workspace to keep it here."
                              : recent
                                ? "Restored workspaces appear here."
                                : "Group apps, files and windows to reopen them together."}
                        </p>
                        {query ? (
                          <button
                            className="outline"
                            onClick={() => {
                              search("");
                              main.current
                                ?.querySelector<HTMLInputElement>(
                                  ".search input",
                                )
                                ?.focus();
                            }}
                          >
                            Clear search
                          </button>
                        ) : favorites || recent ? (
                          <button onClick={() => navigate("All Workspaces")}>
                            Browse workspaces
                          </button>
                        ) : (
                          <button
                            className="outline"
                            onClick={() => guideOpen(true)}
                          >
                            Getting started
                          </button>
                        )}
                      </section>
                    ) : (
                      <div className={"cards " + prefs.view}>
                        {results.slice(0, limit).map((w) => (
                          <WorkspaceCard
                            key={w.id}
                            w={w}
                            grid={prefs.view === "Grid"}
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
                trigger.current?.focus();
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
          {notice}
        </div>
      )}
    </Switched>
  );
}
