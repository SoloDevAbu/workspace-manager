import { test, expect, type Page } from "@playwright/test";
import type { LayoutEdit } from "../src/native";

async function open(page: Page, count = 6, theme = "Light") {
  await page.setViewportSize({ width: 1400, height: 820 });
  await page.addInitScript(
    ({ count, theme }) => {
      const a = { x: -1440, y: -300, width: 1440, height: 1800 },
        b = { x: 0, y: 0, width: 2400, height: 1400 };
      const screens = [
        {
          id: "left",
          bounds: a,
          work: { ...a, height: 1740 },
          scale: 1.25,
          primary: false,
        },
        {
          id: "right",
          bounds: b,
          work: { ...b, height: 1340 },
          scale: 2,
          primary: true,
        },
      ];
      const names = [
        "Studio Code",
        "Terminal",
        "Browser",
        "Notebook",
        "Calendar",
        "Preview",
      ];
      const boxes = [
        [60, 60, 1300, 1200],
        [1400, 780, 940, 480],
        [-1380, -240, 1320, 920],
        [-1380, 720, 820, 660],
        [1400, 60, 940, 680],
        [-530, 720, 470, 660],
      ];
      const apps = Array.from({ length: count }, (_, i) => {
        const [x, y, width, height] = boxes[i % boxes.length];
        const label = i < 6 ? names[i] : "Window " + i;
        return {
          id: "a" + i,
          name: label,
          identity: null,
          kind: "Bundle",
          windows: [
            {
              id: "w" + i,
              state: i === 5 ? "Minimized" : "Normal",
              display: x < 0 ? "left" : "right",
              bounds: { x, y, width, height },
              instance: "s" + i,
            },
          ],
        };
      });
      const item = {
        name: "Product studio",
        description: "",
        icon: "Code",
        color: "Violet",
        favorite: true,
        created: 1,
        modified: 2,
        id: "ws",
        resources: 1,
        layout: { id: "key", captured: 2, apps: count, windows: count },
      };
      const saves: unknown[] = [];
      Object.assign(window, {
        isTauri: true,
        saves,
        __TAURI_INTERNALS__: {
          transformCallback: () => 1,
          invoke: async (
            cmd: string,
            arg: { edits: LayoutEdit[]; name: string; key: string },
          ) => {
            if (cmd === "health")
              return [
                "Windows",
                false,
                { prefs: { theme, sort: "Name", view: "Grid" }, items: [item] },
              ];
            if (cmd === "access_connect")
              return {
                config: { keys: {}, tray: true },
                failed: [],
                tray_available: true,
              };
            if (cmd === "load_layout")
              return {
                apps,
                displays: screens,
                access: "Standard",
                os: "Windows",
                units: "px",
                issues: [],
              };
            if (cmd === "layout_draft") return;
            if (cmd === "edit_layout") {
              saves.push(arg);
              if (arg.key !== item.layout.id || arg.name === "Stale")
                throw "Layout changed. Reopen workspace details.";
              return {
                ...item,
                id: arg.name ? "copy" : item.id,
                name: arg.name || item.name,
                layout: { ...item.layout, id: "new" },
              };
            }
            throw Error("Unexpected IPC");
          },
        },
      });
    },
    { count, theme },
  );
  await page.goto("/");
  await page
    .getByRole("button", { name: "Product studio", exact: true })
    .click();
  const entry = page.getByRole("button", { name: "Edit layout" });
  await entry.waitFor();
  return entry;
}
const editor = (page: Page) =>
  page.getByRole("dialog", { name: "Layout editor" });
function button(page: Page, name: string) {
  return editor(page).getByRole("button", { name, exact: true });
}
async function ready(page: Page) {
  await expect(editor(page)).toBeVisible();
  await expect
    .poll(
      async () => (await page.locator(".monitor").first().boundingBox())?.width,
    )
    .toBeLessThan(1000);
}
test("pointer and keyboard changes, undo, preview, reset and discard", async ({
  page,
}) => {
  await (await open(page)).click();
  await ready(page);
  const modal = editor(page);
  const tile = modal.locator("[data-box=w0]");
  if (process.env.EDITOR_SCREENSHOT)
    await page.screenshot({ path: "docs/screenshots/editor-light.png" });
  const x = modal.getByLabel("X", { exact: true });
  await expect(x).toHaveValue("60");
  await modal.locator(".board").press("ArrowRight");
  await expect(x).toHaveValue("61");
  await page.keyboard.press("Shift+ArrowRight");
  await expect(modal.getByLabel("Width")).toHaveValue("1301");
  await page.keyboard.press("Control+z");
  await expect(modal.getByLabel("Width")).toHaveValue("1300");
  await page.keyboard.press("Control+y");
  await expect(modal.getByLabel("Width")).toHaveValue("1301");
  await button(page, "Reset").click();
  const corner = tile.locator("[data-edge=se]");
  const r = (await corner.boundingBox())!;
  await page.mouse.move(r.x + 4, r.y + 4);
  await page.mouse.down();
  await page.mouse.move(r.x - 30, r.y - 25, { steps: 5 });
  await page.mouse.up();
  expect(Number(await modal.getByLabel("Width").inputValue())).toBeLessThan(
    1300,
  );
  const box = (await tile.boundingBox())!,
    left = (await modal.locator(".monitor").first().boundingBox())!;
  await page.mouse.move(box.x + 35, box.y + 35);
  await page.mouse.down();
  await page.mouse.move(left.x + 35, left.y + 35, { steps: 10 });
  await expect(modal.locator(".guide.vertical")).toBeVisible();
  await page.mouse.up();
  await expect(x).toHaveValue("-1440");
  await expect(modal.getByRole("combobox")).toHaveValue("left");
  await modal
    .getByRole("button", { name: /Terminal/ })
    .click({ modifiers: ["Shift"] });
  await button(page, "Rows").click();
  await expect(button(page, "Save")).toBeDisabled();
  await button(page, "Apply").click();
  await expect(button(page, "Save")).toBeEnabled();
  await modal.getByRole("button", { name: /Preview · 1/ }).click();
  await expect(modal.getByText(/Read-only/)).toBeVisible();
  await button(page, "Cancel").click();
  await button(page, "Keep editing").click();
  await page.keyboard.press("Escape");
  await button(page, "Discard changes").click();
  await expect(modal).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window, "saves"))).toEqual([]);
});
test("precision save, fit, pan and zoom", async ({ page }) => {
  await (await open(page, 6, "Dark")).click();
  await ready(page);
  const modal = editor(page);
  if (process.env.EDITOR_SCREENSHOT)
    await page.screenshot({ path: "docs/screenshots/editor-dark.png" });
  const scene = modal.locator(".scene");
  const initial = await scene.getAttribute("style");
  await button(page, "Zoom in").click();
  expect(await scene.getAttribute("style")).not.toEqual(initial);
  await button(page, "Fit").click();
  await expect(scene).toHaveAttribute("style", initial!);
  await button(page, "Pan").click();
  await scene.locator(".tile").first().dragTo(scene.locator(".tile").nth(2));
  expect(await scene.getAttribute("style")).not.toEqual(initial);
  const x = modal.getByLabel("X", { exact: true });
  await x.fill("91.5");
  await x.press("Enter");
  await button(page, "Save").click();
  await expect(modal).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window, "saves"))).toEqual([
    {
      id: "ws",
      key: "key",
      name: null,
      edits: [
        {
          id: "w0",
          display: "right",
          x: 91.5,
          y: 60,
          width: 1300,
          height: 1200,
        },
      ],
    },
  ]);
});
test("failed submission preserves draft for save as new", async ({ page }) => {
  await (await open(page)).click();
  await ready(page);
  await button(page, "Fill").click();
  await button(page, "Apply").click();
  await button(page, "Save as new workspace").click();
  const input = editor(page).getByLabel("Workspace name");
  await input.fill("Stale");
  await button(page, "Save copy").click();
  await expect(editor(page).getByRole("alert")).toContainText("Layout changed");
  await input.fill("Second desk");
  await button(page, "Save copy").click();
  await expect(
    page.getByRole("button", { name: "Second desk", exact: true }),
  ).toBeVisible();
  expect(
    await page.evaluate(() => Reflect.get(window, "saves")[1].edits[0].width),
  ).toBe(2400);
});
for (const count of [10, 50, 100, 500])
  test("Editor benchmark " + count, async ({ page }) => {
    const entry = await open(page, count);
    const cdp = await page.context().newCDPSession(page);
    async function heap() {
      await cdp.send("HeapProfiler.collectGarbage");
      return Math.round(
        (await cdp.send("Runtime.getHeapUsage")).usedSize / 1024,
      );
    }
    const before = await heap();
    const elapsed = await entry.evaluate(async (el) => {
      const start = performance.now();
      (el as HTMLButtonElement).click();
      const frame = () =>
        new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
      while (performance.now() - start < 3000) {
        await frame();
        const monitor = document.querySelector(".monitor");
        if (
          monitor &&
          monitor.getBoundingClientRect().width < 1000 &&
          document.querySelector(".tile")
        ) {
          await frame();
          return performance.now() - start;
        }
      }
      throw Error("Editor did not fit");
    });
    const opened = await heap();
    const tile = editor(page).locator("[data-box=w0]");
    const b = (await tile.boundingBox())!;
    const origin = { x: b.x + 24, y: b.y + 24 };
    await page.mouse.move(origin.x, origin.y);
    await page.mouse.down();
    const stats = await page.evaluate(async (p) => {
      const board = document.querySelector(".board")!;
      const tile = document.querySelector("[data-box=w0]")!;
      const samples: number[] = [],
        frames: number[] = [];
      const first = tile.getBoundingClientRect().x;
      let last = 0;
      for (let i = 1; i <= 40; i++) {
        const t = await new Promise<number>((resolve) =>
          requestAnimationFrame(resolve),
        );
        if (last) frames.push(t - last);
        last = t;
        const a = performance.now();
        board.dispatchEvent(
          new PointerEvent("pointermove", {
            pointerId: 1,
            clientX: p.x + i * 2,
            clientY: p.y,
            bubbles: true,
            buttons: 1,
            altKey: i % 2 === 0,
          }),
        );
        tile.getBoundingClientRect();
        samples.push(performance.now() - a);
      }
      if (tile.getBoundingClientRect().x < first + 60) throw Error("No drag");
      const profile = (v: number[]) => {
        v.sort((a, b) => a - b);
        return [
          v[Math.floor(v.length / 2)],
          v[Math.floor(v.length * 0.95)],
          v[v.length - 1],
        ].map((n) => +n.toFixed(2));
      };
      return { move: profile(samples), frame: profile(frames) };
    }, origin);
    await page.mouse.up();
    await button(page, "Cancel").click();
    await button(page, "Discard changes").click();
    await expect(editor(page)).toHaveCount(0);
    const closed = await heap();
    console.log(
      "Editor",
      count,
      "open ms",
      elapsed.toFixed(1),
      "heap KiB",
      before,
      opened,
      closed,
      JSON.stringify(stats),
    );
    expect(stats.move[0]).toBeLessThan(16.67);
    expect(elapsed).toBeLessThan(3000);
  });
