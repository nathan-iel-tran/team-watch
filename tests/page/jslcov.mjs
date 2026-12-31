import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { ASSETS, assetSource, coverageFiles, lineHits, toLcov } from "./jscoverage.mjs";

export function lcovFromDir(dir, source, asset = "assets/app.js") {
  const runs = coverageFiles(readdirSync(dir), asset).flatMap((name) =>
    JSON.parse(readFileSync(join(dir, name), "utf8")).result.map((entry) => entry.functions),
  );
  if (runs.length === 0) throw new Error(`no ${asset} coverage in ${dir}`);
  return toLcov(asset, lineHits(source, runs));
}

export function lcovForAssets(dir) {
  return ASSETS.map((asset) => lcovFromDir(dir, assetSource(asset), asset)).join("");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [dir, out] = process.argv.slice(2);
  if (!dir || !out) throw new Error("usage: node tests/page/jslcov.mjs <coverage dir> <lcov file>");
  mkdirSync(dirname(resolve(out)), { recursive: true });
  writeFileSync(out, lcovForAssets(dir));
}
