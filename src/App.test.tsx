import { afterEach, expect, test, vi } from "vitest";
import { cleanup, render, screen, fireEvent } from "@testing-library/react";
import { App } from "./App";
import { health } from "./native";
vi.mock("./native", () => ({
  health: vi.fn(),
  connect: async () => ({
    config: { keys: {}, tray: false },
    failed: [],
    tray_available: true,
  }),
  savePreferences: vi.fn(),
}));
afterEach(cleanup);
test("reports native readiness and navigates", async () => {
  vi.mocked(health).mockResolvedValueOnce({
    status: "Ready · Windows",
    items: [],
    prefs: { theme: "System", sort: "Name", view: "Grid" },
    smoke: false,
    probe: false,
  });
  render(<App />);
  await screen.findByText("Ready · Windows");
  fireEvent.click(screen.getByText("Settings"));
  expect(screen.getByText("Appearance")).toBeTruthy();
  fireEvent.click(screen.getByText("All Workspaces"));
  expect(screen.getByText("No workspaces yet")).toBeTruthy();
});
test("handles IPC failure without leaking errors", async () => {
  vi.mocked(health).mockRejectedValueOnce(new Error("private path"));
  render(<App />);
  await screen.findByText("Local storage unavailable");
  expect(document.body.textContent).not.toContain("private path");
});
test("keeps last saved theme and reports rejected writes", async () => {
  const api = await import("./native");
  vi.mocked(api.health).mockResolvedValueOnce({
    status: "Ready · Windows",
    items: [],
    prefs: { theme: "Light", sort: "Modified", view: "List" },
    smoke: false,
    probe: false,
  });
  vi.mocked(api.savePreferences).mockRejectedValueOnce(new Error("sensitive"));
  render(<App />);
  await screen.findByText("Ready · Windows");
  fireEvent.click(screen.getByText("Settings"));
  fireEvent.click(screen.getByText("Dark"));
  await screen.findByText("Could not save preferences. Please try again.");
  expect(document.documentElement.dataset.theme).toBe("Light");
  expect(document.body.textContent).not.toContain("sensitive");
});
