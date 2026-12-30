import assert from "node:assert/strict";
import { test } from "node:test";
import { launchOptions } from "./browser.mjs";

test("TEAM_WATCH_CHROME selects that executable", () => {
  assert.deepEqual(launchOptions({ TEAM_WATCH_CHROME: "/x/chrome" }), { executablePath: "/x/chrome" });
});

test("without TEAM_WATCH_CHROME the bundled Chromium is used", () => {
  assert.deepEqual(launchOptions({}), {});
});
