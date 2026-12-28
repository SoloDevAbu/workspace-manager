import { readdirSync, readFileSync } from "node:fs";
import { gzipSync } from "node:zlib";

const manifest = JSON.parse(readFileSync("dist/.vite/manifest.json", "utf8"));
const sizes = new Map(
  readdirSync("dist/assets")
    .filter((f) => /\.(css|js)$/.test(f))
    .map((f) => [
      "assets/" + f,
      gzipSync(readFileSync("dist/assets/" + f)).length,
    ]),
);
function entry(name) {
  const loaded = new Set();
  function visit(key) {
    const chunk = manifest[key];
    if (loaded.has(chunk.file)) return;
    loaded.add(chunk.file);
    for (const css of chunk.css ?? []) loaded.add(css);
    for (const imported of chunk.imports ?? []) visit(imported);
  }
  visit(name);
  return [...loaded].reduce((sum, path) => sum + sizes.get(path), 0);
}
const total = [...sizes.values()].reduce((a, b) => a + b, 0);
const main = entry("index.html"),
  quick = entry("quick.html");
// Exclude only dedicated lazy entries and their CSS. Shared chunks and
// integration code still count against the Phase 9 base.
const deferred = manifest["src/editor/Editor.tsx"];
const editor = [deferred.file, ...(deferred.css ?? [])].reduce(
  (sum, f) => sum + sizes.get(f),
  0,
);
const rules = manifest["src/Automation.tsx"];
const automation = [rules.file, ...(rules.css ?? [])].reduce(
  (sum, f) => sum + sizes.get(f),
  0,
);
const vault = manifest["src/Protection.tsx"];
const protection = [vault.file, ...(vault.css ?? [])].reduce(
  (sum, f) => sum + sizes.get(f),
  0,
);
const base = total - editor - automation - protection;
console.log("Gzipped JS + CSS bytes", {
  main,
  quick,
  base,
  editor,
  automation,
  protection,
  total,
});
if (
  !main ||
  !quick ||
  !deferred.isDynamicEntry ||
  !editor ||
  main > 85000 ||
  quick > 80000 ||
  base > 94000 ||
  editor > 9500 ||
  !rules.isDynamicEntry ||
  !automation ||
  automation > 3500 ||
  !vault.isDynamicEntry ||
  !protection ||
  protection > 4800 ||
  total > 111800
)
  throw Error("Check frontend bundle");
