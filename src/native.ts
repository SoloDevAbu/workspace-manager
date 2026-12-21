import type { Report } from "./detection";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  blank,
  defaults,
  update,
  validate,
  type Change,
  type Dashboard,
  type Preferences,
  type Workspace,
} from "./model";

const key = "workspace-preview-v1";
function preview(): Dashboard {
  const stored = localStorage.getItem(key);
  return stored ? JSON.parse(stored) : { items: [], prefs: defaults };
}
function persist(snapshot: Dashboard) {
  localStorage.setItem(key, JSON.stringify(snapshot));
}
export async function changeWorkspace(
  change: Change,
): Promise<Workspace | null> {
  if (isTauri()) return invoke("change_workspace", { change });
  const state = preview();
  const now = Date.now();
  const source =
    change.kind === "create"
      ? undefined
      : state.items.find((w) => w.id === change.id);
  if (!source && change.kind !== "create") throw Error();
  let item: Workspace | null = null;
  if (change.kind === "create" || change.kind === "edit") {
    const error = validate(change.data, state.items, source?.id);
    if (error) throw Error(error);
    item = {
      ...change.data,
      name: change.data.name.trim(),
      description: change.data.description.trim(),
      id: source?.id ?? crypto.randomUUID(),
      created: source?.created ?? now,
      modified: now,
    };
  } else if (source && change.kind === "favorite")
    item = { ...source, favorite: change.value, modified: now };
  else if (source && change.kind === "duplicate") {
    let i = 1,
      name: string;
    do {
      const suffix = i === 1 ? " (copy)" : " (copy " + i + ")";
      name = [...source.name].slice(0, 80 - suffix.length).join("") + suffix;
      i++;
    } while (
      state.items.some((w) => w.name.toLowerCase() === name.toLowerCase())
    );
    item = {
      ...source,
      name,
      id: crypto.randomUUID(),
      created: now,
      modified: now,
    };
  }
  persist({ ...state, items: update(state.items, change, item) });
  return item;
}
export async function savePreferences(prefs: Preferences) {
  if (isTauri()) return invoke<void>("save_preferences", { prefs });
  persist({ ...preview(), prefs });
}
let ready = 0;
export async function health() {
  if (!isTauri())
    return { ...preview(), status: "Browser preview", smoke: false };
  const [platform, smoke, state] =
    await invoke<[string, boolean, Dashboard]>("health");
  if (smoke) ready = performance.now();
  return { ...state, status: "Ready · " + platform, smoke };
}

// Only requested by the debug executable in an isolated temporary directory.
export async function smoke(state: Dashboard & { status: string }) {
  const render = Math.round((performance.now() - ready) * 1000);
  const first = state.items[0];
  if (!first) {
    const a = await changeWorkspace({
      kind: "create",
      data: { ...blank, name: "Smoke" },
    });
    if (!a) return;
    const b = await changeWorkspace({ kind: "duplicate", id: a.id });
    if (!b || a.id === b.id) return;
    await changeWorkspace({ kind: "delete", id: b.id });
    await changeWorkspace({
      kind: "edit",
      id: a.id,
      data: { ...blank, name: "Reopened", icon: "Music" },
    });
    await changeWorkspace({ kind: "favorite", id: a.id, value: true });
    await savePreferences({ theme: "Dark", sort: "Name", view: "List" });
  } else if (
    state.items.length !== 1 ||
    first.name !== "Reopened" ||
    !first.favorite ||
    first.icon !== "Music" ||
    state.prefs.theme !== "Dark" ||
    state.prefs.view !== "List" ||
    state.prefs.sort !== "Name"
  )
    return;
  if (first && ["Ready · Windows", "Ready · macOS"].includes(state.status)) {
    if (first.layout) {
      const layout = await loadLayout(first.layout.id);
      if (
        layout.apps.length !== 1 ||
        layout.apps[0]?.windows.length !== 1 ||
        !layout.apps[0].windows[0]?.bounds
      )
        return;
      const copy = await changeWorkspace({ kind: "duplicate", id: first.id });
      if (
        !copy?.layout ||
        copy.layout.id === first.layout.id ||
        copy.layout.windows !== 1
      )
        return;
      await clearLayout(copy.id, copy.layout.id);
      await changeWorkspace({ kind: "delete", id: copy.id });
      if (!(await loadLayout(first.layout.id)).apps.length) return;
      if (layout.access !== "Limited") {
        const preview = layout.mapping;
        if (!preview?.routes.length) return;
        const owner = first.resources ? first.id : undefined;
        let result = await restoreLayout(
          first.layout.id,
          undefined,
          undefined,
          {
            revision: preview.revision,
            choices: preview.routes.map((r) => r.to),
          },
          owner,
        );
        if (owner && !result.review) return;
        if (result.confirm)
          result = await restoreLayout(
            first.layout.id,
            result.confirm,
            undefined,
            undefined,
            owner,
          );
        if (!result.failed) await restoreLayout(first.layout.id);
      }
    } else {
      let item = first;
      // Debug smoke only. Rust limits the report and launch target to the fixture.
      for (let cycle = 0; cycle < 12; cycle++) {
        const [token, report] = await beginCapture();
        if (report.apps.length !== 1 || report.apps[0]?.windows.length !== 2)
          return;
        const index = report.apps[0].windows.findIndex(
          (w) => w.title === "Detection fixture",
        );
        item = await saveCapture(
          token,
          [{ app: 0, windows: [Math.max(0, index)] }],
          item,
        );
        if (!item.layout) return;
        if (report.access === "Limited") break;
        const check = await restoreLayout(item.layout.id);
        if (check.failed || check.restored !== 1 || check.launched) return;
      }
    }
  }
  document.querySelector<HTMLButtonElement>("#settings")?.click();
  requestAnimationFrame(() => {
    if (
      document.querySelector("h1")?.textContent === "Settings" &&
      document.querySelector("[role=status]")?.textContent?.includes("Ready")
    )
      void invoke("smoke_complete", { render });
  });
}

// Share simultaneous requests. When the page that started a scan has gone
// away, wait for its worker to finish, discard the result and take a fresh scan.
let pending: { task: Promise<Report>; owner?: AbortSignal } | undefined;
export async function detectRunning(owner?: AbortSignal): Promise<Report> {
  if (!isTauri()) throw Error("Native detection unavailable");
  if (pending?.owner?.aborted) await pending.task.catch(() => undefined);
  if (owner?.aborted) throw Error("Scan cancelled");
  pending ??= {
    owner,
    task: invoke<Report>("detect_running").finally(() => {
      pending = undefined;
    }),
  };
  return pending.task;
}
export function requestAccessibility() {
  return invoke<void>("request_accessibility");
}

export type Mapping = { revision: string; choices: (number | null)[] };
export type Layout = Pick<Report, "issues" | "access"> & {
  mapping?: {
    revision: string;
    current: Report["displays"];
    routes: { to: number; reason: string }[];
  };
  os: string;
  units: string;
  displays: (Omit<Report["displays"][number], "id"> & { id: string })[];
  apps: {
    name: string | null;
    identity: string | null;
    kind: string;
    id: string;
    windows: (Omit<
      import("./detection").DetectedWindow,
      "title" | "pid" | "display"
    > & { id: string; display: string | null; instance: string })[];
  }[];
};
export const beginCapture = () => invoke<[string, Report]>("begin_capture");
export const cancelCapture = (token: string) =>
  invoke<void>("cancel_capture", { token });
export const saveCapture = (
  token: string,
  selection: { app: number; windows: number[] }[],
  destination: Workspace | string,
) =>
  invoke<Workspace>("save_capture", {
    token,
    selection,
    target:
      typeof destination === "string"
        ? { new: destination }
        : {
            existing: {
              id: destination.id,
              replace: destination.layout?.id ?? null,
            },
          },
  });
export const loadLayout = (key: string) =>
  invoke<Layout>("load_layout", { key });
export const clearLayout = (id: string, key: string) =>
  invoke<Workspace>("clear_layout", { id, key });

export type Outcome = {
  review?: boolean;
  rows: string[];
  failed: number;
  restored: number;
  launched: number;
  confirm: string | null;
};
export const restoreLayout = (
  key: string | null,
  allow?: string,
  run = crypto.randomUUID(),
  mapping?: Mapping,
  workspace?: string,
) =>
  invoke<Outcome>("restore_layout", {
    key,
    allow: allow ?? null,
    run,
    mapping: mapping ?? null,
    workspace: workspace ?? null,
  });
export const cancelRestore = (run: string) =>
  invoke<void>("cancel_restore", { run });
export const nativeDesktop = isTauri;

export type Resource = {
  kind: string;
  target: string;
  directory: string;
  name: string;
  enabled: boolean;
  delay: number;
  skip: boolean;
  code: boolean;
  new_window: boolean;
};
export const getResources = (id: string) =>
  invoke<[Resource[], number[]]>("get_resources", { id });
export const saveResources = (id: string, items: Resource[]) =>
  invoke<Workspace>("save_resources", { id, items });
export const chooseResource = (kind: string) =>
  invoke<string | null>("choose_resource", { kind });
