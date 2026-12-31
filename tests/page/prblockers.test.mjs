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

const PHONE = { width: 390, height: 844 };
const DESKTOP = { width: 1440, height: 900 };

const EXPECTED = [
  [81, "Ready to merge"],
  [87, "Needs a person"],
  [86, "Merge state unknown"],
  [84, "CI failed: pr-template"],
  [85, "CI failed: pr-template +2"],
  [88, "CI failed"],
  [82, "Conflicts with main"],
  [83, "Conflicts with main · CI failed: pr-template"],
];

const rowsIn = (page, scope) =>
  page.$$eval(`${scope} .pr-row`, (els) =>
    els.map((e) => ({
      number: Number(e.querySelector(".pr-ref").textContent.match(/#(\d+)/)[1]),
      wait: e.querySelector(".pr-wait").textContent,
      data: e.dataset.wait,
    })),
  );

for (const [name, size, scope] of [
  ["desktop", DESKTOP, "#panel"],
  ["phone", PHONE, "#open-prs"],
]) {
  describe(`Open PR blockers on a ${name}`, () => {
    it("names the blocker in each row, in order", async () => {
      const { page, context } = await open(browser, snapshot("pr-blockers").url, size);
      try {
        const rows = await rowsIn(page, scope);
        assert.deepEqual(
          rows.map((r) => [r.number, r.wait]),
          EXPECTED,
        );
      } finally {
        await context.close();
      }
    });

    it("counts only the PR that can merge as ready", async () => {
      const { page, context } = await open(browser, snapshot("pr-blockers").url, size);
      try {
        assert.equal(await page.textContent(`${scope} .prs-title`), "Open PRs 8 · 1 ready");
      } finally {
        await context.close();
      }
    });

    it("never clips the wait words or widens the page", async () => {
      const { page, context } = await open(browser, snapshot("pr-blockers").url, size);
      try {
        const clipped = await page.$$eval(`${scope} .pr-wait`, (els) =>
          els.filter((e) => e.scrollWidth > e.clientWidth + 1 || e.title !== e.textContent).map((e) => e.textContent),
        );
        assert.deepEqual(clipped, []);
        const overflow = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth);
        assert.equal(overflow, false);
      } finally {
        await context.close();
      }
    });
  });
}
