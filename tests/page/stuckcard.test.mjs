import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { Fake } from "./fake.mjs";
import { once } from "./fixtures.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

const LONG_STEP = `reviewing the delta since the last reviewed head ${"and waiting on a very long step name ".repeat(4)}`;
const SIZES = [
  { width: 390, height: 844 },
  { width: 1280, height: 800 },
];

for (const size of SIZES) {
  describe(`a Stuck card with long text at ${size.width}x${size.height}`, () => {
    it("stays on one line, cut with an ellipsis, with the full text in its title", async () => {
      const model = once("stuck");
      for (const slot of model.stations.engineers.slots) if (slot.job?.stuck) slot.step = LONG_STEP;
      const fake = new Fake("manual", model);
      const port = await fake.listen();
      const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, size);
      try {
        await page.waitForSelector('[data-conn="live"]');
        const cards = await page.$$eval(".card", (els) =>
          els.map((e) => {
            const run = e.querySelector(".run");
            const style = getComputedStyle(run);
            return {
              job: e.dataset.job,
              stuck: e.dataset.stuck ?? null,
              height: e.getBoundingClientRect().height,
              overflow: e.scrollHeight - e.clientHeight,
              ellipsis: style.textOverflow === "ellipsis" && style.whiteSpace === "nowrap",
              cut: run.scrollWidth > run.clientWidth,
              title: run.title,
              text: run.textContent,
            };
          }),
        );
        const stuck = cards.filter((c) => c.stuck);
        assert.equal(stuck.length, 2);
        const plain = cards.find((c) => !c.stuck);
        const oneLine = size.width <= 600 ? 44 : 34;
        assert.equal(Math.round(plain.height), oneLine);
        for (const card of stuck) {
          assert.equal(Math.round(card.height), oneLine, `${card.job} height`);
          assert.ok(card.overflow <= 0, `${card.job} clips its content`);
          assert.ok(card.ellipsis, `${card.job} ends in an ellipsis`);
          assert.ok(card.cut, `${card.job} text is cut`);
          assert.equal(card.title, card.text, `${card.job} title carries the full text`);
        }
      } finally {
        await context.close();
        await fake.stop();
      }
    });
  });
}
