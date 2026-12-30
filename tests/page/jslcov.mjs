import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { lineHits, toLcov } from "./jscoverage.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");

export function lcovFromDir(dir, source) {
  const runs = readdirSync(dir)
    .filter((name) => name.endsWith(".json"))
    .flatMap((name) => JSON.parse(readFileSync(join(dir, name), "utf8")).result.map((entry) => entry.functions));
  if (runs.length === 0) throw new Error(`no assets/app.js coverage in ${dir}`);
  return toLcov("assets/app.js", lineHits(source, runs));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [dir, out] = process.argv.slice(2);
  if (!dir || !out) throw new Error("usage: node tests/page/jslcov.mjs <coverage dir> <lcov file>");
  mkdirSync(dirname(resolve(out)), { recursive: true });
  writeFileSync(out, lcovFromDir(dir, readFileSync(join(root, "assets/app.js"), "utf8")));
}
