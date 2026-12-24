import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { Fake } from "./fake.mjs";
import { once, snapshot } from "./fixtures.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

const text = (page, selector) => page.textContent(selector);

describe("what the healthy page says", () => {
  const { url } = snapshot("healthy");
  const model = once("healthy");

  it("captions the review job with its CI state and REVIEWED", async () => {
    const { page, context } = await open(browser, url);
    assert.equal(await text(page, '[data-station="review"] .caption'), "CI running · REVIEWED");
    await context.close();
  });

  it("flags a claimed job that has no run here", async () => {
    const { page, context } = await open(browser, url);
    assert.equal(await text(page, '[data-station="dispatch"] .unit .caption'), "claimed, no run here");
    await context.close();
  });

  it("paints each repo's dot in its own colour and lists every repo in the legend", async () => {
    const { page, context } = await open(browser, url);
    const dot = (job) => page.$eval(`[data-job="${job}"] .dot`, (e) => e.className);
    const app = await dot("example-owner/app#10");
    const web = await dot("example-owner/web#5");
    const hue = (name) => `dot c${model.repos.find((r) => r.name === name).colour % 6}`;
    assert.equal(app, hue("example-owner/app"));
    assert.equal(web, hue("example-owner/web"));
    assert.notEqual(app, web);
    const legend = await page.$$eval("#legend li", (items) =>
      items.map((li) => [li.textContent, li.querySelector(".dot").className]),
    );
    assert.deepEqual(
      legend,
      model.repos.map((r) => [r.short, `dot c${r.colour % 6}`]),
    );
    await context.close();
  });

  it("writes the librarian day, the miner's first run and the engineer's run time", async () => {
    const { page, context } = await open(browser, url);
    assert.equal(await text(page, '[data-station="librarian"] .note'), "nightly · last 16 Dec");
    assert.equal(await text(page, '[data-station="miner"] .note'), "Miner · weekly · not run yet · drafts go back to intake");
    assert.equal(await text(page, ".card .elapsed"), "4m");
    await context.close();
  });
});

describe("durations and days", () => {
  const { url } = snapshot("durations");

  it("writes seconds, minutes, and hours with minutes, and a day under ten without a zero", async () => {
    const { page, context } = await open(browser, url);
    const elapsed = await page.$$eval(".card .elapsed", (els) => els.map((e) => e.textContent));
    assert.deepEqual(elapsed, ["3h 7m", "4m", "45s"]);
    assert.equal(await text(page, '[data-station="librarian"] .note'), "nightly · last 3 Jan");
    await context.close();
  });
});

describe("overflow boundary", () => {
  const stations = { ready: "intake", needs: "needs_you" };
  for (const [kind, station] of Object.entries(stations)) {
    const pills = (page) => page.$$eval(`[data-station="${station}"] [data-job]`, (els) => els.length);
    const more = (page) => page.$$eval(`[data-station="${station}"] .more`, (els) => els.map((e) => e.textContent));

    it(`${station} shows all five jobs and no +n`, async () => {
      const { page, context } = await open(browser, snapshot(`${kind}-5`).url);
      assert.equal(await pills(page), 5);
      assert.deepEqual(await more(page), []);
      await context.close();
    });

    it(`${station} shows four of six jobs and +2`, async () => {
      const { page, context } = await open(browser, snapshot(`${kind}-6`).url);
      assert.equal(await pills(page), 4);
      assert.deepEqual(await more(page), ["+2"]);
      await context.close();
    });
  }

  it("needs_you shows four of seven jobs and +3", async () => {
    const { page, context } = await open(browser, snapshot("needs-7").url);
    assert.equal(await page.$$eval('[data-station="needs_you"] [data-job]', (els) => els.length), 4);
    assert.equal(await text(page, '[data-station="needs_you"] .more'), "+3");
    await context.close();
  });
});

describe("review captions in words", () => {
  const cases = [
    ["pending", true, "CI running · REVIEWED"],
    ["success", true, "CI passed · REVIEWED"],
    ["failure", false, "CI failed · not reviewed"],
    ["none", null, "no checks · review ?"],
    ["unknown", false, "CI ? · not reviewed"],
  ];

  it("maps every CI state and review flag", async () => {
    const model = once("healthy");
    const fake = new Fake("silent", model);
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`);
    try {
      await page.waitForSelector('[data-conn="live"]');
      for (const [ci, reviewed, caption] of cases) {
        const next = structuredClone(model);
        Object.assign(next.stations.review.jobs[0], { ci, reviewed });
        fake.send(next);
        await page.waitForFunction(
          (want) => document.querySelector('[data-station="review"] .caption')?.textContent === want,
          caption,
        );
      }
    } finally {
      await context.close();
      await fake.stop();
    }
  });
});
