import { expect, test } from "@playwright/test";
import type { Access } from "../src/native";

test("previous follows restore, undo is separate and switching preferences are scoped", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1160, height: 830 });
  await page.addInitScript(() => {
    const access: Access = {
      tray_available: true,
      failed: [],
      session: {
        active: "Design",
        previous: "Writing",
        partial: false,
        undo: true,
      },
      config: {
        tray: true,
        keys: { undo: "Ctrl+Alt+U" },
        switching: {
          global: { mode: "Leave", keep: false, repeat: false },
          overrides: {},
          exclude: "",
        },
      },
    };
    const items = ["Design", "Writing", "Development"].map((name, i) => ({
      id: name,
      name,
      icon: ["Palette", "Book", "Code"][i],
      color: ["Violet", "Blue", "Teal"][i],
      favorite: i === 0,
      created: 1780142400000,
      modified: 1780142400000,
      description: [
        "Mockups and review",
        "Research notes",
        "Project and reference",
      ][i],
      layout: { id: name, apps: 2, windows: 3, captured: 1780142400000 },
      resources: 0,
    }));
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        invoke: async (
          cmd: string,
          arg: {
            config: Access["config"];
            events: { onmessage: (id: string) => void };
            key: string | null;
            undo: boolean;
            workspace: string | null;
          },
        ) => {
          if (cmd === "health")
            return [
              "Windows",
              false,
              { prefs: { theme: "Light", view: "Grid", sort: "Name" }, items },
            ];
          if (cmd === "access_connect") {
            window.addEventListener("undo", () => arg.events.onmessage("undo"));
            return access;
          }
          if (cmd === "access_save") {
            access.config = arg.config;
            return access;
          }
          if (cmd === "restore_layout") {
            if (arg.undo ? arg.key || arg.workspace : arg.key !== "Writing")
              throw Error();
            document.title += arg.undo ? "U" : "P";
            return {
              restored: 1,
              failed: 0,
              launched: 0,
              rows: [],
              session: arg.undo
                ? access.session
                : {
                    active: "Writing",
                    previous: "Design",
                    undo: true,
                    partial: false,
                  },
            };
          }
        },
      },
    });
  });
  await page.goto("/");
  const previous = page.getByRole("button", {
    name: "Switch to Previous Workspace",
  });
  await expect(previous).toBeVisible();
  if (process.env.SWITCH_SCREENSHOT)
    await page.screenshot({ path: "docs/screenshots/phase12/switching.png" });
  await previous.click();
  await expect(page.getByText("Restore complete")).toBeVisible();
  const undo = () =>
    page.evaluate(() => window.dispatchEvent(new Event("undo")));
  await undo();
  await expect(page.getByText("Finish the current action first")).toBeVisible();
  await page.getByText("Done").click();
  await expect(
    page.locator("article").filter({ hasText: "Writing" }),
  ).toContainText("Active");
  await undo();
  await expect(page.getByText("Undo complete")).toBeVisible();
  await expect(page).toHaveTitle(/PU$/);
  await page.getByText("Done").click();
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  await page.getByLabel("Shortcut action").selectOption("previous");
  const mode = page.getByLabel("Minimize windows");
  await mode.selectOption("Previous");
  const scope = page.getByLabel("Switching rules for");
  await scope.selectOption("Design");
  await mode.selectOption("Others");
  await page.getByText("Keep shared apps").click();
  await scope.selectOption("");
  await expect(mode).toHaveValue("Previous");
  await expect(page.getByLabel("Keep shared apps")).not.toBeChecked();
  await scope.selectOption("Design");
  await expect(mode).toHaveValue("Others");
  await expect(page.getByLabel("Keep shared apps")).toBeChecked();
  await expect(page.getByText("Finish the current action first")).toBeHidden();
  if (process.env.SWITCH_SCREENSHOT)
    await page
      .locator("main")
      .screenshot({ path: "docs/screenshots/phase12/switch-rules.png" });
  await page.getByText("Use defaults").click();
  await expect(mode).toHaveValue("Previous");
});
test("palette offers both session actions", async ({ page }) => {
  await page.addInitScript(() =>
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        invoke: async (cmd: string, arg: { action: string }) => {
          if (cmd === "quick_list")
            return {
              items: [],
              recent: [],
              keys: {},
              session: { previous: "a", undo: true },
            };
          if (cmd === "quick_action") document.title = arg.action;
        },
      },
    }),
  );
  await page.goto("/quick.html");
  const input = page.getByRole("combobox");
  await input.fill("previous");
  await expect(page.getByRole("option")).toContainText("Previous");
  await input.fill("undo");
  await input.press("Enter");
  await expect(page).toHaveTitle("undo");
});
