import { useEffect, useRef, useState } from "react";
import { layoutPreviews, type Drawing } from "./native";

// Snapshot IDs change on every save. Observe only grid cards and keep at
// most two dashboard pages of tiny normalized rectangles, never whole layouts.
const cache = new Map<string, Drawing>();
type Card = { id: string; show: (data: Drawing) => void };
const pending = new Map<Element, Card>();
let observer: IntersectionObserver | undefined;

async function visible(entries: IntersectionObserverEntry[]) {
  const cards = entries.filter((e) => e.isIntersecting).map((e) => e.target);
  while (cards.length) {
    const batch = cards.splice(0, 12).flatMap((element) => {
      const card = pending.get(element);
      observer?.unobserve(element);
      return card ? [card] : [];
    });
    if (!batch.length) continue;
    // A failed miniature is optional. The saved counts and actions remain.
    const rows = await layoutPreviews(batch.map((card) => card.id)).catch(
      () => [],
    );
    batch.forEach(({ id, show }, i) => {
      const data = rows?.[i];
      if (!data) return;
      cache.set(id, data);
      if (cache.size > 96) cache.delete(cache.keys().next().value!);
      show(data);
    });
  }
}

export function Preview({ id }: { id: string }) {
  const ref = useRef<SVGSVGElement>(null);
  const [drawing, set] = useState(() => cache.get(id));
  useEffect(() => {
    if (drawing || !window.IntersectionObserver) return;
    const element = ref.current!;
    observer ??= new IntersectionObserver(visible);
    pending.set(element, { id, show: set });
    observer.observe(element);
    return () => {
      pending.delete(element);
      observer?.unobserve(element);
    };
  }, [id, drawing]);
  return (
    <svg
      className="preview"
      ref={ref}
      aria-hidden="true"
      width="100%"
      height="100%"
      viewBox="0 0 240 100"
    >
      {drawing?.map((boxes, layer) => (
        <g
          key={layer}
          fill={layer ? "var(--preview-fill)" : "var(--preview-work)"}
          stroke={layer ? "var(--preview-edge)" : "var(--preview-frame)"}
        >
          {boxes.map(([x, y, w, h], i) => (
            <rect
              key={i}
              x={x + layer}
              y={y + layer}
              width={w - layer * 2}
              height={h - layer * 2}
              rx={layer ? 2 : 4}
            />
          ))}
        </g>
      ))}
    </svg>
  );
}
