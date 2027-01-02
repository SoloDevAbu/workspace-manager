import { test, expect, type Page } from "@playwright/test";
const create = async (page: Page, name: string) => {
  await page.getByRole("button", { name: "Create workspace" }).first().click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Name", { exact: true }).fill(name);
  await dialog.getByRole("button", { name: "Create workspace" }).click();
};
test("offline browser lifecycle and saved preferences", async ({
  page,
  context,
}) => {
  await page.goto("/");
  await page.getByText("No workspaces yet").waitFor();
  await context.setOffline(true);
  await create(page, "Research");
  await create(page, " research ");
  await expect(page.getByRole("alert")).toHaveText("Name already in use");
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Name", { exact: true }).fill("Studio");
  const description = dialog.getByLabel(/Description/);
  await description.fill("x".repeat(501));
  await dialog.getByRole("button", { name: "Create workspace" }).click();
  await expect(description).toBeFocused();
  await expect(description).toHaveAccessibleDescription(/500 characters/);
  await expect(dialog.getByLabel("Name", { exact: true })).toHaveAttribute(
    "aria-invalid",
    "false",
  );
  await description.fill("Audio production");
  await dialog.getByRole("button", { name: "Music" }).click();
  await dialog.getByRole("button", { name: "Teal" }).click();
  await dialog.getByRole("button", { name: "Create workspace" }).click();
  const button = (name: string) =>
    page.getByRole("button", { name, exact: true });
  await button("Studio").click();
  await expect(dialog).toContainText("Audio production");
  await page.keyboard.press("Escape");
  await expect(button("Studio")).toBeFocused();
  const trigger = button("Actions for Studio");
  await trigger.click();
  await expect(trigger).toHaveAttribute("aria-expanded", "true");
  await trigger.click();
  await expect(trigger).toHaveAttribute("aria-expanded", "false");
  await trigger.click();
  await button("Edit").click();
  await expect(dialog.getByLabel("Name", { exact: true })).toBeFocused();
  await expect(dialog.getByRole("button", { name: "Teal" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await dialog.getByLabel("Name", { exact: true }).fill("Music");
  await button("Save changes").click();
  await button("Music").click({ button: "right" });
  await button("Duplicate").click();
  await button("Favorite Music").click();
  await button("Favorites").click();
  await expect(page.getByRole("article")).toHaveCount(1);
  await button("Favorite Music").click();
  await expect(page.getByText("No favorites yet")).toBeVisible();
  await button("All Workspaces").click();
  await page.getByRole("searchbox").fill("audio");
  await expect(page.getByRole("article")).toHaveCount(2);
  await page.getByRole("searchbox").fill("xyz");
  await button("Clear search").click();
  await expect(page.getByRole("searchbox")).toBeFocused();
  await page.getByLabel("Sort by").selectOption("Name");
  await expect(page.getByRole("article").first()).toContainText("Music");
  await button("List").click();
  await button("Actions for Music").click();
  await button("Delete").click();
  await button("Cancel").click();
  await button("Actions for Music").click();
  await button("Delete").click();
  await dialog.getByRole("button", { name: "Delete" }).click();
  await expect(button("Music (copy)")).toBeVisible();
  await button("Settings").click();
  await button("Dark").click();
  await context.setOffline(false);
  await page.reload();
  await expect(page.locator("html")).toHaveCSS("color-scheme", "dark");
  await expect(button("List")).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByLabel("Sort by")).toHaveValue("Name");
  await expect(page.getByRole("article")).toHaveCount(2);
  await expect(button("Music")).toHaveCount(0);
});

test("keyboard and narrow layouts", async ({ page }) => {
  await page.setViewportSize({ width: 400, height: 540 });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await page.getByRole("button", { name: "Create workspace" }).first().focus();
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByLabel("Name", { exact: true })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("alert")).toBeVisible();
  await page.keyboard.type("Keyboard");
  await page.keyboard.press("Enter");
  const more = page.getByLabel("Actions for Keyboard");
  await more.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Details" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(more).toBeFocused();
  await expect(page.getByRole("article")).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(
    400,
  );
});

test("large library renders bounded pages and searches all records", async ({
  page,
}) => {
  await page.addInitScript(() => {
    const observer = new MutationObserver(() => {
      const count = document.querySelectorAll("article").length;
      if (count === 48 && !performance.getEntriesByName("cards").length)
        performance.mark("cards");
      if (count === 1 && performance.getEntriesByName("query").length) {
        performance.measure("filter", "query");
        observer.disconnect();
      }
    });
    observer.observe(document, { subtree: true, childList: true });
    document.addEventListener("input", () => performance.mark("query"), {
      capture: true,
      once: true,
    });
    const items = Array.from({ length: 1000 }, (_, i) => ({
      id: String(i),
      name: "Project " + i,
      description: "",
      color: "Blue",
      icon: "Folder",
      favorite: false,
      created: i,
      modified: i,
    }));
    localStorage.setItem(
      "workspace-preview-v1",
      JSON.stringify({
        items,
        prefs: { theme: "Light", view: "Grid", sort: "Name" },
      }),
    );
  });
  await page.goto("/");
  await expect(page.getByRole("article")).toHaveCount(48);
  await page.getByText(/Show more/).click();
  await expect(page.getByRole("article")).toHaveCount(96);
  await page.getByRole("searchbox").fill("Project 999");
  await expect(page.getByRole("article")).toHaveCount(1);
  await expect(page.getByRole("article")).toContainText("Project 999");
  console.log(
    "1000 records, navigation to 48 cards and input to filtered DOM (ms)",
    await page.evaluate(() => [
      performance.getEntriesByName("cards")[0].startTime,
      performance.getEntriesByName("filter")[0].duration,
    ]),
  );
});
