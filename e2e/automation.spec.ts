import { expect, test } from "@playwright/test";
import type { RuleAction, Rule } from "../src/native";

test("local schedules, event rules, blocked requests and launch consent", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1120, height: 820 });
  await page.addInitScript(() => {
    const items = ["Development", "Personal", "Desk"].map((name, i) => ({
      name,
      id: name,
      icon: "Code",
      color: "Teal",
      description: "",
      favorite: false,
      created: i,
      modified: i,
      resources: 1,
    }));
    let send: (s: string) => void;
    let paused = false;
    const rules: Rule[] = [];
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        invoke: async (
          cmd: string,
          arg: {
            events: { onmessage: (s: string) => void };
            action: RuleAction;
            run: string;
            allow?: string;
          },
        ) => {
          if (cmd === "health")
            return [
              "Windows",
              false,
              { items, prefs: { theme: "Light", view: "Grid", sort: "Name" } },
            ];
          if (cmd === "access_connect") {
            send = arg.events.onmessage;
            window.addEventListener("due", () => send("offer:ticket:Desk:1"));
            return { config: { keys: {} }, failed: [], session: {} };
          }
          if (cmd === "automation") {
            const a = arg.action;
            if (a.kind === "Pause") paused = !paused;
            if (a.kind === "Save") {
              const i = rules.findIndex((r) => r.id === a.id);
              const rule = {
                ...a,
                id: a.id ?? String(rules.length),
                next:
                  a.spec.trigger === "Weekly"
                    ? new Date("2027-05-03T" + a.spec.time + ":00").getTime() /
                      1000
                    : null,
                status: "",
                updated: 0,
              };
              if (i < 0) rules.push(rule);
              else rules[i] = rule;
            }
            if (a.kind === "Skip") {
              document.title = "Skipped";
              send("clear:" + a.ticket);
            }
            if (a.kind === "Test")
              send("offer:test:" + rules[+a.id].owner + ":0");
            if (a.kind === "Remove") rules.splice(+a.id, 1);
            return structuredClone({ rules, paused, login: false });
          }
          if (cmd === "scheduled_restore") {
            document.title = arg.run;
            return {
              review: true,
              confirm: "consent",
              rows: ["Sample project"],
              failed: 0,
            };
          }
          if (cmd === "restore_layout") {
            document.title = arg.allow ?? "invalid";
            return { review: false, rows: [], failed: 0 };
          }
          throw Error(cmd);
        },
      },
    });
  });
  await page.goto("/");
  const click = (name: string) =>
    page.getByRole("button", { name, exact: true }).first().click();
  await click("Automation");
  for (const [i, name] of ["Development", "Personal", "Desk"].entries()) {
    await click("Add rule");
    await page.getByRole("combobox", { name: "Workspace" }).selectOption(name);
    if (!i && process.env.AUTOMATION_SCREENSHOT)
      await page.screenshot({
        path: "docs/screenshots/phase12/automation-rule.png",
      });
    if (i === 1) {
      await page.getByLabel("Local time").fill("18:30");
      await page.getByLabel("Switch automatically").check();
    }
    if (i === 2)
      await page
        .getByRole("combobox", { name: "Trigger" })
        .selectOption("Connected");
    await click("Save rule");
    await expect(page.getByRole("dialog")).toHaveCount(0);
  }
  await expect(page.getByText(/Weekdays · 18:30 · Automatic/)).toBeVisible();
  if (process.env.AUTOMATION_SCREENSHOT)
    await page.screenshot({ path: "docs/screenshots/phase12/automation.png" });
  await click("Pause all");
  await expect(
    page.getByRole("button", { name: "Test" }).first(),
  ).toBeDisabled();
  await click("Resume");
  await click("Edit");
  await page.evaluate(() => window.dispatchEvent(new Event("due")));
  await expect(page).toHaveTitle("Skipped");
  await click("Cancel");
  await expect(
    page.getByRole("button", { name: "Edit", exact: true }).first(),
  ).toBeFocused();
  await click("Test");
  await click("Switch");
  await expect(page).toHaveTitle("test");
  await expect(page.getByText("Review launch sequence")).toBeVisible();
  await page.evaluate(() => window.dispatchEvent(new Event("due")));
  await expect(page).toHaveTitle("Skipped");
  await expect(page.getByText("Review launch sequence")).toBeVisible();
  await click("Open resources");
  await expect(page).toHaveTitle("consent");
  await page.evaluate(() => window.dispatchEvent(new Event("due")));
  await expect(page).toHaveTitle("ticket");
  await click("Done");
  await click("Edit");
  await click("Delete rule");
  await expect(page.getByText("Activation rules · 2")).toBeVisible();
});
