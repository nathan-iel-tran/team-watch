import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { shoot, SIZES } from "./shots.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const json = (...path) => JSON.parse(readFileSync(join(root, ...path), "utf8"));
const PNG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const widthOf = (file) => {
  const bytes = readFileSync(file);
  assert.deepEqual(bytes.subarray(0, 8), PNG);
  return bytes.readUInt32BE(16);
};

describe("engineer page tooling", () => {
  it("passes the Chrome path through the team config", () => {
    assert.ok(json(".claude", "team.json").env.includes("TEAM_WATCH_CHROME"));
  });

  it("offers npm run shots", () => {
    assert.match(json("package.json").scripts.shots, /tests\/page\/shots\.mjs/);
  });

  it("writes a 390 px and a desktop PNG into the given directory", async () => {
    const dir = mkdtempSync(join(tmpdir(), "team-watch-shots-"));
    const files = await shoot(dir);
    assert.deepEqual(files.map(widthOf), [SIZES.mobile.width, SIZES.desktop.width]);
  });

  it("the script run from a symlinked checkout prints and writes both files", () => {
    const base = mkdtempSync(join(tmpdir(), "team-watch-shots-cli-"));
    const link = join(base, "checkout");
    symlinkSync(root, link);
    const out = join(base, "out");
    const run = spawnSync("node", [join(link, "tests/page/shots.mjs"), out], { encoding: "utf8" });
    assert.equal(run.status, 0, run.stderr);
    const printed = run.stdout.trim().split("\n");
    assert.deepEqual(printed, [join(out, "healthy-mobile.png"), join(out, "healthy-desktop.png")]);
    assert.deepEqual(printed.map(widthOf), [SIZES.mobile.width, SIZES.desktop.width]);
  });
});
