import { test, expect } from "@playwright/test";
import type { Resource } from "../src/native";
test("edit, relocate and review a development environment", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1200, height: 960 });
  await page.addInitScript(() => {
    const item = {
      name: "Web development",
      id: "dev",
      description: "",
      icon: "Code",
      favorite: true,
      color: "Teal",
      created: 1722400000000,
      modified: 1722500000000,
      resources: 4,
      layout: { id: "saved", apps: 1, windows: 2, captured: 1722500000000 },
    };
    let list: Resource[] = [
      [
        "Application",
        "Visual Studio Code",
        "/Applications/Visual Studio Code.app",
      ],
      ["Project", "Storefront", "/Projects/Storefront"],
      ["Terminal", "Development terminal", "/Projects/Storefront"],
      ["File", "Project notes", "/Projects/Old/notes.md"],
    ].map(([kind, name, target], i) => ({
      kind,
      name,
      target,
      enabled: true,
      directory: "",
      delay: i === 1 ? 2 : 0,
      skip: false,
      new_window: false,
      code: false,
    }));
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        invoke: async (
          c: string,
          a: {
            items: Resource[];
            key: string;
            workspace: string;
            allow: string;
          },
        ) => {
          switch (c) {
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
                  items: [item],
                  prefs: { theme: "Light", sort: "Modified", view: "Grid" },
                },
              ];
            case "load_layout":
              return {
                os: "macOS",
                units: "pt",
                displays: [],
                issues: [],
                apps: [],
              };
            case "get_resources":
              return [list, [3]];
            case "choose_resource":
              return "/Projects/Storefront/notes.md";
            case "save_resources":
              if (
                a.items.map((r) => r.kind).join() !==
                  "Application,Project,Terminal,Website,File" ||
                a.items[3].delay !== 3 ||
                a.items[4].target !== "/Projects/Storefront/notes.md" ||
                a.items.some((r) => "missing" in r) ||
                a.items[2].enabled
              )
                throw Error();
              list = a.items;
              return { ...item, resources: list.length };
            case "restore_layout":
              if (a.workspace !== "dev" || a.key !== "saved") throw Error();
              if (!a.allow)
                return {
                  review: true,
                  confirm: "once",
                  rows: list.filter((v) => v.enabled).map((v) => v.target),
                };
              if (a.allow === "once")
                return {
                  rows: ["Project notes · Open requested"],
                  restored: 2,
                  failed: 0,
                  launched: 1,
                };
          }
          throw Error();
        },
      },
    });
  });
  await page.goto("/");
  const click = (name: string | RegExp) =>
    page.getByRole("button", { name, exact: typeof name === "string" }).click();
  await click("Web development");
  const resources = page.getByRole("button", { name: "Resources · 4" });
  await resources.press("Enter");
  await expect(page.getByLabel("Add Resource")).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(resources).toBeFocused();
  await click("Resources · 4");
  await click(/Missing/);
  await click("Browse");
  await expect(page.getByLabel(/Text document/).last()).toHaveValue(
    "/Projects/Storefront/notes.md",
  );
  const add = page.getByLabel("Add Resource");
  await add.selectOption("Folder");
  await click("Remove");
  await add.selectOption("Website");
  await page
    .getByLabel("HTTP or HTTPS URL")
    .fill("https://developer.mozilla.org/");
  await page.getByLabel("Display name").fill("Developer documentation");
  await page.getByRole("spinbutton").fill("3");
  await page
    .getByRole("button", { name: "Move up Developer documentation" })
    .press("Enter");
  await expect(
    page.getByRole("button", { name: /4. Developer documentation/ }),
  ).toBeFocused();
  if (process.env.RESOURCE_SCREENSHOT)
    await page.screenshot({ path: "docs/screenshots/phase12/resources.png" });
  await click(/4. Developer documentation/);
  if (process.env.RESOURCE_SCREENSHOT)
    await page.screenshot({
      path: "docs/screenshots/phase12/resource-edit.png",
    });
  await page.getByLabel("Enable Development terminal").uncheck();
  await click("Save resources");
  await expect(page.getByText(/5 resources/)).toBeVisible();
  await click("Restore");
  await expect(page.getByText("Review launch sequence")).toBeVisible();
  await click("Open resources");
  await expect(page.getByText(/Project notes · Open requested/)).toBeVisible();
});
