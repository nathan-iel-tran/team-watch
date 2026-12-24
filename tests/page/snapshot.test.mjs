import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { snapshot } from "./fixtures.mjs";

const exits = {
  healthy: 0,
  busy: 0,
  empty: 0,
  hostile: 0,
  truncated: 0,
  "tick-unknown": 0,
  durations: 0,
  "ready-6": 0,
  "needs-7": 0,
  "github-down": 1,
  "github-down-quiet": 1,
  "records-down": 1,
  "schedule-down": 1,
};

describe("snapshot exit status", () => {
  for (const [name, status] of Object.entries(exits)) {
    it(`${name} exits ${status}`, () => {
      assert.equal(snapshot(name).status, status);
    });
  }
});
