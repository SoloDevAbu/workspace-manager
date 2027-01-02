import { test, expect, type Page } from "@playwright/test";
import type { LayoutEdit } from "../src/native";

async function open(page: Page, count = 6, theme = "Light", distinct = false) {
  await page.setViewportSize({ width: 1400, height: 820 });
  await page.addInitScript(
    ({ count, theme, distinct }) => {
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
              bounds: {
                x: distinct ? x + (i % 31) : x,
                y: distinct ? y + Math.floor(i / 31) : y,
                width,
                height,
              },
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
            arg: {
              edits: LayoutEdit[];
              name: string;
              key: string;
              events: { onmessage: (id: string) => void };
            },
          ) => {
            if (cmd === "health")
              return [
                "Windows",
                false,
                { prefs: { theme, sort: "Name", view: "Grid" }, items: [item] },
              ];
            if (cmd === "restore_layout") document.title = "unexpected restore";
            if (cmd === "access_connect") {
              window.addEventListener("shortcut", () =>
                arg.events.onmessage("ws"),
              );
              window.addEventListener("quit-test", () =>
                arg.events.onmessage("close-editor"),
              );
              return {
                config: { keys: {}, tray: true },
                failed: [],
                tray_available: true,
              };
            }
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
    { count, theme, distinct },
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
    await page.screenshot({
      path: "docs/screenshots/phase12/editor-light.png",
    });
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
  await expect(modal.locator(".guide.vertical")).toBeInViewport();
  await page.mouse.up();
  await expect(modal.locator(".guide.vertical")).not.toBeInViewport();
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
  await expect(modal.locator(".board")).toBeFocused();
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
    await page.screenshot({ path: "docs/screenshots/phase12/editor-dark.png" });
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
  await input.dispatchEvent("keydown", { key: "Enter", isComposing: true });
  await input.dispatchEvent("keydown", { key: "Enter", repeat: true });
  expect(await page.evaluate(() => Reflect.get(window, "saves"))).toEqual([]);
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
test("stacked layers stay selectable and desktop actions respect a dirty draft", async ({
  page,
}) => {
  await (await open(page, 50)).click();
  await ready(page);
  const modal = editor(page);
  await expect(modal.locator(".layers [data-id]")).toHaveCount(50);
  const previousSize = page.viewportSize()!;
  await page.setViewportSize({ width: 400, height: 520 });
  await expect(button(page, "Select all editable")).toBeInViewport();
  await button(page, "Select all editable").click();
  await expect(modal.getByText(/\d+ selected/)).toBeAttached();
  await page.setViewportSize(previousSize);
  await modal.locator("[data-id=w0]").click();
  await expect(modal.locator(".tile")).toHaveCount(7);
  const promoted = () =>
    modal
      .locator(".tile")
      .evaluateAll(
        (nodes) =>
          nodes.filter((n) => getComputedStyle(n).willChange === "transform")
            .length,
      );
  expect(await promoted()).toBe(1);
  await modal.locator("[data-id=w12]").click({ modifiers: ["Shift"] });
  expect(await promoted()).toBe(0);
  await modal.locator("[data-id=w12]").click();
  expect(await promoted()).toBe(1);
  await expect(modal.locator("[data-box=w12]")).toHaveClass(/chosen/);
  await modal.locator(".board").press("ArrowRight");
  await page.evaluate(() => {
    window.dispatchEvent(new Event("shortcut"));
    window.dispatchEvent(new Event("quit-test"));
  });
  await button(page, "Keep editing").click();
  await expect(modal.getByLabel("X", { exact: true })).toHaveValue("61");
  await expect(page).toHaveTitle("Workspace Manager");
  await button(page, "Save").click();
  await expect(modal).toHaveCount(0);
  expect(
    await page.evaluate(() =>
      Reflect.get(window, "saves")[0].edits.map((e: LayoutEdit) => e.id),
    ),
  ).toEqual(["w12"]);
});
for (const count of [10, 50, 100, 500])
  test("Editor benchmark " + count, async ({ page }) => {
    const entry = await open(
      page,
      count,
      "Light",
      !!process.env.EDITOR_DISTINCT,
    );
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
    await page
      .locator(".studio header")
      .getByRole("button", { name: "Cancel" })
      .click();
    await page
      .locator(".studio .shade")
      .getByRole("button", { name: "Discard changes" })
      .click();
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

if (process.env.EDITOR_SOAK)
  test("repeated editor cleanup and gesture boundaries", async ({ page }) => {
    test.setTimeout(180000);
    const entry = await open(page, 100);
    const cdp = await page.context().newCDPSession(page);
    async function sample(cycle: number) {
      await cdp.send("HeapProfiler.collectGarbage");
      const { nodes, jsEventListeners } = await cdp.send(
        "Memory.getDOMCounters",
      );
      const { usedSize } = await cdp.send("Runtime.getHeapUsage");
      console.log(
        "Closed",
        cycle,
        "KiB",
        Math.round(usedSize / 1024),
        "nodes",
        nodes,
        "listeners",
        jsEventListeners,
      );
      return { nodes, jsEventListeners };
    }
    const rounds = Math.max(10, Math.min(100, Number(process.env.EDITOR_SOAK)));
    const timings: number[] = [];
    let warm;
    for (let i = 1; i <= rounds; i++) {
      await entry.evaluate((el) => (el as HTMLButtonElement).click());
      await page.locator(".tile").first().waitFor();
      timings.push(
        await page.evaluate(async () => {
          const root = document.querySelector(".studio")!;
          const board = root.querySelector(".board")!;
          const click = async (text: string) => {
            const button = Array.from(root.querySelectorAll("button")).find(
              (b) => b.textContent?.includes(text),
            );
            if (!button || button.disabled) throw Error(text);
            button.click();
            await Promise.resolve();
          };
          const start = performance.now();
          await click("Select all editable");
          await click("Grid");
          await click("Apply");
          for (const key of [
            "ArrowDown",
            "ArrowRight",
            "ArrowLeft",
            "ArrowUp",
          ]) {
            board.dispatchEvent(
              new KeyboardEvent("keydown", { key, bubbles: true }),
            );
            await Promise.resolve();
          }
          await click("Undo");
          await click("Redo");
          await click("Fit");
          board.getBoundingClientRect();
          return performance.now() - start;
        }),
      );
      await page
        .locator(".studio header button", { hasText: "Cancel" })
        .evaluate((el) => (el as HTMLButtonElement).click());
      await page
        .locator(".studio .danger")
        .evaluate((el) => (el as HTMLButtonElement).click());
      await page.locator(".studio").waitFor({ state: "detached" });
      if (i === 5 || i === rounds)
        await page.evaluate(
          () =>
            new Promise((resolve) =>
              requestAnimationFrame(() => requestAnimationFrame(resolve)),
            ),
        );
      if (i === 5) warm = await sample(i);
      else if (i === rounds) {
        const last = await sample(i);
        expect(last.nodes).toBeLessThan(warm!.nodes + 300);
        expect(last.jsEventListeners).toBeLessThan(warm!.jsEventListeners + 20);
      }
    }
    timings.sort((a, b) => a - b);
    console.log(
      "Preset and group edit batch ms median / max",
      timings[Math.floor(rounds / 2)],
      timings.at(-1),
    );
  });

if (process.env.EDITOR_SOAK)
  test("bounded undo history releases the redo branch", async ({ page }) => {
    await (await open(page, 100)).click();
    await ready(page);
    const cdp = await page.context().newCDPSession(page);
    async function heap() {
      await cdp.send("HeapProfiler.collectGarbage");
      return Math.round(
        (await cdp.send("Runtime.getHeapUsage")).usedSize / 1024,
      );
    }
    const sample = [await heap()];
    const press = (key: string, count: number) =>
      page.evaluate(
        async ({ key, count }) => {
          const board = document.querySelector(".board")!;
          for (let i = 0; i < count; i++) {
            board.dispatchEvent(
              new KeyboardEvent("keydown", {
                key,
                ctrlKey: key === "z",
                bubbles: true,
              }),
            );
            await Promise.resolve();
          }
        },
        { key, count },
      );
    for (let i = 0; i < 3; i++) {
      await press("ArrowRight", 100);
      sample.push(await heap());
    }
    console.log("History heap KiB at 0/100/200/300 edits", sample);
    await press("z", 100);
    await expect(button(page, "↶ Undo")).toBeDisabled();
    await expect(editor(page).getByLabel("X", { exact: true })).toHaveValue(
      "260",
    );
    await press("ArrowLeft", 1);
    await expect(button(page, "↷ Redo")).toBeDisabled();
    await button(page, "Reset").click();
    await expect(editor(page).getByLabel("X", { exact: true })).toHaveValue(
      "60",
    );
  });
