import {
  memo,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent,
} from "react";
import {
  area,
  anchors,
  fit,
  transform,
  unproject,
  clamp,
  type Tile,
  type View,
  type Screen,
} from "./geometry";
import type { Rect } from "../detection";

function style(r: Rect, k: number) {
  return {
    left: r.x * k,
    top: r.y * k,
    width: r.width * k,
    height: r.height * k,
  };
}
function paint(node: HTMLElement, t: Tile, k: number) {
  const r = style(t, k);
  node.style.left = r.left + "px";
  node.style.top = r.top + "px";
  node.style.width = r.width + "px";
  node.style.height = r.height + "px";
}
function offset(v: { x: number; y: number }) {
  return "translate(" + v.x + "px," + v.y + "px)";
}
type Props = {
  screens: Screen[];
  units: string;
  items: Tile[];
  selected: string[];
  snap: boolean;
  preview: boolean;
  choose: (ids: string[]) => void;
  commit: (tiles: Tile[]) => void;
};
const Box = memo(function Box({
  t,
  k,
  selected,
  single,
}: {
  t: Tile;
  k: number;
  selected: boolean;
  single: boolean;
}) {
  return (
    <div
      className={
        "tile hue" +
        t.color +
        (selected ? " chosen" : "") +
        (t.lock ? " fixed" : "")
      }
      data-box={t.id}
      style={style(t, k)}
      title={t.label}
    >
      <div>
        <span>
          <i>{t.letter}</i>
          {t.label}
        </span>
      </div>
      {single &&
        selected &&
        !t.lock &&
        ["nw", "n", "ne", "w", "e", "sw", "s", "se"].map((h) => (
          <b key={h} data-edge={h} />
        ))}
    </div>
  );
});
export function Stage({
  screens,
  units,
  items,
  selected,
  choose,
  commit,
  snap,
  preview,
}: Props) {
  const board = useRef<HTMLDivElement>(null),
    scene = useRef<HTMLDivElement>(null);
  const gx = useRef<HTMLDivElement>(null),
    gy = useRef<HTMLDivElement>(null);
  const drag = useRef<{
    id: number;
    move: (e: PointerEvent) => void;
    end: (cancel: boolean) => void;
  }>(undefined);
  const [view, set] = useState<View>({ scale: 0, x: 0, y: 0 });
  const [hand, pan] = useState(false);
  const k = view.scale;
  function reset() {
    const el = board.current!;
    set(fit(screens, el.clientWidth, el.clientHeight));
  }
  useLayoutEffect(() => {
    const el = board.current!;
    const observer = new ResizeObserver(() => {
      if (!drag.current) set(fit(screens, el.clientWidth, el.clientHeight));
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [screens]);
  function zoom(
    factor: number,
    x = board.current!.clientWidth / 2,
    y = board.current!.clientHeight / 2,
  ) {
    if (drag.current || !k) return;
    set((v) => {
      const p = unproject({ x, y }, v);
      const scale = clamp(v.scale * factor, 0.00001, 4);
      return { scale, x: x - p.x * scale, y: y - p.y * scale };
    });
  }
  function down(e: PointerEvent<HTMLDivElement>) {
    if (drag.current || e.button > 1) return;
    const start = e.currentTarget;
    start.focus({ preventScroll: true });
    const target = e.target as HTMLElement;
    const id = target.closest<HTMLElement>("[data-box]")?.dataset.box;
    const px = e.clientX,
      py = e.clientY;
    if (!id || hand || e.button === 1) {
      let next = view;
      drag.current = {
        id: e.pointerId,
        move: (event) => {
          next = {
            ...view,
            x: view.x + event.clientX - px,
            y: view.y + event.clientY - py,
          };
          scene.current!.style.transform = offset(next);
        },
        end: (cancel) => {
          if (cancel) scene.current!.style.transform = offset(view);
          else set(next);
        },
      };
    } else {
      if (preview) return;
      const t = items.find((t) => t.id === id)!;
      const extend = e.shiftKey || e.metaKey || e.ctrlKey;
      if (extend || t.lock) {
        choose(
          extend && !t.lock
            ? selected.includes(id)
              ? selected.filter((v) => v !== id)
              : [...selected, id]
            : [id],
        );
        return;
      }
      const ids = selected.includes(id)
        ? [id, ...selected.filter((v) => v !== id)]
        : [id];
      if (!selected.includes(id)) choose(ids);
      const byId = new Map(items.map((t) => [t.id, t]));
      const group = ids.map((id) => byId.get(id)!).filter((t) => !t.lock);
      const nodes = new Map(
        Array.from(
          start.querySelectorAll<HTMLElement>("[data-box]"),
          (node) => [node.dataset.box, node],
        ),
      );
      const chosen = new Set(ids);
      const others = anchors(items.filter((t) => !chosen.has(t.id)));
      const edge = target.dataset.edge || "";
      // Keep ordinary translation off the layout path. A smaller destination
      // can still require resizing, even when dragging by the title.
      const single = group.length === 1 && !edge;
      const node = nodes.get(id)!;
      if (single) node.style.willChange = "transform";
      let next = group;
      let moved = false;
      drag.current = {
        id: e.pointerId,
        move: (event) => {
          const dx = event.clientX - px,
            dy = event.clientY - py;
          if (!moved && !dx && !dy) return;
          moved = true;
          // Retain pointer-down geometry and change only affected nodes.
          // React owns the final styles again once the gesture completes.
          const { items: patch, guides } = transform(
            group,
            screens,
            others,
            dx / k,
            dy / k,
            edge,
            snap && !event.altKey ? 6 / k : 0,
          );
          if (
            single &&
            patch[0].width === t.width &&
            patch[0].height === t.height
          ) {
            if (next[0].width !== t.width || next[0].height !== t.height)
              paint(node, t, k);
            node.style.transform = offset({
              x: (patch[0].x - t.x) * k,
              y: (patch[0].y - t.y) * k,
            });
          } else {
            node.style.transform = "";
            for (const b of patch) paint(nodes.get(b.id)!, b, k);
          }
          next = patch;
          // A guide spanning the board must not invalidate the backing
          // scene every time an edge crosses the snapping threshold.
          gx.current!.style.transform =
            guides.x == null ? "" : offset({ x: guides.x * k + view.x, y: 0 });
          gy.current!.style.transform =
            guides.y == null ? "" : offset({ y: guides.y * k + view.y, x: 0 });
        },
        end: (cancel) => {
          gx.current!.style.transform = gy.current!.style.transform = "";
          node.style.willChange = node.style.transform = "";
          for (const b of group) paint(nodes.get(b.id)!, b, k);
          if (!cancel && moved) commit(next);
          else if (!cancel) choose([id]);
        },
      };
    }
    start.setPointerCapture(e.pointerId);
  }
  function end(e: PointerEvent, cancel: boolean) {
    const d = drag.current;
    if (!d || e.pointerId !== d.id) return;
    drag.current = undefined;
    d.end(cancel);
  }
  const ids = useMemo(() => new Set(selected), [selected]);
  // Exact stacks can have hundreds of layers. Keep every selected window
  // plus the backing surface revealed when the selection moves. Translucent
  // locked tiles never obscure a lower window. The list retains every ID.
  const visible = useMemo(() => {
    const seen = new Set<string>();
    return items
      .slice()
      .reverse()
      .filter((t) => {
        if (t.missing) return false;
        if (ids.has(t.id)) return true;
        const key = [t.x, t.y, t.width, t.height].join(",");
        if (seen.has(key)) return false;
        if (!t.lock) seen.add(key);
        return true;
      })
      .reverse();
  }, [items, ids]);
  return (
    <div className="surface">
      <div className="zoom">
        <button
          title="Pan the canvas (Alt + arrows)"
          aria-label="Pan"
          aria-pressed={hand}
          onClick={() => pan(!hand)}
        >
          ✥ Pan
        </button>
        <button aria-label="Zoom out" onClick={() => zoom(0.8)}>
          −
        </button>
        <output>{Math.round(k * 1000) / 10}%</output>
        <button aria-label="Zoom in" onClick={() => zoom(1.25)}>
          +
        </button>
        <button title="Fit all displays" onClick={reset}>
          Fit
        </button>
      </div>
      <div
        ref={board}
        className={"board" + (hand ? " hand" : "")}
        role="application"
        aria-label="Saved layout canvas"
        tabIndex={0}
        onKeyDown={(e) => {
          if (!e.altKey || !e.key.startsWith("Arrow")) return;
          e.stopPropagation();
          e.preventDefault();
          set((v) => ({
            ...v,
            x:
              v.x +
              (e.key === "ArrowRight" ? -50 : e.key === "ArrowLeft" ? 50 : 0),
            y:
              v.y +
              (e.key === "ArrowDown" ? -50 : e.key === "ArrowUp" ? 50 : 0),
          }));
        }}
        onPointerDown={down}
        onPointerMove={(e) => {
          if (drag.current?.id === e.pointerId) drag.current.move(e);
        }}
        onPointerUp={(e) => end(e, false)}
        onLostPointerCapture={(e) => end(e, true)}
        onPointerCancel={(e) => end(e, true)}
        onWheel={(e) => {
          const b = e.currentTarget.getBoundingClientRect();
          zoom(
            Math.exp(-e.deltaY * 0.002),
            e.clientX - b.left,
            e.clientY - b.top,
          );
        }}
      >
        <div
          ref={scene}
          className="scene"
          style={{ transform: offset(view) }}
          aria-hidden="true"
        >
          {k > 0 &&
            screens.map((d, i) => (
              <div key={d.id}>
                <div className="monitor" style={style(d.bounds, k)}>
                  <small>
                    Display {i + 1} · {d.bounds.width} × {d.bounds.height}{" "}
                    {units}
                    {d.scale ? " · " + Math.round(d.scale * 100) + "%" : ""}
                  </small>
                </div>
                <div className="work-area" style={style(area(d), k)} />
              </div>
            ))}
          {k > 0 &&
            visible.map((t) => (
              <Box
                key={t.id}
                t={t}
                k={k}
                selected={ids.has(t.id)}
                single={ids.size === 1}
              />
            ))}
        </div>
        <div ref={gx} className="guide vertical" />
        <div ref={gy} className="guide horizontal" />
        {!screens.length && <p>No saved displays</p>}
      </div>
    </div>
  );
}
