import assert from "node:assert/strict";
import { mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { assetSource, lineHits, sourceEntries, toLcov, writeCoverage } from "./jscoverage.mjs";
import { lcovForAssets, lcovFromDir } from "./jslcov.mjs";

const app = "function a() {}\n";
const fn = (start, end, count = 1) => ({
  functionName: "a",
  isBlockCoverage: true,
  ranges: [{ startOffset: start, endOffset: end, count }],
});

test("an inline script holding app.js is mapped onto app.js offsets", () => {
  const source = `/* wrapper */\n${app}`;
  const at = source.indexOf(app);
  const [entry] = sourceEntries([{ scriptId: "7", url: "file:///page.html", source, functions: [fn(at, at + 4, 2)] }], app);
  assert.equal(entry.scriptId, "7");
  assert.deepEqual(entry.functions[0].ranges, [{ startOffset: 0, endOffset: 4, count: 2 }]);
});

test("a served app.js maps to itself and any other script is dropped", () => {
  const found = sourceEntries(
    [
      { scriptId: "1", url: "http://127.0.0.1/app.js", source: app, functions: [fn(0, 4)] },
      { scriptId: "2", url: "http://127.0.0.1/other.js", source: "let b;\n", functions: [fn(0, 3)] },
      { scriptId: "3", url: "http://127.0.0.1/", functions: [fn(0, 3)] },
    ],
    app,
  );
  assert.deepEqual(found.map((e) => e.scriptId), ["1"]);
});

test("a function with a range outside app.js is dropped", () => {
  const source = `${app}let outside;\n`;
  const [entry] = sourceEntries([{ scriptId: "1", url: "u", source, functions: [fn(0, 4), fn(app.length, source.length)] }], app);
  assert.equal(entry.functions.length, 1);
});

test("a page that ran neither asset writes no file and one that ran one writes one for it", () => {
  const dir = mkdtempSync(join(tmpdir(), "jscov-"));
  writeCoverage(dir, [{ scriptId: "1", url: "u", source: "let b;\n", functions: [fn(0, 3)] }]);
  assert.deepEqual(readdirSync(dir), []);
  const source = readFileSync(new URL("../../assets/app.js", import.meta.url), "utf8");
  writeCoverage(dir, [{ scriptId: "1", url: "u", source, functions: [fn(0, 4)] }]);
  const [file] = readdirSync(dir);
  assert.match(file, /^coverage-app\.js-/);
  assert.equal(JSON.parse(readFileSync(join(dir, file), "utf8")).result.length, 1);
});

test("chat.js is written apart from app.js and both reach the report", () => {
  const dir = mkdtempSync(join(tmpdir(), "jscov-"));
  const [appSource, chatSource] = ["assets/app.js", "assets/chat.js"].map(assetSource);
  writeCoverage(dir, [
    { scriptId: "1", url: "u", source: appSource, functions: [fn(0, 4)] },
    { scriptId: "2", url: "v", source: chatSource, functions: [fn(0, 4)] },
  ]);
  assert.deepEqual(readdirSync(dir).map((name) => name.split("-")[1]).sort(), ["app.js", "chat.js"]);
  const lcov = lcovForAssets(dir);
  assert.match(lcov, /SF:assets\/app\.js\n/);
  assert.match(lcov, /SF:assets\/chat\.js\n/);
});

test("a report missing chat.js is an error, never a report of app.js alone", () => {
  const dir = mkdtempSync(join(tmpdir(), "jscov-"));
  writeCoverage(dir, [{ scriptId: "1", url: "u", source: assetSource("assets/app.js"), functions: [fn(0, 4)] }]);
  assert.throws(() => lcovForAssets(dir), /no assets\/chat.js coverage/);
});

const sample = "function f(x) {\n  if (x) {\n    return 1;\n  }\n  return 2;\n}\n\n// note\nf(0);\n";
const range = (startOffset, endOffset, count) => ({ startOffset, endOffset, count });
const body = sample.indexOf("{\n    return");
const bodyEnd = sample.indexOf("  return 2") - 1;
const fnEnd = sample.indexOf("}\n\n") + 1;
const run = (branchCount, isBlockCoverage = true) => [
  { functionName: "", isBlockCoverage: true, ranges: [range(0, sample.length, 1)] },
  { functionName: "f", isBlockCoverage, ranges: [range(0, fnEnd, 1), range(body, bodyEnd, branchCount)] },
];
const asObject = (hits) => Object.fromEntries(hits);

test("a line inside a range that never ran has no hits and blank and comment lines are not counted", () => {
  assert.deepEqual(asObject(lineHits(sample, [run(0)])), { 1: 1, 2: 1, 3: 0, 4: 0, 5: 1, 6: 1, 9: 1 });
});

test("a line is covered when any run covers it", () => {
  const hits = asObject(lineHits(sample, [run(0), run(2)]));
  assert.deepEqual([hits[3], hits[4], hits[5]], [2, 2, 2]);
  assert.equal(asObject(lineHits(sample, [run(0), run(0)]))[3], 0);
});

test("a function without block data proves none of its lines", () => {
  const hits = asObject(lineHits(sample, [run(1, false)]));
  assert.deepEqual([hits[1], hits[3], hits[6], hits[9]], [0, 0, 0, 1]);
});

test("the lcov holds one record with a line count and a covered count", () => {
  assert.equal(
    toLcov("assets/app.js", lineHits(sample, [run(0)])),
    "TN:\nSF:assets/app.js\nDA:1,1\nDA:2,1\nDA:3,0\nDA:4,0\nDA:5,1\nDA:6,1\nDA:9,1\nLF:7\nLH:5\nend_of_record\n",
  );
});

test("a directory with no app.js coverage is an error, never an empty report", () => {
  const dir = mkdtempSync(join(tmpdir(), "jscov-"));
  assert.throws(() => lcovFromDir(dir, sample), /no assets\/app.js coverage/);
  writeFileSync(join(dir, "coverage-app.js-1-1.json"), JSON.stringify({ result: [{ scriptId: "1", functions: run(0) }] }));
  assert.match(lcovFromDir(dir, sample), /^TN:\nSF:assets\/app.js\nDA:1,1\n/);
});
