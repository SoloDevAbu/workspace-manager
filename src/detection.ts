export type Rect = { x: number; y: number; width: number; height: number };
export type Display = {
  id: string | null;
  bounds: Rect;
  work: Rect | null;
  primary: boolean;
  scale: number | null;
};
export const states = [
  "Normal",
  "Minimized",
  "Maximized",
  "Fullscreen",
] as const;
export type DetectedWindow = {
  pid: number;
  title: string | null;
  bounds: Rect | null;
  state: (typeof states)[number] | null;
  visible: boolean | null;
  display: number | null;
  dpi: number | null;
};
export type Application = {
  name: string | null;
  identity: string | null;
  pids: number[];
  windows: DetectedWindow[];
};
export const problems = {
  Unavailable: "Some applications did not provide all details.",
  Timeout: "Some applications took too long to respond.",
  Displays: "Some display details are unavailable.",
  Changed: "The desktop changed during detection.",
};
export type Report = {
  apps: Application[];
  displays: Display[];
  access: "Standard" | "Accessibility" | "Limited";
  issues: (keyof typeof problems)[];
};

export function filterApps(apps: Application[], query: string, state: string) {
  const term = query.trim().toLowerCase();
  if (!term && !state) return apps;
  return apps.flatMap((app) => {
    const match = [app.name, app.identity, ...app.pids].some(
      (v) => v != null && String(v).toLowerCase().includes(term),
    );
    const windows = app.windows.filter(
      (w) =>
        (!state || (w.state ?? "Unknown") === state) &&
        (match || w.title?.toLowerCase().includes(term)),
    );
    return windows.length || (!state && match) ? [{ ...app, windows }] : [];
  });
}
