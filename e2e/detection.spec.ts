import { expect, test } from "@playwright/test";
import type { Report } from "../src/detection";

test("browser preview never invents a desktop", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Running Apps" }).click();
  await expect(page.getByText(/Native detection is unavailable/)).toBeVisible();
  await expect(page.getByRole("button", { name: "Refresh" })).toHaveCount(0);
});

test("synthetic desktop navigation and manual refresh", async ({ page }) => {
  const report = fixture();
  await page.addInitScript((data) => {
    Object.assign(window, {
      isTauri: true,
      probes: 0,
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        invoke: async (command: string) => {
          if (command === "access_connect")
            return {
              config: { keys: { switch: "Ctrl+Alt+K" }, tray: true },
              failed: [],
              tray_available: true,
            };
          if (command === "health")
            return [
              "Windows",
              false,
              {
                items: [],
                prefs: { theme: "Light", sort: "Modified", view: "Grid" },
              },
            ];
          if (command !== "detect_running") throw Error();
          const w = window as typeof window & { probes: number };
          w.probes++;
          return data;
        },
      },
    });
  }, report);
  const calls = () =>
    page.evaluate(() => (window as typeof window & { probes: number }).probes);
  await page.setViewportSize({ width: 1120, height: 840 });
  await page.goto("/");
  await expect(page.getByText("No workspaces yet")).toBeVisible();
  expect(await calls()).toBe(0);
  await page.getByRole("button", { name: "Running Apps" }).click();
  await expect(page.getByText("3 apps · 4 windows · 2 displays")).toBeVisible();
  const row = page.getByRole("button", { name: /Atlas Editor/ });
  await row.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Project overview")).toBeVisible();
  await expect(page.getByText("Display 2 · 96 DPI")).toBeVisible();
  if (process.env.DETECTION_SCREENSHOT) {
    await row.evaluate((el) => el.blur());
    await page.screenshot({
      path: "docs/screenshots/phase12/running-apps.png",
    });
  }
  await page.getByRole("searchbox").fill("overview");
  await expect(page.getByText("1 app · 1 window · 2 displays")).toBeVisible();
  await page.getByLabel("Window state").selectOption("Normal");
  await expect(page.getByText(/No matches/)).toBeVisible();
  expect(await calls()).toBe(1);
  await page.getByRole("button", { name: "Refresh" }).click();
  await expect(page.getByText("3 apps · 4 windows · 2 displays")).toBeVisible();
  expect(await calls()).toBe(2);
  await page.setViewportSize({ width: 400, height: 650 });
  await row.click();
  await expect(page.getByText("Project overview")).toBeVisible();
  expect(
    await page
      .locator("main")
      .evaluate((el) => el.scrollWidth === el.clientWidth),
  ).toBe(true);
});

test("limited access retains real layout controls without automatic prompts", async ({
  page,
}) => {
  await page.addInitScript(() => {
    const bounds = { x: 0, y: 0, width: 1512, height: 982 };
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        invoke: async (command: string) => {
          if (command === "access_connect")
            return {
              config: { keys: { switch: "Ctrl+Alt+K" }, tray: true },
              failed: [],
              tray_available: true,
            };
          if (command === "health")
            return [
              "macOS",
              false,
              {
                items: [],
                prefs: { theme: "Dark", sort: "Modified", view: "Grid" },
              },
            ];
          if (command !== "detect_running") throw Error();
          return {
            access: "Limited",
            issues: [],
            displays: [
              {
                id: "1",
                primary: true,
                scale: 2,
                bounds,
                work: { ...bounds, y: 32, height: 900 },
              },
            ],
            apps: [
              {
                pids: [104],
                name: "Atlas Editor",
                identity: "example.atlas",
                windows: [
                  {
                    pid: 104,
                    title: null,
                    display: 0,
                    bounds: { x: 72, y: 64, width: 850, height: 680 },
                    dpi: null,
                    state: null,
                    visible: true,
                  },
                ],
              },
            ],
          };
        },
      },
    });
  });
  await page.setViewportSize({ width: 1040, height: 830 });
  await page.goto("/");
  await page.getByRole("button", { name: "Running Apps" }).click();
  await expect(page.getByText("Limited access")).toBeVisible();
  const row = page.getByRole("button", { name: /Atlas Editor/ });
  await row.click();
  await expect(page.getByText("Title unavailable")).toBeVisible();
  if (process.env.DETECTION_SCREENSHOT) {
    await page.mouse.move(0, 0);
    await row.evaluate((el) => el.blur());
    await page.screenshot({
      path: "docs/screenshots/phase12/running-limited.png",
    });
  }
});

function fixture() {
  const bounds = { x: 0, y: 0, width: 1920, height: 1080 };
  const report: Report = {
    access: "Standard",
    issues: [],
    displays: [
      {
        id: "DISPLAY1",
        primary: true,
        bounds,
        work: { ...bounds, height: 1040 },
        scale: 1.25,
      },
      {
        id: "DISPLAY2",
        primary: false,
        bounds: { ...bounds, x: -1920 },
        work: { ...bounds, x: -1920, height: 1040 },
        scale: 1,
      },
    ],
    apps: ["Atlas Editor", "Canvas Studio", "Notes"].map((name, i) => ({
      name,
      identity: name.replace(" ", "") + ".exe",
      pids: [400 + i],
      windows: [
        {
          pid: 400 + i,
          title: ["Design system", "Library", "Release checklist"][i],
          visible: true,
          state: "Normal",
          display: 0,
          dpi: 120,
          bounds: { x: 64, y: 48, width: 1280, height: 880 },
        },
      ],
    })),
  };
  report.apps[0].pids.push(503);
  report.apps[0].windows.push({
    pid: 503,
    title: "Project overview",
    state: "Maximized",
    display: 1,
    dpi: 96,
    bounds: { ...bounds, x: -1920, height: 1040 },
    visible: true,
  });
  return report;
}

test("capture selection, review, cancel, update and remove a synthetic layout", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1160, height: 840 });
  await page.addInitScript((data) => {
    const prefs = { theme: "Light", sort: "Modified", view: "Grid" };
    const layout = {
      apps: 1,
      windows: 1,
      captured: 1700000000000,
      id: "snapshot",
    };
    const item = {
      id: "dest",
      name: "Studio",
      description: "",
      icon: "Folder",
      color: "Blue",
      created: 1699900000000,
      modified: 1700000000000,
      favorite: false,
    };
    Object.assign(window, {
      isTauri: true,
      events: [],
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        invoke: async (command: string, args: unknown) => {
          const log = (window as typeof window & { events: unknown[] }).events;
          log.push([command, args]);
          switch (command) {
            case "access_connect":
              return Promise.resolve({
                config: { keys: { switch: "Ctrl+Alt+K" }, tray: true },
                failed: [],
                tray_available: true,
              });
            case "health":
              return ["Windows", false, { items: [item], prefs }];
            case "begin_capture":
              return ["token", data];
            case "cancel_capture":
              return;
            case "save_capture":
              return { ...item, layout };
            case "clear_layout":
              return item;
            case "load_layout":
              return {
                ...data,
                os: "Windows",
                units: "px",
                apps: [
                  {
                    ...data.apps[0],
                    id: "app",
                    kind: "Executable",
                    windows: [
                      {
                        ...data.apps[0].windows[1],
                        id: "win",
                        display: "DISPLAY2",
                        title: null,
                      },
                    ],
                  },
                ],
              };
            default:
              throw Error();
          }
        },
      },
    });
  }, fixture());
  await page.goto("/");
  const click = (name: string) =>
    page.getByRole("button", { name, exact: true }).click();
  const events = () =>
    page.evaluate(
      () => (window as typeof window & { events: [string, unknown][] }).events,
    );
  await click("Capture current desktop");
  await click("Select all");
  await expect(page.getByText("3 apps · 4 windows selected")).toBeVisible();
  await click("Deselect all");
  await expect(page.getByRole("button", { name: "Review" })).toBeDisabled();
  await page.getByRole("checkbox", { name: "Select Atlas Editor" }).check();
  await page.getByRole("button", { name: /Atlas Editor/ }).click();
  await page.getByRole("checkbox", { name: "Select Design system" }).uncheck();
  if (process.env.CAPTURE_SCREENSHOT)
    await page.screenshot({ path: "docs/screenshots/phase12/capture.png" });
  await click("Review");
  await expect(page.getByText(/Project overview/)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(
    page.getByRole("button", { name: "Capture current desktop" }),
  ).toBeFocused();
  await expect
    .poll(events)
    .toContainEqual(["cancel_capture", { token: "token" }]);
  expect((await events()).some(([c]) => c === "save_capture")).toBe(false);
  await click("Actions for Studio");
  await click("Capture");
  await page
    .getByRole("searchbox", { name: "Search apps and windows" })
    .fill("overview");
  await page.getByRole("checkbox", { name: "Select Project overview" }).check();
  await click("Review");
  await click("Save layout");
  await expect(page.locator("article .meta")).toContainText("1 app · 1 window");
  await expect(page.locator("article .meta span")).toContainText("Captured");
  expect(await events()).toContainEqual([
    "save_capture",
    {
      token: "token",
      target: { existing: { id: "dest", replace: null } },
      selection: [{ app: 0, windows: [1] }],
    },
  ]);
  await click("Actions for Studio");
  await click("Update layout");
  await page.getByRole("checkbox", { name: "Select Atlas Editor" }).check();
  await page.getByRole("button", { name: /Atlas Editor/ }).click();
  await page.getByRole("checkbox", { name: "Select Design system" }).uncheck();
  await click("Review");
  await expect(page.getByText(/replaces the saved layout/)).toBeVisible();

  await click("Replace layout");
  expect(await events()).toContainEqual([
    "save_capture",
    {
      token: "token",
      target: { existing: { id: "dest", replace: "snapshot" } },
      selection: [{ app: 0, windows: [1] }],
    },
  ]);
  await click("Studio");
  await page.locator("summary").filter({ hasText: "Atlas Editor" }).click();
  await expect(page.getByText(/Maximized.*-1920/)).toBeVisible();
  if (process.env.CAPTURE_SCREENSHOT)
    await page.screenshot({ path: "docs/screenshots/phase12/saved.png" });
  await click("Delete layout");
  await click("Confirm layout deletion");
  await expect(page.getByText("No saved layout")).toBeVisible();
});

test("new capture handles denied access, retry and a name conflict", async ({
  page,
}) => {
  await page.setViewportSize({ width: 410, height: 640 });
  await page.addInitScript((data) => {
    let attempt = 0;
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        invoke: async (command: string, args: { target: { new: string } }) => {
          switch (command) {
            case "access_connect":
              return Promise.resolve({
                config: { keys: { switch: "Ctrl+Alt+K" }, tray: true },
                failed: [],
                tray_available: true,
              });
            case "health":
              return [
                "macOS",
                false,
                {
                  items: [],
                  prefs: { theme: "Dark", sort: "Modified", view: "Grid" },
                },
              ];
            case "begin_capture":
              if (!attempt++) throw Error();
              return [
                "token",
                { ...data, access: "Limited", issues: ["Timeout"] },
              ];
            case "cancel_capture":
              return;
            case "save_capture":
              if (args.target.new === "Taken")
                return Promise.reject("Name already in use");
              return {
                name: args.target.new,
                id: "new",
                description: "",
                color: "Blue",
                icon: "Folder",
                favorite: false,
                created: 1,
                modified: 2,
                layout: { apps: 3, windows: 4, id: "test", captured: 3 },
              };
            default:
              throw Error();
          }
        },
      },
    });
  }, fixture());
  await page.goto("/");
  const click = (name: string) =>
    page.getByRole("button", { name, exact: true }).click();
  await click("Capture current desktop");
  await click("Scan again");
  await expect(page.getByText("Limited access")).toBeVisible();
  await click("Select all");
  await click("Review");
  await expect(page.getByText(/Partial capture/)).toBeVisible();
  await page.getByLabel("Workspace name").fill("Taken");
  await click("Save layout");
  await expect(page.getByRole("alert")).toContainText("Name already in use");
  await page.getByLabel("Workspace name").fill("Lab");
  await click("Save layout");
  await expect(page.getByText("Lab", { exact: true })).toBeVisible();
});
