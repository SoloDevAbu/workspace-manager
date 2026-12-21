import { expect, test } from "@playwright/test";

test("restore confirmation is explicit and single use, with retry and cancellation", async ({
  page,
}) => {
  await page.addInitScript(() => {
    let n = 0;
    let current = "";
    let cancel = () => {};
    const base = {
      name: "Design studio",
      description: "",
      favorite: false,
      id: "ws",
      created: 1722400000000,
      modified: 1722500000000,
      color: "Teal",
      icon: "Palette",
    };
    const summary = { restored: 1, launched: 0, failed: 1 };
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        invoke: (
          command: string,
          args: { run?: string; allow?: string | null; key?: string },
        ) => {
          switch (command) {
            case "health":
              return Promise.resolve([
                "Windows",
                false,
                {
                  prefs: { theme: "Light", sort: "Modified", view: "Grid" },
                  items: [
                    {
                      ...base,
                      layout: {
                        id: "layout",
                        apps: 2,
                        windows: 2,
                        captured: base.modified,
                      },
                    },
                    { ...base, name: "Research", id: "other" },
                  ],
                },
              ]);
            case "load_layout":
              return Promise.resolve({
                os: "Windows",
                units: "px",
                apps: [],
                displays: [],
                issues: [],
              });
            case "cancel_restore":
              if (args.run === current) cancel();
              return Promise.resolve();
            case "restore_layout": {
              n++;
              if (!args.run || args.run === current) throw Error();
              current = args.run;
              if (
                args.key !== "layout" ||
                args.allow !== (n === 3 ? "permit" : null)
              )
                throw Error();
              if (n <= 2)
                return Promise.resolve({
                  ...summary,
                  confirm: "permit",
                  rows: [
                    "Atlas.exe #1 · Already in place",
                    "Canvas.exe · Launch requires approval",
                  ],
                });
              if (n === 3)
                return Promise.resolve({
                  restored: 2,
                  launched: 1,
                  failed: 0,
                  rows: [
                    "Atlas.exe #1 · Already in place",
                    "Canvas.exe · Launched",
                    "Canvas.exe #1 · Restored",
                  ],
                });
              return new Promise((resolve) => {
                cancel = () =>
                  resolve({ ...summary, rows: ["Restore · Cancelled"] });
              });
            }
            default:
              throw Error();
          }
        },
      },
    });
  });
  await page.goto("/");
  const click = (name: string) =>
    page.getByRole("button", { name, exact: true }).last().click();
  await expect(
    page.getByRole("button", { name: "Restore", exact: true }),
  ).toHaveCount(1);
  await click("Restore");
  await expect(page.getByText("Restore incomplete")).toBeVisible();
  if (process.env.RESTORE_SCREENSHOT)
    await page.screenshot({ path: "docs/screenshots/restore.png" });
  await click("Done");
  await click("Restore");
  await click("Allow launch and retry");
  await expect(page.getByText("Restore complete")).toBeVisible();
  if (process.env.RESTORE_SCREENSHOT)
    await page.screenshot({ path: "docs/screenshots/restored.png" });
  await click("Done");
  await click("Design studio");
  await click("Restore");
  await expect(page.getByText("Restoring windows…")).toBeVisible();
  await click("Cancel");
  await expect(page.getByText(/Restore · Cancelled/)).toBeVisible();
  await click("Retry");
  await page.keyboard.press("Escape");
  await expect(page.getByText(/Restore · Cancelled/)).toBeVisible();
});
