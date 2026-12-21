import { useRef, useState } from "react";
import {
  cancelRestore,
  restoreLayout,
  nativeDesktop,
  type Outcome,
  type Mapping,
} from "./native";
import { count } from "./RunningApps";
import type { Workspace } from "./model";

export function Restore({
  item,
  mapping,
  automatic,
}: {
  item: Workspace;
  automatic?: () => void;
  mapping?: Mapping | undefined;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [active, show] = useState(!!automatic);
  const [result, set] = useState<Outcome>();
  const [stopping, stop] = useState(false);
  const [error, warn] = useState("");
  const operation = useRef<ReturnType<typeof crypto.randomUUID>>(undefined);
  const key = item.layout?.id;
  if ((!key && !item.resources) || !nativeDesktop()) return null;
  async function run(allow?: string) {
    show(true);
    stop(false);
    warn("");
    set(undefined);
    try {
      operation.current = crypto.randomUUID();
      set(
        await restoreLayout(
          key ?? null,
          allow,
          operation.current,
          mapping,
          item.resources ? item.id : undefined,
        ),
      );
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
          aria-label="Restore workspace"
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
          <h2>{item.name}</h2>
          <p role="status">
            {error ||
              (result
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
            {(result?.review || !!result?.failed || error) && (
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
