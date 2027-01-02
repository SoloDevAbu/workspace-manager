import { expect, test, type Page } from "@playwright/test";
async function setup(page: Page, recovery = false) {
  await page.setViewportSize({ width: 1100, height: 820 });
  await page.addInitScript((hold) => {
    const name = "Development";
    const id = "code";
    const target = "https://example.invalid/guide";
    const items = [
      {
        name,
        id,
        icon: "Code",
        color: "Teal",
        favorite: true,
        created: 1780142400000,
        modified: 1780142400000,
        resources: 1,
        description: "Project notes and editor",
      },
    ];
    const layout = {
      os: "macOS",
      displays: [
        {
          primary: true,
          bounds: { x: 0, y: 0, width: 1440, height: 900 },
          scale: 2,
          work: null,
        },
      ],
      apps: [
        {
          id: "app",
          name: "Editor",
          windows: ["a", "b"].map((id, i) => ({
            id,
            state: "Normal",
            bounds: { x: i * 720, y: 25, width: 720, height: 850 },
          })),
        },
      ],
    };
    const rows = ["Before refactor", null, "Initial setup"].map((label, i) => ({
      id: String(i),
      label,
      stamp: 1809334800000 - i * 86400000,
      apps: 1,
      windows: 2,
      resources: 1,
      bytes: 1100,
    }));
    const info = {
      options: {
        count: 30,
        days: 90,
        mib: 128,
        minutes: 15,
        recovery: true,
        backups: false,
        copies: 7,
      },
      folder: null,
      history: 270000,
      backups: 0,
      checkpoints: 500,
      hold,
      session: hold
        ? { active: id, pending: "saved", stamp: 1809334800000 }
        : {},
    };
    let send: (event: string) => void;
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        invoke: async (
          cmd: string,
          {
            events,
            action,
          }: {
            events: { onmessage: (a: string) => void };
            action: {
              kind: string;
              selection: string[];
              label: string;
              choices: { decision: string }[];
            };
          },
        ) => {
          if (cmd === "health")
            return [
              hold ? "macOS" : "Windows",
              false,
              { items, prefs: { theme: "Light", sort: "Name", view: "Grid" } },
            ];
          if (cmd === "access_connect") {
            send = events.onmessage;
            window.addEventListener("due", () => send("offer:race:code:1"));
            return {
              recovery: hold,
              config: { keys: {} },
              session: {},
              failed: [],
              tray_available: true,
            };
          }
          if (cmd === "automation") {
            document.title = "Blocked";
            return;
          }
          if (cmd === "restore_layout") {
            document.title += " review";
            return {
              review: true,
              rows: ["Check project"],
              confirm: "consent",
              failed: 0,
            };
          }
          if (cmd === "protect") {
            const r = { kind: "Website", target };
            switch (action.kind) {
              case "Overview":
                return info;
              case "Point":
                return [
                  { ...rows[0], id: "extra", label: action.label },
                  ...rows,
                ];
              case "History":
                return rows;
              case "Preview":
                return {
                  layout,
                  resources: [r],
                  data: items[0],
                  current: "version",
                };
              case "Checkpoint":
                return layout;
              case "Recover":
                document.title = "Selected " + action.selection.join();
                return { ...items[0], id: "new" };
              case "Export":
                document.title = "Export";
                return;
              case "Open":
                return {
                  token: "t",
                  summary: {
                    os: "macOS",
                    full: true,
                    items: [
                      {
                        name,
                        resources: 1,
                        windows: 2,
                        rules: 1,
                        conflict: id,
                        existing: name,
                        incompatible: true,
                      },
                    ],
                  },
                };
              case "Inspect":
                return [r];
              case "Import":
                throw "Rejected " + action.choices[0].decision;
              case "Cancel":
                return;
              case "Revert":
                throw "Configuration changed. Reopen the preview.";
            }
          }
          throw Error(cmd);
        },
      },
    });
  }, recovery);
  await page.goto("/");
}
test("version preview, stale confirmation, export and import decisions", async ({
  page,
}) => {
  await setup(page);
  const click = (name: string) =>
    page.getByRole("button", { name, exact: true }).first().click();
  await click("Actions for Development");
  await page.getByText("Details", { exact: true }).click();
  await click("History & export");
  await page.getByLabel("Restore point name").fill("Design review");
  await click("Save point");
  await expect(page.getByText("Design review")).toBeVisible();
  if (process.env.PROTECTION_SCREENSHOT)
    await page.screenshot({ path: "docs/screenshots/phase12/history.png" });
  await page.getByLabel("Search history").fill("refactor");
  await expect(page.getByText("Design review")).toHaveCount(0);
  await click("Preview");
  await expect(page.getByText(/Window 2/)).toBeVisible();
  await click("Restore version");
  await expect(
    page.getByRole("button", { name: "Cancel", exact: true }),
  ).toBeFocused();
  await click("Confirm");
  await expect(page.getByRole("alert")).toContainText("Configuration changed");
  await click("Back to history");
  await click("Backups");
  await click("Export selected");
  await expect(page).toHaveTitle("Export");
  await click("Open backup…");
  await expect(page.getByText(/Rules import disabled/)).toBeVisible();
  await expect(page.getByText(/example.invalid/)).toHaveCount(0);
  await click("Review resources");
  await expect(page.getByText(/example.invalid/)).toBeVisible();
  await page.getByLabel("Action for Development").selectOption("Replace");
  if (process.env.PROTECTION_SCREENSHOT)
    await page.screenshot({ path: "docs/screenshots/phase12/backup.png" });
  await click("Import selected");
  await click("Confirm");
  await expect(page.getByRole("alert")).toContainText("Rejected Replace");
});
test("recovery blocks automation, confirms selection and keeps consent", async ({
  page,
}) => {
  await setup(page, true);
  const click = (name: string) =>
    page.getByRole("button", { name }).first().click();
  await expect(page.getByText("Interrupted session")).toBeVisible();
  await page.evaluate(() => window.dispatchEvent(new Event("due")));
  await expect(page).toHaveTitle("Blocked");
  await click("Preview checkpoint");
  await page.getByRole("checkbox", { name: /Window 2/ }).check();
  await expect(
    page.getByRole("checkbox", { name: "Editor", exact: true }),
  ).toBeChecked({ indeterminate: true });
  await page.getByLabel("Recovered workspace name").fill("Recovered desk");
  if (process.env.PROTECTION_SCREENSHOT)
    await page.screenshot({ path: "docs/screenshots/phase12/recovery.png" });
  await click("Save & restore selected");
  await expect(page).toHaveTitle("Blocked");
  await click("Confirm");
  await expect(page).toHaveTitle("Selected b review");
  await expect(page.getByText("Review launch sequence")).toBeVisible();
});
