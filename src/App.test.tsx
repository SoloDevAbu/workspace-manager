import { afterEach, expect, test, vi } from "vitest";
import { cleanup, render, screen, fireEvent } from "@testing-library/react";
import { App } from "./App";
import { health } from "./native";
vi.mock("./native", () => ({ health: vi.fn() }));
afterEach(cleanup);
test("reports native readiness and navigates", async () => {
  vi.mocked(health).mockResolvedValueOnce("Ready · Windows");
  render(<App />);
  await screen.findByText("Ready · Windows");
  fireEvent.click(screen.getByText("Settings"));
  expect(screen.getByText("Appearance")).toBeTruthy();
  fireEvent.click(screen.getByText("Workspaces"));
  expect(screen.getByText("No workspaces yet")).toBeTruthy();
});
test("handles IPC failure without leaking errors", async () => {
  vi.mocked(health).mockRejectedValueOnce(new Error("private path"));
  render(<App />);
  await screen.findByText("Local storage unavailable");
  expect(document.body.textContent).not.toContain("private path");
});
