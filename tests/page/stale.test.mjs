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

const GAP = "example-owner: gh exited 1";

function staleModel() {
  const model = once("healthy");
  const since = "2026-12-16T20:58:00Z";
  const keep = (station, jobs) => {
    station.state = "unknown";
    station.error = GAP;
    station.jobs = jobs.map((job) => ({ ...job, stale_since: since }));
  };
  const intake = model.stations.intake.jobs;
  const needs = model.stations.needs_you.jobs.filter((j) => j.status === null);
  assert.ok(intake.length > 0 && needs.length > 0);
  keep(model.stations.intake, intake);
  keep(model.stations.needs_you, needs);
  return model;
}

async function served(model, body, options) {
  const fake = new Fake("manual", model);
  const port = await fake.listen();
  const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, options);
  try {
    await page.waitForSelector('[data-conn="live"]');
    await body(page);
  } finally {
    await context.close();
    await fake.stop();
  }
}

describe("last good jobs while GitHub is failing", () => {
  it("draws intake jobs under the ? header marked stale with their age", async () => {
    const model = staleModel();
    await served(model, async (page) => {
      const head = '[data-station="intake"] .head';
      assert.equal(await page.textContent(`${head} .unknown-mark`), "?");
      const pills = await page.$$eval('[data-station="intake"] [data-job]', (els) =>
        els.map((e) => e.dataset.stale),
      );
      assert.equal(pills.length, model.stations.intake.jobs.length);
      assert.ok(pills.every((v) => v === "true"), `${pills}`);
      assert.match(await page.textContent('[data-station="intake"] .stale-note'), /^stale \d+[sm] ago$/);
      assert.equal(await page.$('[data-station="intake"] .empty-mark'), null);
    });
  });

  it("draws needs you jobs the same way and still counts them with a ?", async () => {
    const model = staleModel();
    const count = model.stations.needs_you.jobs.length;
    await served(model, async (page) => {
      const rows = await page.$$eval('[data-station="needs_you"] .need', (els) =>
        els.map((e) => ({ stale: e.querySelector("[data-job]").dataset.stale, note: e.querySelector(".stale-note")?.textContent })),
      );
      assert.equal(rows.length, count);
      for (const row of rows) {
        assert.equal(row.stale, "true");
        assert.match(row.note, /^stale \d+[sm] ago$/);
      }
      assert.equal(await page.textContent('[data-meta="needs"]'), `Needs you ≥${count} ?`);
    });
  });

  it("does not mark a job without stale_since", async () => {
    const model = once("healthy");
    model.stations.intake.state = "unknown";
    model.stations.intake.error = GAP;
    await served(model, async (page) => {
      assert.equal(await page.$('[data-station="intake"] [data-stale]'), null);
      assert.equal(await page.$('[data-station="intake"] .stale-note'), null);
    });
  });

  it("fits a 390 px screen without sideways scroll", async () => {
    await served(
      staleModel(),
      async (page) => {
        const [scroll, client] = await page.evaluate(() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]);
        assert.ok(scroll <= client, `page scrolls sideways ${scroll} > ${client}`);
      },
      { width: 390, height: 844 },
    );
  });
});
