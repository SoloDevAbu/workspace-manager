import type { Rect } from "../detection";
import type { Layout } from "../native";

export type Screen = Layout["displays"][number];
export type Tile = Rect & {
  id: string;
  display: string;
  label: string;
  letter: string;
  color: number;
  lock: string;
  missing: boolean;
  minW: number;
  minH: number;
};
export type View = { x: number; y: number; scale: number };
export type Point = { x: number; y: number };
export const clamp = (v: number, min: number, max: number) =>
  Math.max(min, Math.min(max, v));
export const project = (p: Point, v: View) => ({
  x: p.x * v.scale + v.x,
  y: p.y * v.scale + v.y,
});
export const unproject = (p: Point, v: View) => ({
  x: (p.x - v.x) / v.scale,
  y: (p.y - v.y) / v.scale,
});
export function fit(screens: Screen[], width: number, height: number): View {
  if (!screens.length) return { x: 0, y: 0, scale: 1 };
  const boxes = screens.map((s) => s.bounds);
  const left = Math.min(...boxes.map((b) => b.x)),
    top = Math.min(...boxes.map((b) => b.y));
  const w = Math.max(...boxes.map((b) => b.x + b.width)) - left,
    h = Math.max(...boxes.map((b) => b.y + b.height)) - top;
  const scale = Math.max(
    0.00001,
    Math.min((width - 50) / w, (height - 96) / h),
  );
  return {
    scale,
    x: (width - w * scale) / 2 - left * scale,
    y: (height - h * scale) / 2 - top * scale + 8,
  };
}
export function area(d: Screen): Rect {
  const b = d.bounds,
    a = d.work ?? b;
  const x = Math.max(b.x, a.x),
    y = Math.max(b.y, a.y);
  return {
    x,
    y,
    width: Math.min(a.x + a.width, b.x + b.width) - x,
    height: Math.min(a.y + a.height, b.y + b.height) - y,
  };
}
function nearest(screens: Screen[], p: Point) {
  let dist = Infinity,
    best = screens[0];
  for (const s of screens) {
    const b = s.bounds;
    const d =
      (clamp(p.x, b.x, b.x + b.width) - p.x) ** 2 +
      (clamp(p.y, b.y, b.y + b.height) - p.y) ** 2;
    if (d < dist) {
      best = s;
      dist = d;
    }
  }
  return best;
}
export function tiles(data: Layout): Tile[] {
  const names = new Map<string, number>();
  return data.apps.flatMap((app, color) =>
    app.windows.map((w) => {
      const r = w.bounds ?? { x: 0, y: 0, width: 0, height: 0 };
      const label = app.name || app.identity || "Application " + (color + 1);
      const index = (names.get(label) ?? 0) + 1;
      names.set(label, index);
      const lock = !w.bounds
        ? "No geometry"
        : w.state !== "Normal"
          ? w.state || "Unknown state"
          : !data.displays.length
            ? "No displays"
            : "";
      return {
        ...r,
        id: w.id,
        display: w.display ?? nearest(data.displays, r)?.id ?? "",
        label: label + " · " + index,
        letter: Array.from(label)[0].toUpperCase(),
        color: color % 6,
        lock,
        missing: !w.bounds,
        minW: Math.min(120, r.width),
        minH: Math.min(80, r.height),
      };
    }),
  );
}
export function changed(a: Tile, b: Tile) {
  return (
    a.x !== b.x ||
    a.y !== b.y ||
    a.width !== b.width ||
    a.height !== b.height ||
    a.display !== b.display
  );
}
export function constrain(t: Tile, s: Screen): Tile {
  const b = area(s);
  if (b.width < t.minW || b.height < t.minH) throw Error("Display too small");
  const width = clamp(t.width, t.minW, b.width),
    height = clamp(t.height, t.minH, b.height);
  return {
    ...t,
    display: s.id,
    width,
    height,
    x: clamp(t.x, b.x, b.x + b.width - width),
    y: clamp(t.y, b.y, b.y + b.height - height),
  };
}
export function relocate(t: Tile, from: Screen, to: Screen) {
  const a = area(from),
    b = area(to);
  return constrain(
    {
      ...t,
      x: b.x + ((t.x - a.x) * b.width) / a.width,
      y: b.y + ((t.y - a.y) * b.height) / a.height,
    },
    to,
  );
}

// All pointer deltas are relative to pointer-down. A zoom never changes a saved rectangle.
function stops(b: Rect, axis: "x" | "y") {
  const len = axis === "x" ? b.width : b.height;
  return [b[axis], b[axis] + len / 2, b[axis] + len];
}
// Immutable during one drag. Keep insertion order for equal-distance ties.
export function anchors(others: Tile[]) {
  const cache = new Map<string, { x: number[]; y: number[] }>();
  return (dest: Screen) => {
    let pair = cache.get(dest.id);
    if (!pair) {
      const targets = [
        area(dest),
        ...others.filter((t) => !t.missing && t.display === dest.id),
      ];
      const axis = (a: "x" | "y") => [
        ...new Set(targets.flatMap((t) => stops(t, a))),
      ];
      pair = { x: axis("x"), y: axis("y") };
      cache.set(dest.id, pair);
    }
    return pair;
  };
}
function snap(
  r: Rect,
  axis: "x" | "y",
  edge: string,
  targets: number[],
  threshold: number,
) {
  const points = stops(r, axis);
  const [start, end] = axis === "x" ? ["w", "e"] : ["n", "s"];
  const moving = edge
    ? edge.includes(start)
      ? [points[0]]
      : edge.includes(end)
        ? [points[2]]
        : []
    : points;
  let delta = Infinity,
    guide: number | undefined;
  if (threshold)
    for (const x of targets)
      for (const p of moving) {
        if (Math.abs(p - x) < Math.abs(delta) && Math.abs(p - x) <= threshold) {
          delta = x - p;
          guide = x;
        }
      }
  return { delta: guide === undefined ? 0 : delta, guide };
}
function translate(t: Tile, dx: number, dy: number, edge: string): Tile {
  if (!edge) return { ...t, x: t.x + dx, y: t.y + dy };
  const x = edge.includes("w")
    ? Math.min(t.x + dx, t.x + t.width - t.minW)
    : t.x;
  const y = edge.includes("n")
    ? Math.min(t.y + dy, t.y + t.height - t.minH)
    : t.y;
  return {
    ...t,
    x,
    y,
    width: Math.max(t.minW, t.width + t.x - x + (edge.includes("e") ? dx : 0)),
    height: Math.max(
      t.minH,
      t.height + t.y - y + (edge.includes("s") ? dy : 0),
    ),
  };
}

export function transform(
  selected: Tile[],
  screens: Screen[],
  others: Tile[] | ReturnType<typeof anchors>,
  dx: number,
  dy: number,
  edge = "",
  threshold = 0,
) {
  const guides: { x?: number; y?: number } = {};
  const lead = selected[0];
  const find = (t: Tile) => screens.find((s) => s.id === t.display)!;
  const target = (t: Tile) =>
    edge
      ? find(t)
      : nearest(screens, {
          x: t.x + t.width / 2 + dx,
          y: t.y + t.height / 2 + dy,
        });
  const dest = target(lead);
  if (threshold) {
    const targets = (Array.isArray(others) ? anchors(others) : others)(dest);
    const r = translate(lead, dx, dy, edge);
    const x = snap(r, "x", edge, targets.x, threshold),
      y = snap(r, "y", edge, targets.y, threshold);
    dx += x.delta;
    dy += y.delta;
    guides.x = x.guide;
    guides.y = y.guide;
  }
  const destinations = selected.map(target);
  // Constrain a group as one translation whenever its members fit.
  if (!edge && selected.length > 1) {
    let l = -Infinity,
      r = Infinity,
      top = -Infinity,
      bottom = Infinity;
    selected.forEach((t, i) => {
      const a = area(destinations[i]);
      l = Math.max(l, a.x - t.x);
      r = Math.min(r, a.x + a.width - t.x - t.width);
      top = Math.max(top, a.y - t.y);
      bottom = Math.min(bottom, a.y + a.height - t.y - t.height);
    });
    if (l > r || top > bottom)
      return { items: selected, guides: {} as typeof guides };
    dx = clamp(dx, l, r);
    dy = clamp(dy, top, bottom);
  }
  const items = selected.map((t, i) => {
    const s = destinations[i],
      b = area(s);
    if (t.minW > b.width || t.minH > b.height) return t;
    let u = dx,
      v = dy;
    if (edge.includes("w")) u = Math.max(u, b.x - t.x);
    if (edge.includes("n")) v = Math.max(v, b.y - t.y);
    if (edge.includes("e")) u = Math.min(u, b.x + b.width - t.x - t.width);
    if (edge.includes("s")) v = Math.min(v, b.y + b.height - t.y - t.height);
    return constrain(translate(t, u, v, edge), s);
  });
  for (const axis of ["x", "y"] as const)
    if (!stops(items[0], axis).includes(guides[axis]!)) delete guides[axis];
  return { items, guides };
}

export const presets = [
  "Columns",
  "Rows",
  "2/3 + 1/3",
  "Three columns",
  "Quadrants",
  "Grid",
  "Center",
  "Fill",
] as const;
export type Preset = (typeof presets)[number];
export function arrange(
  selected: Tile[],
  screen: Screen,
  mode: Preset,
  gap: number,
): Tile[] {
  const n = selected.length,
    b = area(screen);
  const single = mode === "Center" || mode === "Fill";
  const required = single
    ? 1
    : mode === "Quadrants"
      ? 4
      : mode === "Three columns"
        ? 3
        : mode === "2/3 + 1/3"
          ? 2
          : 0;
  if (required && required !== n)
    throw Error("Select " + required + " window" + (required > 1 ? "s" : ""));
  if (!single && n < 2) throw Error("Select at least two windows");
  const cols =
    mode === "Rows"
      ? 1
      : mode === "Grid"
        ? Math.ceil(Math.sqrt(n))
        : mode === "Quadrants"
          ? 2
          : n;
  const rows = Math.ceil(n / cols);
  return selected.map((t, i) => {
    if (mode === "Center")
      return constrain(
        {
          ...t,
          x: b.x + (b.width - t.width) / 2,
          y: b.y + (b.height - t.height) / 2,
        },
        screen,
      );
    const col = i % cols,
      row = Math.floor(i / cols);
    const available = b.width - gap * (cols - 1);
    const width =
      mode === "2/3 + 1/3" ? (available * (i ? 1 : 2)) / 3 : available / cols;
    const height = (b.height - gap * (rows - 1)) / rows;
    if (width < t.minW || height < t.minH)
      throw Error("Reduce the gap or select fewer windows");
    const x =
      b.x + col * (width + gap) + (mode === "2/3 + 1/3" && i ? width : 0);
    return constrain(
      { ...t, x, y: b.y + row * (height + gap), width, height },
      screen,
    );
  });
}
