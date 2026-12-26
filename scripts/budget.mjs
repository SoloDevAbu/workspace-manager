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
// Exclude only the dedicated editor entry and its stylesheet. Shared chunks
// and the integration code are still charged to the original total limit.
const deferred = manifest["src/editor/Editor.tsx"];
const editor = [deferred.file, ...(deferred.css ?? [])].reduce(
  (sum, f) => sum + sizes.get(f),
  0,
);
const base = total - editor;
console.log("Gzipped JS + CSS bytes", { main, quick, base, editor, total });
if (
  !main ||
  !quick ||
  !deferred.isDynamicEntry ||
  !editor ||
  main > 85000 ||
  quick > 80000 ||
  base > 94000 ||
  editor > 9500 ||
  total > 103500
)
  throw Error("Check frontend bundle");
