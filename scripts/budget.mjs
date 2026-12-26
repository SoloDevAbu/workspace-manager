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
console.log("Gzipped JS + CSS bytes", { main, quick, total });
if (!main || !quick || main > 85000 || quick > 80000 || total > 94000)
  throw Error("Check frontend bundle");
