import { createContext, useContext, useRef, useState } from "react";
import {
  cancelRestore,
  restoreLayout,
  scheduledRestore,
  nativeDesktop,
  type Outcome,
  type Mapping,
} from "./native";
import { count } from "./model";
import type { Workspace } from "./model";

export const Switched = createContext((view: Outcome["session"]) => {
  void view;
});
export function Restore({
  ticket,
  undo,
  item,
  mapping,
  automatic,
}: {
  ticket?: string;
  item: Workspace;
  undo?: boolean;
  automatic?: () => void;
  mapping?: Mapping | undefined;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [active, show] = useState(!!automatic);
  const [result, set] = useState<Outcome>();
  const [stopping, stop] = useState(false);
  const [error, warn] = useState("");
  const operation = useRef<string>(undefined);
  const switched = useContext(Switched);
  const key = item.layout?.id;
  if ((!undo && !key && !item.resources) || !nativeDesktop()) return null;
  async function run(allow?: string) {
    show(true);
    stop(false);
    warn("");
    set(undefined);
    try {
      const initial = ticket && !operation.current;
      operation.current = initial ? ticket : crypto.randomUUID();
      const next = initial
        ? await scheduledRestore(ticket)
        : await restoreLayout(
            undo ? null : (key ?? null),
            allow,
            operation.current,
            mapping,
            !undo && item.resources ? item.id : undefined,
            undo,
          );
      set(next);
      if (next.session && !next.review) switched(next.session);
      if (ticket && !next.confirm && !next.failed) automatic?.();
    } catch (e) {
      warn(typeof e === "string" ? e : "Restore failed");
    }
  }
  const done = !!result || !!error;
  function close() {
    if (done) {
      dialog.current?.close();
      automatic?.();
      show(false);
      set(undefined);
      warn("");
    } else {
      stop(true);
      if (operation.current)
        void cancelRestore(operation.current).catch(() => stop(false));
    }
  }
  return (
    <>
      {!automatic && (
        <button type="button" className="primary" onClick={() => run()}>
          Restore
        </button>
      )}
      {active && (
        <dialog
          className="restore"
          aria-label={undo ? "Undo Last Switch" : "Restore workspace"}
          ref={(el) => {
            dialog.current = el;
            if (el && !el.open) {
              el.showModal();
              if (automatic && !operation.current) void run();
            }
          }}
          onCancel={(e) => {
            e.preventDefault();
            e.stopPropagation();
            close();
          }}
        >
          <h2>{undo ? "Undo Last Switch" : item.name}</h2>
          <p role="status">
            {error ||
              (undo && !stopping
                ? result
                  ? result.failed
                    ? "Undo incomplete"
                    : "Undo complete"
                  : "Undoing…"
                : result
                  ? result.review
                    ? "Review launch sequence"
                    : result.failed
                      ? "Restore incomplete"
                      : "Restore complete"
                  : stopping
                    ? "Cancelling…"
                    : item.resources
                      ? "Restoring workspace…"
                      : "Restoring windows…")}
          </p>
          {result && (
            <>
              {!result.review && (
                <strong>
                  {count(result.restored, "window")} verified ·{" "}
                  {count(result.launched, "app")} launched
                </strong>
              )}
              <section className="guidance">
                {result.rows.map((row, i) => (
                  <p key={i}>{row}</p>
                ))}
              </section>
              {result.confirm && !result.review && (
                <p>
                  Open the listed missing apps without arguments? Documents and
                  tabs may not reopen.
                </p>
              )}
            </>
          )}
          <footer>
            <button type="button" disabled={!done && stopping} onClick={close}>
              {done ? "Done" : "Cancel"}
            </button>
            {(result?.review ||
              (!!result?.failed && (!undo || result.session?.undo)) ||
              error) && (
              <button
                type="button"
                className="primary"
                onClick={() => run(result?.confirm ?? undefined)}
              >
                {result?.review
                  ? "Open resources"
                  : result?.confirm
                    ? "Allow launch and retry"
                    : "Retry"}
              </button>
            )}
          </footer>
        </dialog>
      )}
    </>
  );
}
