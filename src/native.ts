import type { Report } from "./detection";
import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import {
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
    if (error) throw Error(error.message);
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
    return {
      ...preview(),
      status: "Browser preview",
      smoke: false,
      probe: false,
    };
  const [platform, smoke, state, probe] =
    await invoke<[string, boolean, Dashboard, boolean]>("health");
  if (smoke) ready = performance.now();
  return { ...state, status: "Ready · " + platform, smoke, probe };
}

export async function smoke(state: Dashboard & { status: string }) {
  const render = Math.round((performance.now() - ready) * 1000);
  return (await import("./smoke")).smoke(
    state,
    () => void invoke("smoke_complete", { render }),
  );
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

export type SwitchView = {
  active: string | null;
  previous: string | null;
  partial: boolean;
  undo: boolean;
};
export type Policy = {
  mode: "Leave" | "Previous" | "Others";
  keep: boolean;
  repeat: boolean;
};
export type Outcome = {
  activated?: boolean;
  session?: SwitchView;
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
  run: string = crypto.randomUUID(),
  mapping?: Mapping,
  workspace?: string,
  undo = false,
) =>
  invoke<Outcome>("restore_layout", {
    undo,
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

export type Access = {
  recent?: string[];
  recovery?: boolean;
  session?: SwitchView;
  config: {
    keys: Record<string, string>;
    tray: boolean;
    switching?: {
      global: Policy;
      overrides: Record<string, Policy>;
      exclude: string;
    };
  };
  failed: string[];
  tray_available: boolean;
};
export type Entry = Pick<
  Workspace,
  "name" | "icon" | "color" | "id" | "favorite"
> & { ready: boolean };
export type Catalog = {
  session?: SwitchView;
  probe?: boolean;
  items: Entry[];
  theme: string;
  recent: string[];
  keys: Record<string, string>;
};
export async function connect(handle: (action: string) => void) {
  const events = new Channel<string>(handle);
  return invoke<Access>("access_connect", { events });
}
export const saveAccess = (config: Access["config"] | null) =>
  invoke<Access>("access_save", { config });
export const recording = (active: boolean) =>
  invoke<void>("recording", { active });
export const quickList = (receive: (data: Catalog) => void) =>
  invoke<Catalog>("quick_list", { events: new Channel<Catalog>(receive) });
export const quickAction = (action: string) =>
  invoke<void>("quick_action", { action });

export type LayoutEdit = import("./detection").Rect & {
  id: string;
  display: string;
};
export const editLayout = (
  id: string,
  key: string,
  edits: LayoutEdit[],
  name: string | null = null,
) => invoke<Workspace>("edit_layout", { id, key, edits, name });
export const layoutDraft = (active: boolean) =>
  invoke<void>("layout_draft", { active });

export type Spec = {
  trigger:
    | "Daily"
    | "Weekly"
    | "Once"
    | "Connected"
    | "Disconnected"
    | "Startup"
    | "Login"
    | "Wake"
    | "Layout";
  automatic: boolean;
  enabled: boolean;
  time: string;
  date: string;
  days: number;
  catchup: boolean;
};
export type Rule = {
  id: string;
  owner: string;
  spec: Spec;
  next: number | null;
  status: string;
  updated: number;
};
export type RuleAction =
  | { kind: "List" | "Pause" }
  | { kind: "Save"; id?: string; owner: string; spec: Spec }
  | { kind: "Test" | "Remove"; id: string }
  | { kind: "Login"; value: boolean }
  | { kind: "Skip"; ticket: string };
export const automation = (action: RuleAction) =>
  invoke<{ rules: Rule[]; paused: boolean; login: boolean }>("automation", {
    action,
  });
export const scheduledRestore = (run: string) =>
  invoke<Outcome>("scheduled_restore", { run });

export type Limits = {
  count: number;
  days: number;
  mib: number;
  copies: number;
  backups: boolean;
  recovery: boolean;
  minutes: number;
};
export type ProtectionInfo = {
  options: Limits;
  folder: string | null;
  history: number;
  backups: number;
  latest: number | null;
  checkpoints: number;
  session: {
    active: string | null;
    pending: string | null;
    stamp: number | null;
    live: number | null;
  };
  hold: boolean;
  error?: string;
};
export type Revision = {
  id: string;
  stamp: number;
  label: string | null;
  apps: number;
  windows: number;
  resources: number;
  bytes: number;
};
export type Previous = {
  layout: Layout | null;
  resources: Resource[];
  data: Workspace;
  current: string;
};
export type ArchivePreview = {
  token: string;
  summary: {
    os: string;
    full: boolean;
    items: {
      name: string;
      conflict: string | null;
      existing: string | null;
      apps: number;
      windows: number;
      resources: number;
      rules: number;
      incompatible: boolean;
    }[];
  };
};
export type Choice = {
  decision: "Copy" | "Replace" | "Skip";
  edits: Record<number, string | null>;
};
type Action = {
  Overview: [object, ProtectionInfo];
  Folder: [object, ProtectionInfo];
  Options: [{ value: Limits }, ProtectionInfo];
  Resolve: [{ discard: boolean }, ProtectionInfo];
  History: [{ id: string }, Revision[]];
  Point: [{ id: string; label: string }, Revision[]];
  Release: [{ id: string; key: string }, Revision[]];
  Preview: [{ id: string; key: string }, Previous];
  Revert: [
    { id: string; key: string; current: string; name?: string },
    Workspace,
  ];
  Checkpoint: [{ key: string }, Layout];
  Recover: [{ key: string; selection: string[]; name: string }, Workspace];
  Open: [object, ArchivePreview];
  Inspect: [{ token: string; index: number }, Resource[]];
  Export: [{ ids: string[] | null }, void];
  Import: [{ token: string; choices: Choice[]; settings: boolean }, number];
  Cancel: [{ token: string }, void];
};
export const protect = <K extends keyof Action>(
  kind: K,
  params: Action[K][0],
) => invoke<Action[K][1]>("protect", { action: { kind, ...params } });

type MiniRect = [number, number, number, number];
export type Drawing = [MiniRect[], MiniRect[]];
export const layoutPreviews = async (keys: string[]) =>
  isTauri() ? invoke<(Drawing | null)[]>("layout_previews", { keys }) : [];

export async function dismissGuide() {
  if (isTauri()) return invoke<void>("dismiss_guide");
  persist({ ...preview(), guided: true });
}
