import { expect, test } from "@playwright/test";
import type { Report } from "../src/detection";

test("browser preview never invents a desktop", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Running Apps" }).click();
  await expect(page.getByText(/Native detection is unavailable/)).toBeVisible();
  await expect(page.getByRole("button", { name: "Refresh" })).toHaveCount(0);
});

test("synthetic desktop navigation and manual refresh", async ({ page }) => {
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
  await page.addInitScript((data) => {
    Object.assign(window, {
      isTauri: true,
      probes: 0,
      __TAURI_INTERNALS__: {
        invoke: async (command: string) => {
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
    await page.screenshot({ path: "docs/screenshots/running-apps.png" });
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
        invoke: async (command: string) => {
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
    await page.screenshot({ path: "docs/screenshots/running-limited.png" });
  }
});
