import { Safeguards } from "./Safeguards";
import { Resources } from "./Resources";
import { Restore } from "./Restore";
import { nativeDesktop } from "./native";
import { Saved } from "./Capture";
import { useEffect, useRef, useState } from "react";
import { Check, X } from "./icons";
import {
  blank,
  colors,
  icons,
  validate,
  type Workspace,
  type Change,
  type Draft,
} from "./model";
import { Badge, symbols } from "./Badge";
export type Modal =
  | { mode: "Create"; draft?: Draft }
  | { mode: "Edit" | "Delete" | "Details"; item: Workspace };
export function WorkspaceDialog({
  modal,
  finish,
  items,
  close,
  submit,
  busy,
  error,
}: {
  modal: Modal;
  finish: (w?: Workspace, resources?: boolean) => void;
  items: Workspace[];
  close: () => void;
  submit: (change: Change) => void;
  busy: boolean;
  error: string;
}) {
  const { mode } = modal;
  const w = modal.mode === "Create" ? undefined : modal.item;
  const [data, set] = useState<Draft>(() =>
    w
      ? {
          name: w.name,
          description: w.description,
          color: w.color,
          icon: w.icon,
          favorite: w.favorite,
        }
      : (modal.mode === "Create" && modal.draft) || blank,
  );
  const ref = useRef<HTMLDialogElement>(null);
  const [attempt, setAttempt] = useState(false);
  useEffect(() => {
    const el = ref.current!;
    el.showModal();
    return () => el.close();
  }, []);
  const issue = validate(data, items, w?.id);
  const details = mode === "Details",
    remove = mode === "Delete";
  return (
    <dialog
      className={details ? "workspace-info" : "workspace-form"}
      ref={ref}
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) close();
      }}
      aria-labelledby="title"
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (busy) return;
          if (details) return close();
          if (remove && w) return submit({ kind: "delete", id: w.id });
          if (issue) {
            setAttempt(true);
            ref.current
              ?.querySelector<HTMLElement>(
                issue.field === "description" ? "textarea" : "input",
              )
              ?.focus();
            return;
          }
          submit(
            w ? { kind: "edit", id: w.id, data } : { kind: "create", data },
          );
        }}
      >
        <header>
          <Badge item={data} />
          <h2 id="title">
            {details ? "Workspace details" : mode + " workspace"}
          </h2>
          <button
            type="button"
            aria-label="Close"
            disabled={busy}
            onClick={close}
          >
            <X />
          </button>
        </header>
        {details && w ? (
          <>
            <h3>{w.name}</h3>
            {w.description && <p className="description">{w.description}</p>}
            <p>
              {w.favorite ? "Favorite · " : ""}Created{" "}
              {new Date(w.created).toLocaleString()}
            </p>

            {nativeDesktop() && (
              <>
                <Safeguards items={items} id={w.id} />
                <Resources item={w} finish={(item) => finish(item, true)} />
              </>
            )}
            {!w.layout && <Restore item={w} />}
            {w.layout && <Saved item={w} finish={finish} />}
            <p>Modified {new Date(w.modified).toLocaleString()}</p>
          </>
        ) : remove ? (
          <p>
            Delete <strong>{w?.name}</strong>? This cannot be undone.
          </p>
        ) : (
          <>
            <label>
              Name
              <input
                autoFocus
                aria-invalid={attempt && issue?.field === "name"}
                aria-describedby={
                  attempt && issue?.field === "name" ? "issue" : undefined
                }
                value={data.name}
                onChange={(e) => set({ ...data, name: e.target.value })}
                placeholder="Workspace name"
              />
            </label>
            <label>
              Description <small>Optional</small>
              <textarea
                rows={3}
                aria-invalid={attempt && issue?.field === "description"}
                aria-describedby={
                  attempt && issue?.field === "description"
                    ? "issue"
                    : undefined
                }
                value={data.description}
                onChange={(e) => set({ ...data, description: e.target.value })}
                placeholder="What do you use this workspace for?"
              />
            </label>
            <fieldset>
              <legend>Icon</legend>
              {icons.map((icon) => {
                const Icon = symbols[icon];
                return (
                  <button
                    type="button"
                    key={icon}
                    aria-label={icon}
                    title={icon}
                    aria-pressed={data.icon === icon}
                    onClick={() => set({ ...data, icon })}
                  >
                    <Icon />
                  </button>
                );
              })}
            </fieldset>
            <fieldset>
              <legend>Color</legend>
              {colors.map((color) => (
                <button
                  type="button"
                  key={color}
                  title={color}
                  aria-label={color}
                  aria-pressed={data.color === color}
                  className={"dot " + color}
                  onClick={() => set({ ...data, color })}
                >
                  {data.color === color && <Check />}
                </button>
              ))}
            </fieldset>
            <label className="check">
              <input
                type="checkbox"
                checked={data.favorite}
                onChange={(e) => set({ ...data, favorite: e.target.checked })}
              />
              Add to favorites
            </label>
          </>
        )}
        {(error || (attempt && issue)) && (
          <p role="alert" id="issue">
            {error || issue?.message}
          </p>
        )}
        <footer>
          {!details && (
            <button type="button" disabled={busy} onClick={close}>
              Cancel
            </button>
          )}
          <button className={remove ? "danger" : "primary"} disabled={busy}>
            {details
              ? "Done"
              : remove
                ? "Delete"
                : w
                  ? "Save changes"
                  : "Create workspace"}
          </button>
        </footer>
      </form>
    </dialog>
  );
}
