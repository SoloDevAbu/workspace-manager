import {
  memo,
  useState,
  useMemo,
  useLayoutEffect,
  useEffect,
  useEffectEvent,
  useRef,
  type KeyboardEvent,
} from "react";
import { createPortal } from "react-dom";
import type { Workspace } from "../model";
import { editLayout, layoutDraft, type Layout } from "../native";
import {
  tiles,
  changed,
  arrange,
  constrain,
  transform,
  relocate,
  area,
  presets,
  clamp,
  type Tile,
  type Preset,
} from "./geometry";
import { Stage } from "./Stage";
import "./editor.css";

const Layer = memo(function Layer({
  t,
  pressed,
  display,
}: {
  t: Tile;
  pressed: boolean;
  display: number;
}) {
  return (
    <button
      className={"hue" + t.color}
      aria-pressed={pressed}
      title={t.label}
      data-id={t.id}
    >
      <i aria-hidden="true">{t.letter}</i>
      <span>
        {t.label}
        <small>{t.lock || "Display " + display}</small>
      </span>
    </button>
  );
});

function merge(before: Tile[], patch: Tile[]) {
  const map = new Map(patch.map((t) => [t.id, t]));
  return before.map((t) => map.get(t.id) ?? t);
}
type Props = {
  layout: Layout;
  item: Workspace;
  finish: (item: Workspace) => void;
  close: () => void;
};
export default function Editor({ layout, item, finish, close }: Props) {
  const screens = layout.displays;
  const modal = useRef<HTMLDialogElement>(null);
  const [original] = useState(() => tiles(layout));
  const [history, record] = useState([original]);
  const [at, jump] = useState(0);
  const current = history[at];
  const [ids, select] = useState(() =>
    [original.find((t) => !t.lock) ?? original[0]]
      .filter(Boolean)
      .map((t) => t.id),
  );
  const [snap, toggle] = useState(true);
  const [gap, space] = useState(12);
  const [mode, preview] = useState<Preset>();
  const [copy, name] = useState<string>();
  const [discard, ask] = useState(false);
  const [error, warn] = useState("");
  const [busy, lock] = useState(false);
  const patches = current.filter((t, i) => changed(t, original[i]));
  const dirty = patches.length > 0;
  const selected = useMemo(() => {
    const map = new Map(current.map((t) => [t.id, t]));
    return ids.map((id) => map.get(id)!);
  }, [ids, current]);
  const first = selected[0];
  const screen = screens.find((s) => s.id === first?.display);
  const available = !!first && !first.lock && !!screen;
  const plan = useMemo(() => {
    if (!mode || !screen) return;
    try {
      return { items: arrange(selected, screen, mode, gap) };
    } catch (e) {
      return { error: (e as Error).message };
    }
  }, [mode, screen, selected, gap]);
  const shown = plan?.items ? merge(current, plan.items) : current;
  const focus = () =>
    modal.current?.querySelector<HTMLElement>(".board")?.focus();
  function clear() {
    if (discard || copy !== undefined) requestAnimationFrame(focus);
    preview(undefined);
    warn("");
    ask(false);
    name(undefined);
  }
  function choose(next: string[]) {
    const editable = new Set(current.filter((t) => !t.lock).map((t) => t.id));
    select(next.length > 1 ? next.filter((id) => editable.has(id)) : next);
    clear();
  }
  function commit(next: Tile[]) {
    if (!next.length) return;
    const after = merge(current, next);
    if (after.some((t, i) => changed(t, current[i]))) {
      const list = [...history.slice(0, at + 1), after].slice(-101);
      record(list);
      jump(list.length - 1);
    }
    clear();
  }
  function undo(n: number) {
    clear();
    jump(clamp(at + n, 0, history.length - 1));
  }
  function cancel() {
    if (busy) return;
    if (discard || copy !== undefined || mode) {
      clear();
      return;
    }
    if (dirty) ask(true);
    else close();
  }
  const requestClose = useEffectEvent(cancel);
  useLayoutEffect(() => {
    const el = modal.current!;
    el.showModal();
    focus();
    const handler = () => requestClose();
    window.addEventListener("editor-close", handler);
    return () => {
      window.removeEventListener("editor-close", handler);
      el.close();
    };
  }, []);
  useEffect(() => {
    if (!dirty) return;
    void layoutDraft(true).catch(() => warn("Finish editing before quitting"));
    return () => {
      void layoutDraft(false).catch(() => {});
    };
  }, [dirty]);
  async function save() {
    if (busy) return;
    lock(true);
    warn("");
    try {
      const w = await editLayout(
        item.id,
        item.layout!.id,
        patches.map(({ id, display, x, y, width, height }) => ({
          id,
          display,
          x,
          y,
          width,
          height,
        })),
        copy?.trim() ?? null,
      );
      finish(w);
    } catch (e) {
      warn(typeof e === "string" ? e : "Layout could not be saved");
      lock(false);
    }
  }
  function key(e: KeyboardEvent) {
    if (
      busy ||
      e.target instanceof HTMLInputElement ||
      e.target instanceof HTMLSelectElement ||
      discard ||
      copy !== undefined
    )
      return;
    const mod = e.metaKey || e.ctrlKey;
    const k = e.key.toLowerCase();
    if (mod && ["z", "y", "a", "s"].includes(k)) {
      e.preventDefault();
      if (k === "a") choose(current.filter((t) => !t.lock).map((t) => t.id));
      else if (k === "s") {
        if (dirty && !mode) void save();
      } else undo(k === "y" || e.shiftKey ? 1 : -1);
    } else if (available && k.startsWith("arrow") && !mode) {
      e.preventDefault();
      const step = mod ? 10 : 1;
      const dx = k === "arrowleft" ? -step : k === "arrowright" ? step : 0;
      const dy = k === "arrowup" ? -step : k === "arrowdown" ? step : 0;
      commit(
        transform(selected, screens, [], dx, dy, e.shiftKey ? "se" : "").items,
      );
    }
  }
  function setNumber(
    field: "x" | "y" | "width" | "height",
    el: HTMLInputElement,
  ) {
    const value = el.valueAsNumber;
    el.value = String(first[field]);
    if (!Number.isFinite(value) || value === first[field]) return;
    try {
      commit([constrain({ ...first, [field]: value }, screen!)]);
    } catch (e) {
      warn((e as Error).message);
    }
  }
  const controls = busy || discard || copy !== undefined;
  const all = new Set(ids);
  return createPortal(
    <dialog
      className="studio"
      ref={modal}
      aria-label="Layout editor"
      onKeyDown={key}
      onCancel={(e) => {
        e.preventDefault();
        e.stopPropagation();
        cancel();
      }}
    >
      <header>
        <div>
          <h2>Layout editor</h2>
          <span title={item.name}>
            {item.name}
            {dirty ? " •" : ""}
          </span>
        </div>
        <div className="history">
          <button
            title="Undo (Ctrl/⌘ Z)"
            disabled={controls || at === 0}
            onClick={() => undo(-1)}
          >
            ↶ Undo
          </button>
          <button
            title="Redo (Ctrl/⌘ Shift Z)"
            disabled={controls || at === history.length - 1}
            onClick={() => undo(1)}
          >
            ↷ Redo
          </button>
          <button
            title="Return to the saved layout"
            disabled={controls || !dirty}
            onClick={() => commit(original)}
          >
            Reset
          </button>
        </div>
        <div>
          <button onClick={cancel} disabled={controls}>
            Cancel
          </button>
          <button
            className="copy"
            disabled={controls || !!mode}
            onClick={() => {
              warn("");
              name("");
            }}
          >
            Save as new workspace
          </button>
          <button
            className="primary"
            title="Save layout (Ctrl/⌘ S)"
            disabled={controls || !dirty || !!mode}
            onClick={() => void save()}
          >
            {busy ? "Saving…" : "Save"}
          </button>
        </div>
      </header>
      <div className="workspace" inert={controls}>
        <section className="layers">
          <h3>
            Windows <small>{current.length}</small>
          </h3>
          <div
            onClick={(e) => {
              const id = (e.target as HTMLElement).closest("button")?.dataset
                .id;
              if (id)
                choose(
                  e.shiftKey || e.metaKey || e.ctrlKey
                    ? all.has(id)
                      ? ids.filter((x) => x !== id)
                      : [...ids, id]
                    : [id],
                );
            }}
          >
            {current.map((t, i) => (
              <Layer
                key={t.id}
                t={original[i]}
                pressed={all.has(t.id)}
                display={screens.findIndex((s) => s.id === t.display) + 1}
              />
            ))}
            {!current.length && <p>Only applications were saved.</p>}
          </div>
          <button
            onClick={() =>
              choose(current.filter((t) => !t.lock).map((t) => t.id))
            }
          >
            Select all editable
          </button>
        </section>
        <Stage
          screens={screens}
          units={layout.units}
          items={shown}
          selected={ids}
          choose={choose}
          commit={commit}
          snap={snap}
          preview={!!mode}
        />
        <section className="inspector">
          <h3>
            {selected.length > 1 ? selected.length + " selected" : "Properties"}
          </h3>
          {!available ? (
            <p>
              {first
                ? first.label + " · " + first.lock + ". Read-only."
                : "Select a window to edit."}
            </p>
          ) : (
            <>
              <strong>{first.label}</strong>
              <fieldset disabled={!!mode}>
                <label>
                  Display
                  <select
                    value={screen.id}
                    onChange={(e) => {
                      const to = screens.find((s) => s.id === e.target.value)!;
                      try {
                        commit(
                          selected.map((t) =>
                            relocate(
                              t,
                              screens.find((s) => s.id === t.display)!,
                              to,
                            ),
                          ),
                        );
                      } catch (err) {
                        warn((err as Error).message);
                      }
                    }}
                  >
                    {screens.map((d, i) => (
                      <option key={d.id} value={d.id}>
                        {i + 1} · {d.bounds.width} × {d.bounds.height}
                      </option>
                    ))}
                  </select>
                </label>
                <small>
                  Work area {area(screen).width} × {area(screen).height}{" "}
                  {layout.units}
                </small>
                {selected.length === 1 && (
                  <div className="metrics">
                    {(["x", "y", "width", "height"] as const).map(
                      (field, i) => (
                        <label key={field}>
                          {["X", "Y", "Width", "Height"][i]}
                          <input
                            key={first.id + first[field]}
                            type="number"
                            step="any"
                            defaultValue={first[field]}
                            onBlur={(e) => setNumber(field, e.currentTarget)}
                            onKeyDown={(e) => {
                              if (e.key === "Enter") {
                                e.preventDefault();
                                e.currentTarget.blur();
                              }
                              if (e.key === "Escape") {
                                e.preventDefault();
                                e.currentTarget.value = String(first[field]);
                                focus();
                              }
                            }}
                          />
                        </label>
                      ),
                    )}
                  </div>
                )}
              </fieldset>
              <h3>Presets</h3>
              <div className="patterns">
                {presets.map((p, i) => (
                  <button
                    key={p}
                    aria-pressed={mode === p}
                    onClick={() => {
                      preview(mode === p ? undefined : p);
                      warn("");
                    }}
                  >
                    <span className={"pattern p" + i} aria-hidden="true">
                      {Array.from(
                        { length: [2, 2, 2, 3, 4, 6, 1, 1][i] },
                        (_, j) => (
                          <b key={j} />
                        ),
                      )}
                    </span>
                    {p}
                  </button>
                ))}
              </div>
              <label className="gap">
                Gap ({layout.units})
                <input
                  aria-label="Gap"
                  type="number"
                  min={0}
                  max={128}
                  value={gap}
                  onChange={(e) =>
                    space(clamp(Math.round(+e.target.value), 0, 128))
                  }
                />
              </label>
              {mode && (
                <div className="preview">
                  <p role="status">
                    {plan?.error ||
                      "Preview on display " + (screens.indexOf(screen) + 1)}
                  </p>
                  <button onClick={() => preview(undefined)}>Back</button>
                  <button
                    disabled={!plan?.items}
                    className="primary"
                    onClick={() => {
                      if (plan?.items) commit(plan.items);
                    }}
                  >
                    Apply
                  </button>
                </div>
              )}
            </>
          )}
        </section>
      </div>
      <footer inert={controls}>
        <label className="check">
          <input
            type="checkbox"
            checked={snap}
            onChange={() => toggle(!snap)}
          />
          Snapping
        </label>
        <span>
          Shift-click to select multiple · Arrows to move · Shift + arrows to
          resize
        </span>
        <small>{dirty ? "Unsaved changes" : "Saved arrangement"}</small>
      </footer>
      {error && copy === undefined && (
        <p className="editor-error" role="alert">
          {error}
        </p>
      )}
      {(discard || copy !== undefined) && (
        <div className="shade">
          <div
            role="alertdialog"
            aria-modal="true"
            aria-label={discard ? "Discard changes" : "Save a copy"}
          >
            {discard ? (
              <>
                <h2>Discard unsaved changes?</h2>
                <p>Your saved layout will stay unchanged.</p>
                <button autoFocus onClick={clear}>
                  Keep editing
                </button>
                <button className="danger" onClick={close}>
                  Discard changes
                </button>
              </>
            ) : (
              <>
                <h2>Save as new workspace</h2>
                <input
                  aria-label="Workspace name"
                  placeholder="Workspace name"
                  value={copy}
                  autoFocus
                  maxLength={80}
                  onChange={(e) => name(e.target.value)}
                  onKeyDown={(e) => {
                    if (
                      e.key === "Enter" &&
                      !e.nativeEvent.isComposing &&
                      !e.repeat &&
                      copy?.trim()
                    )
                      void save();
                  }}
                />
                {error && <p role="alert">{error}</p>}
                <button disabled={busy} onClick={clear}>
                  Cancel
                </button>
                <button
                  disabled={busy || !copy?.trim()}
                  className="primary"
                  onClick={() => void save()}
                >
                  Save copy
                </button>
              </>
            )}
          </div>
        </div>
      )}
    </dialog>,
    document.body,
  );
}
