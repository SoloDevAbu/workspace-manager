export const icons = [
  "Folder",
  "Code",
  "Book",
  "Music",
  "Briefcase",
  "Palette",
] as const;
export const colors = [
  "Violet",
  "Blue",
  "Teal",
  "Amber",
  "Rose",
  "Slate",
] as const;
export const sorts = ["Modified", "Created", "Name"] as const;
export const views = ["Grid", "List"] as const;
export const themes = ["System", "Light", "Dark"] as const;
export type Preferences = {
  theme: (typeof themes)[number];
  view: (typeof views)[number];
  sort: (typeof sorts)[number];
};
export type Draft = {
  name: string;
  description: string;
  icon: (typeof icons)[number];
  color: (typeof colors)[number];
  favorite: boolean;
};
export type Workspace = Draft & {
  resources?: number;
  layout?: {
    id: string;
    apps: number;
    windows: number;
    captured: number;
  } | null;
  id: string;
  created: number;
  modified: number;
};
export type Dashboard = {
  items: Workspace[];
  prefs: Preferences;
  guided?: boolean;
};
export type Change =
  | { kind: "create"; data: Draft }
  | { kind: "edit"; id: string; data: Draft }
  | { kind: "favorite"; id: string; value: boolean }
  | { kind: "duplicate" | "delete"; id: string };
export const defaults: Preferences = {
  theme: "System",
  view: "Grid",
  sort: "Modified",
};
export const blank: Draft = {
  name: "",
  description: "",
  icon: "Folder",
  color: "Violet",
  favorite: false,
};

const collator = new Intl.Collator(undefined, {
  numeric: true,
  sensitivity: "base",
});
export function select(
  items: Workspace[],
  query: string,
  favorites: boolean,
  sort: Preferences["sort"],
) {
  const term = query.trim().toLowerCase();
  return items
    .filter(
      (w) =>
        (!favorites || w.favorite) &&
        (!term ||
          w.name.toLowerCase().includes(term) ||
          w.description.toLowerCase().includes(term)),
    )
    .sort(
      (a, b) =>
        (sort === "Modified"
          ? b.modified - a.modified
          : sort === "Created"
            ? b.created - a.created
            : 0) ||
        collator.compare(a.name, b.name) ||
        a.id.localeCompare(b.id),
    );
}

export function update(
  items: Workspace[],
  change: Change,
  item: Workspace | null,
) {
  if (change.kind === "delete") return items.filter((w) => w.id !== change.id);
  if (!item) throw Error();
  if (change.kind === "create" || change.kind === "duplicate")
    return [...items, item];
  return items.map((w) => (w.id === item.id ? item : w));
}
export function validate(
  data: Draft,
  items: Workspace[],
  id?: string,
): { field: "name" | "description"; message: string } | undefined {
  const name = data.name.trim();
  if (!name || [...name].length > 80 || /\p{Cc}/u.test(name))
    return { field: "name", message: "Enter a name of 1 to 80 characters." };
  if (
    [...data.description.trim()].length > 500 ||
    /\p{Cc}/u.test(data.description.trim().replaceAll("\n", ""))
  )
    return {
      field: "description",
      message: "Use up to 500 characters without control characters.",
    };
  if (
    items.some(
      (w) => w.id !== id && w.name.toLowerCase() === name.toLowerCase(),
    )
  )
    return { field: "name", message: "Name already in use" };
}

export function count(n: number, label: string) {
  return n + " " + label + (n === 1 ? "" : "s");
}
