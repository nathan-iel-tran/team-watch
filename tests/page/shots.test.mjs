import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { shoot, SIZES } from "./shots.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const json = (path) => JSON.parse(readFileSync(join(root, path), "utf8"));
const PNG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

describe("engineer page tooling", () => {
  it("passes the Chrome path through the team config", () => {
    assert.ok(json(".claude/team.json").env.includes("TEAM_WATCH_CHROME"));
  });

  it("offers npm run shots", () => {
    assert.match(json("package.json").scripts.shots, /tests\/page\/shots\.mjs/);
  });

  it("writes a 390 px and a desktop PNG into the given directory", async () => {
    const dir = mkdtempSync(join(tmpdir(), "team-watch-shots-"));
    const files = await shoot(dir);
    assert.equal(files.length, 2);
    const widths = files.map((file) => {
      const bytes = readFileSync(file);
      assert.deepEqual(bytes.subarray(0, 8), PNG);
      return bytes.readUInt32BE(16);
    });
    assert.deepEqual(widths, [SIZES.mobile.width, SIZES.desktop.width]);
  });
});
