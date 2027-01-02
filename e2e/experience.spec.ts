import { test, expect } from "@playwright/test";

for (const theme of ["Light", "Dark"]) {
  test(
    "Library " + theme + " navigation, previews and layout",
    async ({ page }) => {
      await page.setViewportSize({ width: 1216, height: 780 });
      await page.emulateMedia({ reducedMotion: "reduce" });
      await page.addInitScript((theme) => {
        const names = [
          "Development",
          "Design studio",
          "Research",
          "Team meetings",
          "Writing",
          "Sound editing",
        ];
        const layouts = [
          [
            [
              [7, 22, 103, 64],
              [116, 8, 117, 78],
            ],
            [
              [10, 25, 56, 58],
              [69, 25, 38, 58],
              [119, 11, 72, 72],
              [194, 11, 36, 43],
              [194, 57, 36, 26],
            ],
          ],
          [
            [[42, 5, 156, 90]],
            [
              [46, 9, 98, 82],
              [148, 9, 46, 45],
              [148, 58, 46, 33],
            ],
          ],
          [
            [
              [31, 9, 126, 78],
              [162, 2, 48, 85],
            ],
            [
              [35, 13, 57, 70],
              [96, 13, 57, 70],
              [165, 5, 42, 79],
            ],
          ],
          [[[44, 6, 152, 88]], [[48, 10, 144, 80]]],
          [
            [[42, 5, 156, 90]],
            [
              [46, 9, 71, 82],
              [121, 9, 73, 82],
            ],
          ],
          [
            [
              [12, 6, 101, 63],
              [119, 6, 108, 63],
            ],
            [
              [16, 10, 93, 55],
              [123, 10, 100, 32],
              [123, 45, 100, 20],
            ],
          ],
        ];
        const items = names.map((name, i) => ({
          id: String(i),
          name,
          description: [
            "Editor, terminal and docs",
            "Canvas and design review",
            "Reading and notes",
            "Calls and planning",
            "Drafts and feedback",
            "Mixing and playback",
          ][i],
          icon: ["Code", "Palette", "Book", "Briefcase", "Folder", "Music"][i],
          color: ["Blue", "Violet", "Teal", "Amber", "Slate", "Rose"][i],
          favorite: i < 2,
          created: 1780142400000,
          modified: 1780142400000 - i,
          layout: {
            id: String(i),
            apps: [4, 2, 3, 1, 2, 2][i],
            windows: layouts[i][1].length,
            captured: 1780142400000 - i,
          },
        }));
        Object.assign(window, {
          isTauri: true,
          __TAURI_INTERNALS__: {
            transformCallback: () => 1,
            invoke: async (command: string, arg: { keys: string[] }) => {
              if (command === "health")
                return [
                  "Windows",
                  false,
                  { prefs: { theme, sort: "Modified", view: "Grid" }, items },
                ];
              if (command === "access_connect")
                return {
                  config: { keys: { switch: "Ctrl+Alt+K" }, tray: true },
                  tray_available: true,
                  failed: [],
                  recent: ["0", "2"],
                  session: {
                    active: "0",
                    previous: "2",
                    partial: false,
                    undo: true,
                  },
                };
              if (command === "layout_previews") {
                performance.mark("batch");
                return arg.keys.map((i) => layouts[Number(i)]);
              }
              if (command === "load_layout") performance.mark("full");
              if (command === "load_layout")
                throw Error("Full snapshot requested from dashboard");
            },
          },
        });
      }, theme);
      await page.goto("/");
      const button = (name: string) =>
        page.getByRole("button", { name, exact: true });
      const shot = async (name: string) => {
        if (process.env.LIBRARY_SHOTS)
          await page.screenshot({
            path:
              "docs/screenshots/phase12/" +
              process.env.LIBRARY_SHOTS +
              "-" +
              name +
              "-" +
              theme +
              ".png",
          });
      };
      await expect(page.locator("article").first()).toContainText("Active");
      await page.evaluate(() => document.fonts.ready);
      const before = process.env.LIBRARY_SHOTS === "before";
      if (!before)
        await expect(
          page.locator("article .preview rect").first(),
        ).toBeVisible();
      await shot("grid");
      await button("List").click();
      await expect(page.locator(".List")).toBeVisible();
      await shot("list");
      if (before) return;
      await expect(page.locator("article .preview")).toHaveCount(0);
      const calls = (name: string) =>
        page.evaluate(
          (name) => performance.getEntriesByName(name).length,
          name,
        );
      expect(await calls("batch")).toBe(1);
      expect(await calls("full")).toBe(0);
      await button("Recent").click();
      await expect(page.locator("article")).toHaveCount(2);
      await page.keyboard.press("Control+f");
      await expect(page.getByRole("searchbox")).toBeFocused();
      await page.getByRole("searchbox").fill("Research");
      await expect(page.locator("article")).toHaveCount(1);
      await button("Actions for Research").click();
      await page.keyboard.press("End");
      await expect(button("Delete")).toBeFocused();
      await page.keyboard.press("Home");
      await expect(button("Update layout")).toBeFocused();
      await page.keyboard.press("Escape");
      await expect(button("Actions for Research")).toBeFocused();
      await button("All Workspaces").click();
      await button("Grid").click();
      for (const width of [400, 641, 768, 821, 1040, 1920]) {
        await page.setViewportSize({ width, height: 750 });
        await expect(page.locator(".Grid article")).toHaveCount(6);
        const boxes = await page
          .locator("article")
          .evaluateAll((rows) =>
            rows.map((row) => row.getBoundingClientRect()),
          );
        expect(
          boxes.every((b) => b.left >= 0 && b.right <= width && b.width >= 220),
        ).toBeTruthy();
        expect(
          await page
            .locator("main")
            .evaluate((e) => e.scrollWidth - e.clientWidth),
        ).toBe(0);
        if (width === 400) {
          const top = await page.locator("aside").boundingBox();
          expect(top!.height).toBeLessThan(100);
          const row = await page
            .locator("main > header button")
            .evaluateAll((nodes) =>
              nodes.map((n) => n.getBoundingClientRect().y),
            );
          expect(row).toHaveLength(2);
          expect(Math.abs(row[0] - row[1])).toBeLessThan(4);
          await shot("narrow");
        }
        if (width === 1040) {
          // The footer action must not reserve space in the name column.
          const clipped = await page
            .locator(".Grid .title")
            .evaluateAll((nodes) =>
              nodes
                .filter((n) => n.scrollWidth > n.clientWidth + 1)
                .map((n) => n.textContent),
            );
          expect(clipped).toEqual([]);
          expect(boxes[0].top).toEqual(boxes[1].top);
          expect(boxes[0].width).toBeCloseTo(boxes[1].width, 0);
        }
      }
      await expect(
        page.locator("article").first().locator(".preview rect"),
      ).toHaveCount(7);
      expect(await calls("batch")).toBe(1);
      expect(await calls("full")).toBe(0);
      await page
        .getByRole("button", { name: "Development", exact: true })
        .evaluate((node) => (node.textContent = "Development".repeat(6)));
      const title = page.locator(".title").first();
      expect(
        await title.evaluate(
          (node) =>
            node.scrollWidth > node.clientWidth &&
            getComputedStyle(node).textOverflow === "ellipsis",
        ),
      ).toBe(true);
    },
  );
}
