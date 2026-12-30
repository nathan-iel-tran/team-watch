import assert from "node:assert/strict";
import { test } from "node:test";
import { installCommand, launch, launchOptions } from "./browser.mjs";

test("TEAM_WATCH_CHROME selects that executable", () => {
  assert.deepEqual(launchOptions({ TEAM_WATCH_CHROME: "/x/chrome" }), { executablePath: "/x/chrome" });
});

test("without TEAM_WATCH_CHROME the default headless shell is used", () => {
  assert.deepEqual(launchOptions({}), {});
  assert.deepEqual(launchOptions({ TEAM_WATCH_CHROME: "" }), {});
});

test("a browser that cannot start fails with the install command and the original error", async () => {
  const original = new Error("Executable doesn't exist");
  const missing = { launch: async () => Promise.reject(original) };
  await assert.rejects(launch({}, missing), (e) => e.message.includes(installCommand) && e.cause === original);
});
