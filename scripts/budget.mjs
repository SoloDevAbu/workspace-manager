import { readdirSync, readFileSync } from "node:fs";
import { gzipSync } from "node:zlib";
const sizes = readdirSync("dist/assets")
  .filter((f) => /\.(css|js)$/.test(f))
  .map((f) => gzipSync(readFileSync("dist/assets/" + f)).length);
const total = sizes.reduce((a, b) => a + b, 0);
console.log("Gzipped JS + CSS bytes:", total);
if (!total || total > 85000) throw Error("Check frontend bundle");
