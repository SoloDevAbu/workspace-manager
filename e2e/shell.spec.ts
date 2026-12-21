import { test, expect } from "@playwright/test";
for (const width of [400, 1040]) {
  test("navigation and theme at " + width, async ({ page }) => {
    await page.setViewportSize({ width, height: 700 });
    await page.goto("/");
    await expect(page.getByRole("status")).toHaveText("Browser preview");
    await page.getByRole("button", { name: "Settings" }).click();
    for (const name of ["Dark", "Light"]) {
      await page.getByRole("button", { name }).click();
      await expect(page.locator("html")).toHaveCSS(
        "color-scheme",
        name.toLowerCase(),
      );
    }
    await page.getByRole("button", { name: "All Workspaces" }).click();
    await expect(page.getByText("No workspaces yet")).toBeVisible();
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
    ).toBe(width);
  });
}
