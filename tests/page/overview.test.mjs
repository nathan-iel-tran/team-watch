import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { snapshot } from "./fixtures.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

const nodeBackground = (page, station) =>
  page.$eval(`[data-station="${station}"] .node`, (n) => getComputedStyle(n).backgroundColor);

async function filledBackground() {
  const { url } = snapshot("healthy");
  const { page, context } = await open(browser, url);
  try {
    await page.$eval(".app", (app) => {
      app.dataset.active = "engineers";
    });
    return await nodeBackground(page, "engineers");
  } finally {
    await context.close();
  }
}

describe("idle default panel on the empty board", () => {
  const { url } = snapshot("empty");
  const sizes = [
    ["390x844", 390, 844],
    ["1440x900", 1440, 900],
  ];

  for (const [label, width, height] of sizes) {
    it(`shows Up next with no Sources section while every source is ok and fills no ring at ${label}`, async () => {
      const filled = await filledBackground();
      const { page, context } = await open(browser, url, { width, height });
      try {
        assert.equal(await page.textContent("#panel .panel-title"), "Up next");
        const rows = await page.$$eval("#panel dl.facts dt", (dts) =>
          dts.map((dt) => [dt.textContent, dt.nextElementSibling.textContent]),
        );
        assert.deepEqual(
          rows.map(([name]) => name),
          ["Librarian", "Miner"],
        );
        assert.equal(await page.locator("#panel .panel-sub", { hasText: "Sources" }).count(), 0);
        assert.equal(await page.getAttribute(".app", "data-active"), "");
        const nodes = await page.$$eval(".station .node", (all) => all.map((n) => getComputedStyle(n).backgroundColor));
        assert.ok(nodes.length > 0, "the board has station nodes");
        for (const background of nodes) assert.notEqual(background, filled);
      } finally {
        await context.close();
      }
    });
  }
});
