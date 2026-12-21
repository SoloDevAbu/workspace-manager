import { expect, test } from "vitest";
import { blank, select, validate } from "./model";

test("normalizes names and filters descriptions without reordering source data", () => {
  const items = [
    { ...blank, id: "a", name: "Zebra", created: 1, modified: 3 },
    {
      ...blank,
      id: "b",
      name: "Alpha",
      description: "Review",
      created: 2,
      modified: 2,
      favorite: true,
    },
  ];
  expect(validate({ ...blank, name: "  zEBra " }, items)).toBeTruthy();
  expect(validate({ ...blank, name: "  zEBra " }, items, "a")).toBeUndefined();
  expect(select(items, " VIEW ", true, "Name")).toEqual([items[1]]);
  expect(select(items, "", false, "Created")[0].id).toBe("b");
  expect(select(items, "", false, "Modified")[0].id).toBe("a");
  expect(select(items, "", false, "Name")[0].id).toBe("b");
  expect(items[0].id).toBe("a");
});
for (const size of [100, 1000]) {
  test("search, filter and sort " + size + " records", () => {
    const items = Array.from({ length: size }, (_, i) => ({
      ...blank,
      id: String(i),
      name: "Project " + i,
      created: i,
      modified: i,
      favorite: i % 2 === 0,
    }));
    const start = performance.now();
    for (let i = 0; i < 100; i++) {
      expect(select(items, "project 9", false, "Modified").length).toBe(
        size === 100 ? 11 : 111,
      );
      expect(select(items, "", true, "Name")).toHaveLength(size / 2);
    }
    const elapsed = performance.now() - start;
    console.log(size, "rows, 100 search/filter pairs (ms)", elapsed);
    expect(elapsed).toBeLessThan(2000);
  });
}
