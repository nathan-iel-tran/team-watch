import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const appPath = join(root, "assets/app.js");

let written = 0;

export function appEntries(entries, appSource = readFileSync(appPath, "utf8")) {
  const result = [];
  for (const entry of entries) {
    const at = entry.source ? entry.source.indexOf(appSource) : -1;
    if (at < 0) continue;
    const inside = (range) => range.startOffset >= at && range.endOffset <= at + appSource.length;
    const functions = entry.functions
      .filter((fn) => fn.ranges.every(inside))
      .map((fn) => ({
        ...fn,
        ranges: fn.ranges.map((r) => ({ ...r, startOffset: r.startOffset - at, endOffset: r.endOffset - at })),
      }));
    result.push({ scriptId: entry.scriptId, functions });
  }
  return result;
}

export function writeCoverage(dir, entries) {
  const result = appEntries(entries);
  if (result.length === 0) return;
  mkdirSync(dir, { recursive: true });
  written += 1;
  writeFileSync(join(dir, `coverage-${process.pid}-${written}.json`), JSON.stringify({ result }));
}

function executableLines(source) {
  const lines = [];
  let start = 0;
  source.split("\n").forEach((text, index) => {
    const trimmed = text.trim();
    if (trimmed !== "" && !trimmed.startsWith("//")) {
      const from = start + text.length - text.trimStart().length;
      lines.push({ number: index + 1, from, to: from + trimmed.length });
    }
    start += text.length + 1;
  });
  return lines;
}

export function lineHits(source, runs) {
  const lines = executableLines(source);
  const hits = new Map(lines.map((line) => [line.number, 0]));
  for (const functions of runs) {
    const ranges = functions
      .flatMap((fn) => fn.ranges.map((range) => (fn.isBlockCoverage === false ? { ...range, count: 0 } : range)))
      .sort((a, b) => a.startOffset - b.startOffset || b.endOffset - a.endOffset);
    const counts = new Map(lines.map((line) => [line.number, 0]));
    for (const range of ranges) {
      for (const line of lines) {
        if (line.from >= range.startOffset && line.to <= range.endOffset) counts.set(line.number, range.count);
      }
    }
    for (const [number, count] of counts) hits.set(number, hits.get(number) + count);
  }
  return hits;
}

export function toLcov(file, hits) {
  const rows = [...hits].map(([number, count]) => `DA:${number},${count}`);
  const covered = [...hits.values()].filter((count) => count > 0).length;
  return `TN:\nSF:${file}\n${rows.join("\n")}\nLF:${hits.size}\nLH:${covered}\nend_of_record\n`;
}

export async function trackCoverage(page, context) {
  const dir = process.env.TEAM_WATCH_JS_COVERAGE;
  if (!dir) return;
  await page.coverage.startJSCoverage({ resetOnNavigation: false });
  const close = context.close.bind(context);
  context.close = async (...args) => {
    writeCoverage(resolve(root, dir), await page.coverage.stopJSCoverage());
    return close(...args);
  };
}
