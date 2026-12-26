import { expect, test } from "vitest";
import {
  anchors,
  arrange,
  area,
  changed,
  constrain,
  fit,
  project,
  relocate,
  tiles,
  transform,
  unproject,
  type Screen,
  type Tile,
  type Preset,
} from "./geometry";
import type { Layout } from "../native";

const screens: Screen[] = [
  {
    id: "p",
    bounds: { x: 0, y: 0, width: 2400, height: 1440 },
    work: { x: 0, y: 24, width: 2400, height: 1350 },
    primary: true,
    scale: 2,
  },
  {
    id: "v",
    bounds: { x: -990, y: -400, width: 990, height: 1600 },
    work: null,
    primary: false,
    scale: 1.25,
  },
  {
    id: "u",
    bounds: { x: 0, y: -1440, width: 5120, height: 1440 },
    work: null,
    primary: false,
    scale: 1,
  },
];
const first: Tile = {
  x: 100,
  y: 100,
  width: 600,
  height: 380,
  minW: 120,
  minH: 80,
  id: "1",
  display: "p",
  letter: "A",
  color: 1,
  label: "A",
  lock: "",
  missing: false,
};
const second = { ...first, x: 900, id: "2" };
test("fit and inverse keep signed pixels and logical points without drift", () => {
  for (const dim of [402, 1024, 1400, 4000]) {
    const view = fit(screens, dim, 711);
    for (const b of screens) {
      const p = { x: b.bounds.x + 0.5, y: b.bounds.y + 0.375 };
      let result = p;
      for (let i = 0; i < 500; i++)
        result = unproject(project(result, view), view);
      expect(result.x).toBeCloseTo(p.x, 8);
      expect(result.y).toBeCloseTo(p.y, 8);
    }
  }
  const t = relocate(first, screens[0], screens[1]);
  expect(t.display).toBe("v");
  expect(t.width).toBe(first.width);
  expect(relocate(t, screens[1], screens[0]).x).toBeCloseTo(first.x);
});
test("guides snap to neighbors, centers and work edges", () => {
  const move = (dx: number, dy: number, edge = "") =>
    transform([first], screens, [second], dx, dy, edge, 7);
  expect(move(196, 0).guides.x).toBe(900);
  expect(move(803, 0).items[0].x).toBe(900);
  expect(move(0, -74).items[0].y).toBe(24);
  expect(move(198, 0, "e").items[0].width).toBe(800);
  expect(transform([first], screens, [], 196, 0).items[0].x).toBe(296);
  const center = transform([first], screens, [], 798, 0, "", 7);
  expect(center.guides.x).toBe(1200);
});
test("all handles keep valid rectangles inside portrait, negative and ultrawide work areas", () => {
  for (const d of screens) {
    const b = area(d);
    const t = constrain({ ...first, x: b.x + 80, y: b.y + 60 }, d);
    for (const edge of ["n", "s", "e", "w", "nw", "sw", "ne", "se"]) {
      for (const distance of [-10000, -70.5, 200, 10000]) {
        const r = transform([t], screens, [], distance, distance, edge)
          .items[0];
        expect(r.x).toBeGreaterThanOrEqual(b.x);
        expect(r.y).toBeGreaterThanOrEqual(b.y);
        expect(r.width).toBeGreaterThanOrEqual(t.minW);
        expect(r.height).toBeGreaterThanOrEqual(t.minH);
        expect(r.x + r.width).toBeLessThanOrEqual(b.x + b.width);
        expect(r.y + r.height).toBeLessThanOrEqual(b.y + b.height);
        if (edge.includes("w")) expect(r.x + r.width).toBe(t.x + t.width);
        if (edge.includes("n")) expect(r.y + r.height).toBe(t.y + t.height);
      }
    }
  }
});
test("group drag preserves distances and changes saved display links", () => {
  const result = transform([first, second], screens, [], 10, -860);
  expect(result.items.map((t) => t.display)).toEqual(["u", "u"]);
  expect(result.items[1].x - result.items[0].x).toBe(800);
  expect(changed(first, result.items[0])).toBe(true);
  expect(first.display).toBe("p");
});
test("presets divide usable space without mutation or overlap", () => {
  for (const d of screens) {
    const a = area(d);
    for (const [mode, count] of [
      ["Columns", 2],
      ["Rows", 2],
      ["2/3 + 1/3", 2],
      ["Three columns", 3],
      ["Quadrants", 4],
      ["Grid", 7],
      ["Fill", 1],
      ["Center", 1],
    ] as [Preset, number][]) {
      const boxes = arrange(
        Array.from({ length: count }, (_, i) => ({ ...first, id: String(i) })),
        d,
        mode,
        10,
      );
      if (mode === "Fill") expect(boxes[0]).toMatchObject(a);
      if (mode === "2/3 + 1/3")
        expect(boxes[0].width).toBeCloseTo(boxes[1].width * 2);
      if (mode === "Center")
        expect(boxes[0].x + boxes[0].width / 2).toBe(a.x + a.width / 2);
      boxes.forEach((b, i) => {
        expect(b.display).toBe(d.id);
        for (const other of boxes.slice(0, i))
          expect(
            other.x + other.width <= b.x || other.y + other.height <= b.y,
          ).toBe(true);
      });
    }
  }
  expect(() => arrange([first], screens[0], "Quadrants", 8)).toThrow();
  expect(() => arrange([first, second], screens[1], "Columns", 900)).toThrow();
});
test("incomplete captures and special states are read-only", () => {
  const data = {
    displays: screens,
    apps: [
      {
        name: "App",
        windows: ["Minimized", "Fullscreen", "Maximized", null, "Normal"].map(
          (state, i) => ({
            id: String(i),
            bounds: i === 4 ? null : first,
            state,
          }),
        ),
      },
    ],
  } as unknown as Layout;
  expect(tiles(data).map((t) => t.lock)).toEqual([
    "Minimized",
    "Fullscreen",
    "Maximized",
    "Unknown state",
    "No geometry",
  ]);
});

test("a gesture reuses stable snap stops without mixing displays or tie order", () => {
  const left = { ...second, id: "3", display: "v", x: -930 };
  const others = [
    second,
    left,
    { ...second, id: "4", x: 904 },
    { ...second, id: "5" },
  ];
  const cached = anchors(others);
  expect(cached(screens[0])).toBe(cached(screens[0]));
  expect(cached(screens[0]).x).not.toContain(-930);
  expect(cached(screens[1]).x).toContain(-930);
  expect(transform([first], screens, cached, 202, 0, "e", 7).guides.x).toBe(
    900,
  );
  for (const dx of [198, -1030, 0, 196, 10000]) {
    for (const edge of ["", "e", "nw"]) {
      expect(transform([first], screens, cached, dx, 2, edge, 7)).toEqual(
        transform([first], screens, others, dx, 2, edge, 7),
      );
    }
  }
});
