import { expect, test } from "@playwright/test";
import type { Access } from "../src/native";

for (const size of [100, 1000]) {
  test(
    "Quick search, focus and activation with " + size + " workspaces",
    async ({ page }) => {
      await page.setViewportSize({ width: 560, height: 440 });
      await page.addInitScript((n) => {
        const names = [
          "Writing desk",
          "Design studio",
          "Development",
          "Research",
          "Team planning",
          "Music room",
        ];
        const items = Array.from({ length: n }, (_, i) => ({
          name: names[i] ?? "Workspace " + i,
          id: "w" + i,
          icon:
            ["Book", "Palette", "Code", "Folder", "Briefcase", "Music"][i] ??
            "Folder",
          color:
            ["Blue", "Violet", "Teal", "Amber", "Rose", "Slate"][i] ?? "Blue",
          favorite: i < 2,
          ready: true,
        }));
        const data = {
          items,
          keys: { w1: "Ctrl+Alt+D", w0: "Ctrl+Alt+Y" },
          recent: ["w2", "w3", "w4", "w5"],
          theme: "Light",
        };
        Object.assign(window, {
          isTauri: true,
          __TAURI_INTERNALS__: {
            transformCallback: () => 1,
            invoke: async (
              cmd: string,
              arg: {
                action: string;
                events: { onmessage: (value: typeof data) => void };
              },
            ) => {
              if (cmd === "quick_list") {
                window.addEventListener("reopen", () =>
                  arg.events.onmessage(structuredClone(data)),
                );
                return data;
              }
              if (cmd === "quick_action") document.title = arg.action;
            },
          },
        });
      }, size);
      await page.goto("/quick.html");
      const input = page.getByRole("combobox");
      await expect(input).toBeFocused();
      await expect(page.locator("footer")).toBeInViewport();
      await expect(page.getByRole("option").first()).toContainText(
        "Design studio",
      );
      if (process.env.QUICK_SCREENSHOT && size === 100)
        await page.screenshot({ path: "docs/screenshots/phase12/quick.png" });
      await input.fill("absent-workspace");
      await expect(
        page.getByText("No matching workspaces or commands"),
      ).toBeVisible();
      await expect(page.locator("footer")).toBeHidden();
      await input.fill("");
      await expect(page.locator("footer")).toBeVisible();
      const wrap = await page.evaluate(async () => {
        const start = performance.now();
        document
          .querySelector("input")!
          .dispatchEvent(
            new KeyboardEvent("keydown", { bubbles: true, key: "ArrowUp" }),
          );
        await Promise.resolve();
        const active = document.querySelector("[aria-selected=true]")!;
        const y = active.getBoundingClientRect().top;
        return [
          document.querySelectorAll('[role="option"]').length,
          performance.now() - start,
          y,
        ];
      });
      console.log(size, "wrap mounted options, ms", wrap.slice(0, 2));
      expect(wrap[0]).toBeLessThanOrEqual(25);
      await expect(page.locator("[aria-selected=true]")).toBeInViewport();
      await input.press("ArrowDown");
      await expect(page.locator("[aria-selected=true]")).toHaveId("w1");
      await input.press("ArrowDown");
      const list = page.getByRole("listbox");
      await list.evaluate((el) => {
        el.scrollTop = el.scrollHeight;
      });
      await expect(
        page.locator('[aria-posinset="' + (size * 2 + 4) + '"]'),
      ).toBeInViewport();
      await expect(page.locator("[aria-selected=true]")).toHaveId("w0");
      await input.press("Enter");
      await expect(page).toHaveTitle("w0");
      await page.evaluate(() => window.dispatchEvent(new Event("reopen")));
      await input.dispatchEvent("keydown", { key: "Escape", repeat: true });
      await expect(page).toHaveTitle("w0");
      await input.press("Escape");
      await expect(page).toHaveTitle("dismiss");
      const samples = await page.evaluate(async (n) => {
        const input = document.querySelector("input")!;
        const frames = () =>
          new Promise<void>((resolve) =>
            requestAnimationFrame(() => resolve()),
          );
        const results: number[] = [];
        for (let j = 0; j < 20; j++) {
          window.dispatchEvent(new Event("reopen"));
          await frames();
          const start = performance.now();
          Object.getOwnPropertyDescriptor(
            HTMLInputElement.prototype,
            "value",
          )!.set!.call(input, "restore " + (n - 1));
          input.dispatchEvent(new Event("input", { bubbles: true }));
          await Promise.resolve();
          results.push(performance.now() - start);
          if (
            document.querySelector("[aria-selected=true]")?.id !==
            "w" + (n - 1)
          )
            throw Error("Missing match");
        }
        return results.sort((a, b) => a - b);
      }, size);
      console.log(
        size,
        "workspaces, input to selection (ms) median",
        samples[10],
        "max",
        samples[19],
      );
      expect(samples[10]).toBeLessThan(100);
      await input.fill("edit design");
      await page.getByRole("option", { name: /Edit Design/ }).click();
      await expect(page).toHaveTitle("edit:w1");
      for (const name of [
        "Create workspace",
        "Open Running Apps",
        "Open Settings",
        "Capture current desktop",
      ]) {
        await input.fill(name);
        await expect(page.getByRole("option").first()).toContainText(name);
      }
    },
  );
}
test("Controls reassign, reject conflicts and forward restores through consent", async ({
  page,
}) => {
  await page.addInitScript(() => {
    const access: Access = {
      config: {
        keys: { switch: "Ctrl+Alt+Space", toggle: "Ctrl+Alt+W" },
        tray: false,
      },
      failed: [],
      tray_available: true,
    };
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        invoke: async (
          cmd: string,
          arg: {
            config: Access["config"];
            events: { onmessage: (a: string) => void };
            workspace: string;
            allow: string | null;
          },
        ) => {
          if (cmd === "health")
            return [
              "macOS",
              false,
              {
                prefs: { theme: "Light", sort: "Name", view: "Grid" },
                items: [
                  {
                    name: "Design studio",
                    description: "",
                    id: "studio",
                    created: 1,
                    modified: 1,
                    resources: 1,
                    color: "Teal",
                    icon: "Palette",
                    favorite: true,
                  },
                ],
              },
            ];
          if (cmd === "access_connect") {
            window.addEventListener("activate", () =>
              arg.events.onmessage("studio"),
            );
            return access;
          }
          if (cmd === "access_save") {
            access.config = arg.config ?? {
              keys: { capture: "Ctrl+Alt+C" },
              tray: access.config.tray,
            };
            return access;
          }
          if (cmd === "restore_layout") {
            if (arg.workspace !== "studio") throw Error();
            document.title += "!";
            return {
              review: !arg.allow,
              confirm: arg.allow ? null : "once",
              failed: 0,
              launched: arg.allow === "once" ? 1 : 0,
              restored: 0,
              rows: ["Design tools"],
            };
          }
        },
      },
    });
  });
  await page.goto("/");
  await expect(page.getByText("Quick switcher")).toBeVisible();
  await page.getByText("Settings", { exact: true }).click();
  const record = page.getByRole("button", { name: "Record" });
  await record.click();
  await page.keyboard.press("Control+Alt+w");
  await expect(page.getByRole("alert")).toContainText("already assigned");
  const select = page.getByLabel("Shortcut action");
  await select.selectOption("studio");
  await record.click();
  await page.keyboard.press("Control+Alt+d");
  await expect(select.locator("option:checked")).toContainText("Ctrl+Alt+D");
  await page.getByText("Keep running", { exact: false }).click();
  await expect(page.getByRole("checkbox")).toBeChecked();
  if (process.env.QUICK_SCREENSHOT)
    await page.screenshot({ path: "docs/screenshots/phase12/shortcuts.png" });
  await page.getByText("Remove", { exact: true }).click();
  await expect(select.locator("option:checked")).not.toContainText("Ctrl");
  await page.getByText("Reset shortcuts").click();
  await expect(select).toContainText("Ctrl+Alt+C");
  const activate = () =>
    page.evaluate(() => window.dispatchEvent(new Event("activate")));
  await activate();
  await expect(page.getByText("Review launch sequence")).toBeVisible();
  await activate();
  await expect(page).toHaveTitle("Workspace Manager!");
  await page.getByRole("button", { name: "Open resources" }).click();
  await expect(page.getByText(/1 app launched/)).toBeVisible();
  await expect(page).toHaveTitle("Workspace Manager!!");
});
