import { expect, test } from "@playwright/test";

test("skip, revisit and edit a starter without committing it first", async ({
  page,
}) => {
  await page.setViewportSize({ width: 400, height: 665 });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  const guide = page.getByRole("region", { name: "Getting started" });
  await expect(guide).toBeVisible();
  expect(
    await guide.evaluate((node) => node.scrollWidth <= node.clientWidth),
  ).toBe(true);
  await expect(
    guide.getByRole("button", { name: "Capture a layout" }),
  ).toHaveCount(0);
  const skip = guide.getByRole("button", { name: "Skip guide" });
  await skip.focus();
  await page.keyboard.press("Enter");
  await expect(guide).toHaveCount(0);
  await page.reload();
  const button = (name: string) =>
    page.getByRole("button", { name, exact: true });
  await expect(button("Create workspace")).toBeVisible();
  await expect(guide).toHaveCount(0);
  await button("Settings").click();
  await button("Getting started").click();
  for (const name of ["Development", "Content Creation", "Study", "Personal"]) {
    await expect(
      guide.getByRole("button", { name: new RegExp("^" + name) }),
    ).toBeVisible();
  }
  await guide.locator("summary").focus();
  await page.keyboard.press("Space");
  await expect(guide.getByText(/two modifiers/)).toBeVisible();
  await guide.getByRole("button", { name: /^Study/ }).focus();
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog");
  const name = dialog.getByLabel("Name", { exact: true });
  await expect(name).toHaveValue("Study");
  await expect(dialog.getByRole("button", { name: "Book" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(page.locator("article")).toHaveCount(0);
  await name.fill("Revision desk");
  await dialog.getByRole("button", { name: "Create workspace" }).click();
  await expect(button("Revision desk")).toBeVisible();
  await page.reload();
  await expect(button("Revision desk")).toBeVisible();
  await expect(guide).toHaveCount(0);
});

test("native guide waits for explicit capture and permission requests", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1200, height: 860 });
  await page.addInitScript(() => {
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        invoke: async (cmd: string) => {
          if (cmd === "health")
            return [
              "macOS",
              false,
              {
                items: [],
                prefs: { theme: "System", view: "Grid", sort: "Modified" },
              },
            ];
          if (cmd === "access_connect")
            return {
              config: { keys: {}, tray: false },
              failed: [],
              tray_available: true,
            };
          if (cmd === "begin_capture") {
            document.title += " scan";
            return [
              "fixture",
              { access: "Limited", issues: [], displays: [], apps: [] },
            ];
          }
          if (cmd === "request_accessibility") document.title += " prompt";
          if (cmd === "cancel_capture") document.title += " cancel";
        },
      },
    });
  });
  await page.goto("/");
  const guide = page.getByRole("region", { name: "Getting started" });
  await expect(guide).toBeVisible();
  if (process.env.WELCOME_SCREENSHOT) {
    for (const colorScheme of ["light", "dark"] as const) {
      await page.emulateMedia({ colorScheme });
      await page.screenshot({
        path: "docs/screenshots/phase12/welcome-" + colorScheme + ".png",
        animations: "disabled",
      });
    }
  }
  await guide.locator("summary").click();
  await expect(guide.getByText(/On macOS/)).toBeVisible();
  await expect(page).not.toHaveTitle(/scan|prompt/);
  await guide.getByRole("button", { name: "Capture a layout" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByText("Limited access")).toBeVisible();
  await expect(page).toHaveTitle(/ scan$/);
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(page).toHaveTitle(/ scan cancel$/);
});
