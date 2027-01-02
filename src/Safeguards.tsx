import { lazy, useState, Suspense } from "react";
import type { Workspace } from "./model";
const Panel = lazy(() => import("./Protection"));
export function Safeguards({
  items,
  id,
  prompt,
}: {
  items: Workspace[];
  id?: string;
  prompt?: boolean;
}) {
  const [open, set] = useState(!!prompt);
  return (
    <>
      <button type="button" className="outline" onClick={() => set(true)}>
        {id ? "History & export" : "Recovery & backups"}
      </button>
      {open && (
        <Suspense>
          <Panel id={id} items={items} close={() => set(false)} />
        </Suspense>
      )}
    </>
  );
}
