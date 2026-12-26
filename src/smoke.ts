import { blank, type Dashboard } from "./model";
import {
  changeWorkspace,
  savePreferences,
  loadLayout,
  clearLayout,
  editLayout,
  restoreLayout,
  beginCapture,
  saveCapture,
  quickAction,
} from "./native";
// Only requested by the debug executable in an isolated temporary directory.
export async function smoke(
  state: Dashboard & { status: string; probe?: boolean },
  complete: () => void,
) {
  if (state.probe) {
    // A real main-window restore must surface review before any launch can occur.
    const observer = new MutationObserver(() => {
      if (
        document.querySelector("dialog.restore[open] [role=status]")
          ?.textContent === "Review launch sequence"
      ) {
        observer.disconnect();
        void quickAction("reviewed");
      }
    });
    observer.observe(document.body, {
      subtree: true,
      childList: true,
      characterData: true,
    });
    complete();
    return;
  }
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
        if (!owner && !result.failed && !result.launched) {
          if (!result.session?.undo) return;
          const undo = await restoreLayout(
            null,
            undefined,
            undefined,
            undefined,
            undefined,
            true,
          );
          if (undo.failed || undo.restored !== 1 || undo.session?.undo) return;
          result = await restoreLayout(first.layout.id);
        }
        if (!result.failed) await restoreLayout(first.layout.id);
        if (owner && !result.failed) {
          const w = layout.apps[0].windows[0];
          if (!w.bounds || !w.display) return;
          const { x, y, width, height } = w.bounds;
          const edited = await editLayout(owner, first.layout.id, [
            {
              id: w.id,
              display: w.display,
              x: x + 32,
              y,
              width: width + 24,
              height,
            },
          ]);
          if (
            !edited.layout ||
            edited.layout.id === first.layout.id ||
            edited.resources !== first.resources
          )
            return;
        }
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
      complete();
  });
}
