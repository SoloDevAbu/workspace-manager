import { afterEach, test, expect, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { renderToStaticMarkup } from "react-dom/server";
import { invoke } from "@tauri-apps/api/core";
import { detectRunning } from "./native";
import { RunningApps, AppRow } from "./RunningApps";
import { filterApps, type Report } from "./detection";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));
const ipc = vi.mocked(invoke);
afterEach(() => {
  cleanup();
  ipc.mockReset();
});
function fixture(size: number): Report {
  return {
    issues: [],
    access: "Standard",
    displays: [],
    apps: Array.from({ length: size / 10 }, (_, i) => ({
      name: "Editor " + i,
      identity: "example.editor." + i,
      pids: [i + 1],
      windows: Array.from({ length: 10 }, (_, j) => ({
        pid: i + 1,
        title: j ? "Page " + j : null,
        bounds: null,
        dpi: null,
        display: null,
        state: j % 2 ? "Normal" : "Minimized",
        visible: null,
      })),
    })),
  };
}
test("coalesces overlapping scans and discards stale results on re-entry", async () => {
  let resolve!: (value: Report) => void;
  ipc
    .mockReturnValueOnce(
      new Promise<Report>((done) => {
        resolve = done;
      }),
    )
    .mockResolvedValueOnce(fixture(0));
  const first = render(<RunningApps status="Ready · Windows" />);
  const concurrent = detectRunning();
  expect(ipc).toHaveBeenCalledTimes(1);
  expect(screen.getByText("Refresh").hasAttribute("disabled")).toBe(true);
  first.unmount();
  render(<RunningApps status="Ready · Windows" />);
  expect(ipc).toHaveBeenCalledTimes(1);
  resolve(fixture(10));
  await concurrent;
  await screen.findByText(/No user applications/);
  expect(screen.queryByText("Editor 0")).toBeNull();
  expect(ipc).toHaveBeenCalledTimes(2);
});
test("limited, user-initiated request, failure and recheck", async () => {
  const denied = fixture(10);
  denied.access = "Limited";
  denied.issues = ["Timeout"];
  ipc
    .mockResolvedValueOnce(denied)
    .mockRejectedValueOnce(Error("private data"))
    .mockRejectedValueOnce(Error("private data"))
    .mockResolvedValueOnce(fixture(10));
  render(<RunningApps status="Ready · macOS" />);
  await screen.findByText("Limited access");
  expect(ipc).toHaveBeenCalledTimes(1);
  expect(screen.getByText(/Partial results/)).toBeTruthy();
  fireEvent.click(screen.getByText("Request Accessibility access"));
  await screen.findByText(/Could not request/);
  expect(ipc).toHaveBeenCalledWith("request_accessibility");
  fireEvent.click(screen.getByText("Refresh"));
  await screen.findByRole("alert");
  expect(document.body.textContent).not.toContain("private data");
  expect(screen.queryByText("Editor 0")).toBeNull();
  fireEvent.click(screen.getByText("Refresh"));
  await waitFor(() => expect(screen.getByText("Editor 0")).toBeTruthy());
  expect(screen.queryByText("Limited access")).toBeNull();
});

for (const size of [10, 50, 100, 500]) {
  test("filter and render " + size + " windows", () => {
    const { apps } = fixture(size);
    const start = performance.now();
    for (let i = 0; i < 100; i++) {
      const matches = filterApps(apps, "Page 1", "Normal");
      expect(matches).toHaveLength(size / 10);
      expect(matches[0].windows).toHaveLength(1);
    }
    const filterTime = performance.now() - start;
    const before = performance.now();
    const markup = renderToStaticMarkup(
      <>
        {apps.map((app) => (
          <AppRow app={app} key={app.name} expand />
        ))}
      </>,
    );
    const renderTime = performance.now() - before;
    expect(markup.match(/class="windowRow"/g)).toHaveLength(size);
    expect(markup).toContain("Title unavailable");
    console.log(
      size,
      "windows: 100 filters / expanded render ms",
      filterTime,
      renderTime,
    );
    expect(filterTime + renderTime).toBeLessThan(3000);
  });
}
