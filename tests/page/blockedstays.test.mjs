import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { snapshot } from "./fixtures.mjs";
import { rows } from "./needs.helpers.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

for (const [name, size] of [
  ["phone", { width: 390, height: 844 }],
  ["desktop", { width: 1440, height: 900 }],
]) {
  describe(`a job blocked days ago on a ${name}`, () => {
    it("is still in Needs you, not Nothing waiting", async () => {
      const { page, context } = await open(browser, snapshot("blocked-days-ago").url, size);
      try {
        const listed = await rows(page);
        assert.deepEqual(
          listed.map((r) => r.job),
          ["example-owner/web#31"],
        );
        assert.equal(listed[0].reason, "needs a signing key");
        assert.match(await page.textContent('[data-meta="needs"]'), /Needs you\s*1/);
        assert.equal(await page.$$eval('[data-station="needs_you"] .empty', (e) => e.length), 0);
      } finally {
        await context.close();
      }
    });
  });
}
