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
  { width: 1280, height: 800 },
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

    it("healthy: a claim title too long for the row ends in an ellipsis and keeps the rank visible", async () => {
      const { page, context } = await open(browser, snapshot("healthy").url, size);
      await page.$eval(".queue-title", (title) => {
        title.lastChild.textContent = ` #72 team-watch chore: ID rule is highest N + 1, and a title long enough to overflow at any width ${"word ".repeat(30)}`;
      });
      const title = await page.$eval(".queue-title", (e) => {
        const style = getComputedStyle(e);
        return {
          display: style.display,
          overflow: style.overflow,
          textOverflow: style.textOverflow,
          whiteSpace: style.whiteSpace,
          clipped: e.scrollWidth > e.clientWidth,
        };
      });
      assert.notEqual(title.display, "flex");
      assert.equal(title.overflow, "hidden");
      assert.equal(title.textOverflow, "ellipsis");
      assert.equal(title.whiteSpace, "nowrap");
      assert.ok(title.clipped);
      const rank = await page.$eval(".queue-rank", (e) => {
        const box = e.getBoundingClientRect();
        const row = e.closest(".queue-item").getBoundingClientRect();
        return { text: e.textContent, inside: box.left >= row.left && box.right <= row.right + 0.5, whole: e.scrollWidth <= e.clientWidth };
      });
      assert.equal(rank.text, "1st");
      assert.ok(rank.inside);
      assert.ok(rank.whole);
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
