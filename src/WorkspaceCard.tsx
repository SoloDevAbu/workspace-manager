import { Preview } from "./Preview";
import { Restore } from "./Restore";
import { count } from "./model";
import { memo, type RefObject } from "react";
import { Ellipsis, Star } from "./icons";
import type { Workspace, Change, Preferences } from "./model";
import { Badge } from "./Badge";
import type { Modal } from "./WorkspaceDialog";

const date = new Intl.DateTimeFormat(undefined, {
  dateStyle: "short",
});
type Props = {
  w: Workspace;
  status?: string;
  grid: boolean;
  sort: Preferences["sort"];
  busy: boolean;
  expanded: boolean;
  change: (action: Change) => void;
  dialog: (modal: Modal) => void;
  more: (item: Workspace, x: number, y: number) => void;
  trigger: RefObject<HTMLButtonElement | null>;
};
export const WorkspaceCard = memo(function WorkspaceCard({
  w,
  grid,
  sort,
  status,
  busy,
  expanded,
  change,
  dialog,
  more,
  trigger,
}: Props) {
  return (
    <article
      className={w.color}
      data-active={status || undefined}
      onContextMenu={(e) => {
        e.preventDefault();
        trigger.current = e.currentTarget.querySelector(".more");
        more(w, e.clientX, e.clientY);
      }}
    >
      <Badge item={w} />
      <div className="copy">
        <button
          className="title"
          title={w.name}
          onClick={() => dialog({ mode: "Details", item: w })}
        >
          {w.name}
        </button>
        {status ? (
          <small className="active">{status}</small>
        ) : (
          w.description && <p title={w.description}>{w.description}</p>
        )}
      </div>
      {grid && w.layout && (
        <div className="mini">
          <Preview key={w.layout.id} id={w.layout.id} />
          <small>Preview unavailable</small>
        </div>
      )}
      <div className="summary">
        <small className="meta">
          {w.resources ? count(w.resources, "resource") + " · " : null}
          {w.layout ? (
            <>
              {count(w.layout.apps, "app")} ·{" "}
              {count(w.layout.windows, "window")}
              <span title={new Date(w.layout.captured).toLocaleString()}>
                Captured {date.format(w.layout.captured)}
              </span>
            </>
          ) : (
            <>
              No saved layout
              <span>
                {sort === "Created" ? "Created" : "Edited"}{" "}
                {date.format(sort === "Created" ? w.created : w.modified)}
              </span>
            </>
          )}
        </small>
        {(w.layout || !!w.resources) && (
          <div className="launch">
            <Restore item={w} />
          </div>
        )}
      </div>
      <div className="actions">
        <button
          disabled={busy}
          className="star"
          title={w.favorite ? "Remove from favorites" : "Add to favorites"}
          aria-pressed={w.favorite}
          aria-label={"Favorite " + w.name}
          onClick={() =>
            change({
              kind: "favorite",
              id: w.id,
              value: !w.favorite,
            })
          }
        >
          <Star />
        </button>
        <button
          className="more"
          title="Workspace actions"
          aria-expanded={expanded}
          aria-label={"Actions for " + w.name}
          onClick={(e) => {
            trigger.current = e.currentTarget;
            const r = e.currentTarget.getBoundingClientRect();
            more(w, r.right - 178, r.bottom + 4);
          }}
        >
          <Ellipsis />
        </button>
      </div>
    </article>
  );
});
