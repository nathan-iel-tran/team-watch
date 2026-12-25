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

const panel = (page) => page.$eval("#panel", (e) => e.textContent);
const SIZES = [
  { width: 390, height: 844 },
  { width: 1440, height: 900 },
];

for (const size of SIZES) {
  describe(`the Up next panel at ${size.width}x${size.height}`, () => {
    it("healthy: leads with the countdown, the claims in order and the next runs", async () => {
      const { page, context } = await open(browser, snapshot("healthy").url, size);
      const text = await panel(page);
      assert.match(text, /Up next/);
      assert.match(text, /to the next claim/);
      assert.match(text, /Will be claimed, in order/);
      assert.match(text, /1st/);
      assert.match(text, /Librarian/);
      assert.match(text, /Miner/);
      assert.equal(await page.$$eval("#panel [data-countdown]", (e) => e.length), 1);
      await context.close();
    });

    it("empty: says nothing is waiting", async () => {
      const { page, context } = await open(browser, snapshot("empty").url, size);
      const text = await panel(page);
      assert.match(text, /Up next/);
      assert.match(text, /Nothing is waiting/);
      await context.close();
    });

    it("github-down: says the queue is unknown with the reason, never an empty queue", async () => {
      const { page, context } = await open(browser, snapshot("github-down").url, size);
      const text = await panel(page);
      assert.match(text, /The queue is unknown/);
      assert.doesNotMatch(text, /Nothing is waiting/);
      assert.match(text, /GitHub/);
      await context.close();
    });
  });
}
