import { Restore } from "./Restore";
import { count } from "./model";
import { memo, type RefObject } from "react";
import { Ellipsis, Star } from "lucide-react";
import type { Workspace, Change, Preferences } from "./model";
import { Badge } from "./Badge";
import type { Modal } from "./WorkspaceDialog";

const date = new Intl.DateTimeFormat(undefined, {
  month: "short",
  day: "numeric",
  year: "numeric",
});
type Props = {
  w: Workspace;
  status?: string;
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
          onClick={() => dialog({ mode: "Details", item: w })}
        >
          {w.name}
        </button>
        <small>
          {status && <strong>{status} · </strong>}
          {w.resources ? count(w.resources, "resource") + " · " : null}
          {w.layout
            ? count(w.layout.apps, "app") +
              " · " +
              count(w.layout.windows, "window") +
              " · Captured " +
              new Date(w.layout.captured).toLocaleString()
            : "No saved layout"}
        </small>
        {w.description && <p>{w.description}</p>}
      </div>
      <small>
        {sort === "Created" ? "Created" : "Edited"}{" "}
        {date.format(sort === "Created" ? w.created : w.modified)}
      </small>
      <div className="actions">
        {(w.layout || !!w.resources) && <Restore item={w} />}
        <button
          disabled={busy}
          className="star"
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
