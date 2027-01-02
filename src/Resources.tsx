import { showModal } from "./modal";
import { useState } from "react";
import { AppWindow, Folder, BookOpen, CodeXml, Layers3, Search } from "./icons";
import {
  getResources,
  saveResources,
  chooseResource,
  type Resource,
} from "./native";
import type { Workspace } from "./model";
const icons: Record<string, typeof Folder> = {
  Application: AppWindow,
  File: BookOpen,
  Folder,
  Website: Search,
  Project: Layers3,
  Terminal: CodeXml,
};
type Entry = Resource & { missing?: boolean };
export function Resources({
  item,
  finish,
}: {
  item: Workspace;
  finish: (w: Workspace) => void;
}) {
  const [list, set] = useState<Entry[]>(),
    [error, warn] = useState(""),
    [busy, wait] = useState(false),
    [index, edit] = useState(-1);
  async function task(f: () => Promise<void | Entry[]>) {
    if (busy) return;
    wait(true);
    warn("");
    try {
      // Mount the modal together with enabled controls so it can receive focus.
      const loaded = await f();
      if (loaded) set(loaded);
    } catch (e) {
      warn(typeof e === "string" ? e : "Resources unavailable");
    } finally {
      wait(false);
    }
  }
  const rows = list ?? [],
    r = rows[index];
  function change(diff: Partial<Entry>) {
    set(rows.map((v, i) => (i === index ? { ...v, ...diff } : v)));
  }
  function path(key: "target" | "directory", label: string) {
    return (
      <label htmlFor={key}>
        {label}
        {r.kind !== "Website" && (
          <button
            type="button"
            onClick={() =>
              task(async () => {
                const value = await chooseResource(
                  key === "directory" ? "Folder" : r.kind,
                );
                if (value) change({ [key]: value, missing: false });
              })
            }
          >
            Browse
          </button>
        )}
        <input
          id={key}
          value={r[key]}
          onChange={(e) => change({ [key]: e.target.value, missing: false })}
        />
      </label>
    );
  }
  function check(key: "skip" | "new_window" | "code", title: string) {
    return (
      <label>
        <input
          type="checkbox"
          checked={r[key]}
          onChange={() => change({ [key]: !r[key] })}
        />{" "}
        {title}
      </label>
    );
  }
  return (
    <>
      <button
        type="button"
        className="outline"
        aria-disabled={busy}
        onClick={() =>
          task(async () => {
            const [items, missing] = item.resources
              ? await getResources(item.id)
              : [[], [] as number[]];
            edit(-1);
            return items.map((v, i) => ({
              ...v,
              missing: missing.includes(i),
            }));
          })
        }
      >
        Resources · {item.resources || 0}
      </button>
      {!list && error && <p role="alert">{error}</p>}
      {list && (
        <dialog
          className="resources"
          aria-label="Launch sequence"
          ref={showModal}
          onCancel={(e) => {
            e.preventDefault();
            e.stopPropagation();
            if (!busy) set(undefined);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter" && e.target instanceof HTMLInputElement)
              e.preventDefault();
          }}
        >
          <header>
            <h2>Launch sequence</h2>
            <select
              disabled={busy}
              aria-label="Add Resource"
              value=""
              onChange={(e) => {
                set([
                  ...rows,
                  {
                    kind: e.target.value,
                    target: "",
                    name: "",
                    enabled: true,
                    delay: 0,
                    skip: false,
                    code: false,
                    new_window: false,
                    directory: "",
                  },
                ]);
                edit(rows.length);
              }}
            >
              <option value="" disabled>
                ＋ Add Resource
              </option>
              {Object.keys(icons).map((k) => (
                <option key={k}>{k}</option>
              ))}
            </select>
          </header>
          <p>
            {rows.length
              ? "Open in order, reusing apps when possible. Select a resource to edit it."
              : "Choose Add Resource to include an app, file, folder or website."}
          </p>
          <fieldset disabled={busy}>
            {rows.map((v, i) => {
              const Icon = icons[v.kind];
              const name = v.name || v.target || v.kind;
              return (
                <div key={i}>
                  <header>
                    <input
                      type="checkbox"
                      aria-label={"Enable " + name}
                      checked={v.enabled}
                      onChange={() =>
                        set(
                          rows.map((a) =>
                            a === v ? { ...v, enabled: !v.enabled } : a,
                          ),
                        )
                      }
                    />
                    <button
                      type="button"
                      aria-expanded={i === index}
                      onClick={() => edit(i === index ? -1 : i)}
                    >
                      <Icon />
                      <span>
                        {i + 1}. {name}
                        <small>
                          {v.kind} ·{" "}
                          {v.delay ? v.delay + "s delay" : "No delay"}
                          {v.missing && " · Missing — relocate"}
                        </small>
                      </span>
                    </button>
                    {[-1, 1].map((step) => {
                      const j = i + step;
                      return (
                        <button
                          key={step}
                          type="button"
                          disabled={!rows[j]}
                          aria-label={
                            (step < 0 ? "Move up " : "Move down ") + name
                          }
                          title={step < 0 ? "Move up" : "Move down"}
                          onClick={(e) => {
                            // Keep keyboard focus on the moved resource, even at an edge.
                            const row =
                              e.currentTarget.closest("fieldset")?.children[j];
                            const copy = rows.slice();
                            copy[i] = rows[j];
                            copy[j] = v;
                            set(copy);
                            edit(-1);
                            requestAnimationFrame(() =>
                              row
                                ?.querySelector<HTMLButtonElement>(
                                  "[aria-expanded]",
                                )
                                ?.focus(),
                            );
                          }}
                        >
                          {step < 0 ? "↑" : "↓"}
                        </button>
                      );
                    })}
                  </header>
                  {i === index && (
                    <section className="guidance">
                      {path(
                        "target",
                        (
                          {
                            Website: "HTTP or HTTPS URL",
                            Project: "VS Code project directory",
                            Terminal: "Terminal working directory",
                            File: "Text document",
                          } as Record<string, string>
                        )[r.kind] || r.kind,
                      )}
                      <label>
                        Display name
                        <input
                          value={r.name}
                          onChange={(e) => change({ name: e.target.value })}
                        />
                      </label>
                      <label>
                        Delay (0–30 s)
                        <input
                          type="number"
                          min={0}
                          max={30}
                          value={r.delay}
                          onChange={(e) => change({ delay: +e.target.value })}
                        />
                      </label>
                      {r.kind === "File" && check("code", "Open with VS Code")}
                      {r.kind === "Application" &&
                        path("directory", "Optional VS Code directory")}
                      {["Application", "Project"].includes(r.kind) &&
                        check("new_window", "Request new VS Code window")}
                      {check("skip", "Skip if unavailable")}
                      <button
                        type="button"
                        className="delete-layout"
                        onClick={() => {
                          set(rows.filter((a) => a !== v));
                          edit(-1);
                        }}
                      >
                        Remove
                      </button>
                    </section>
                  )}
                </div>
              );
            })}
          </fieldset>
          {error && <p role="alert">{error}</p>}
          <footer>
            <button
              type="button"
              disabled={busy}
              onClick={() => {
                set(undefined);
                warn("");
              }}
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={busy}
              className="primary"
              onClick={() =>
                task(async () =>
                  finish(
                    await saveResources(
                      item.id,
                      rows.map((v) => {
                        const copy = { ...v };
                        delete copy.missing;
                        return copy;
                      }),
                    ),
                  ),
                )
              }
            >
              Save resources
            </button>
          </footer>
        </dialog>
      )}
    </>
  );
}
