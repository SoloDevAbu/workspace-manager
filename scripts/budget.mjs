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
// Exclude only the dedicated dynamic entry and its CSS. All shared chunks,
// integration code and dashboard preview code still count against base.
function deferred(source) {
  const chunk = manifest[source];
  if (!chunk?.isDynamicEntry) throw Error("Expected lazy entry " + source);
  const bytes = [chunk.file, ...(chunk.css ?? [])].reduce(
    (sum, f) => sum + sizes.get(f),
    0,
  );
  if (!bytes) throw Error("Missing assets for " + source);
  return bytes;
}
const editor = deferred("src/editor/Editor.tsx");
const automation = deferred("src/Automation.tsx");
const protection = deferred("src/Protection.tsx");
const welcome = deferred("src/Welcome.tsx");
const base = total - editor - automation - protection - welcome;
console.log("Gzipped JS + CSS bytes", {
  main,
  quick,
  base,
  editor,
  automation,
  protection,
  welcome,
  total,
});
if (
  !main ||
  !quick ||
  main > 85000 ||
  quick > 80000 ||
  base > 98500 ||
  editor > 9500 ||
  automation > 3500 ||
  protection > 4800 ||
  welcome > 2000 ||
  total > 117500
)
  throw Error("Check frontend bundle");
