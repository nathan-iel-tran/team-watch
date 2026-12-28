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
  const needs = model.stations.needs_you.jobs;
  const stale = needs.filter((j) => j.status === null);
  assert.ok(intake.length > 0 && stale.length > 0 && stale.length < needs.length);
  keep(model.stations.intake, intake);
  keep(model.stations.needs_you, stale);
  model.stations.needs_you.jobs.unshift(...needs.filter((j) => j.status !== null));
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

  it("counts only the jobs the live data still holds", async () => {
    const model = staleModel();
    const count = model.stations.needs_you.jobs.length;
    const live = model.stations.needs_you.jobs.filter((j) => !j.stale_since).length;
    assert.ok(live < count);
    await served(model, async (page) => {
      const rows = await page.$$eval('[data-station="needs_you"] .need', (els) =>
        els.map((e) => ({ stale: e.querySelector("[data-job]").dataset.stale, note: e.querySelector(".stale-note")?.textContent })),
      );
      assert.equal(rows.length, count);
      const marked = rows.filter((r) => r.stale === "true");
      assert.equal(marked.length, count - live);
      for (const row of marked) assert.match(row.note, /^stale \d+[sm] ago$/);
      for (const row of rows.filter((r) => r.stale !== "true")) assert.equal(row.note, undefined);
      assert.equal(await page.textContent('[data-meta="needs"]'), `Needs you ≥${live} ?`);
      assert.equal(await page.title(), `(≥${live}) team-watch`);
    });
  });

  it("counts live jobs only in the station heads and the footer", async () => {
    const model = staleModel();
    const live = model.stations.needs_you.jobs.filter((j) => !j.stale_since).length;
    await served(model, async (page) => {
      assert.equal(await page.textContent('[data-station="needs_you"] .head .count'), `≥${live}`);
      assert.equal(await page.$('[data-station="intake"] .head .count'), null);
      assert.match(await page.textContent('[data-foot="needs"] .lead'), new RegExp(`^Needs you ≥${live} \\?$`));
    });
  });

  it("does not let stale jobs drive the captains or the escalated path", async () => {
    const model = staleModel();
    model.stations.needs_you.jobs = model.stations.needs_you.jobs.filter((j) => j.stale_since);
    model.stations.chief_answer.jobs = [];
    model.today.answered = 0;
    await served(model, async (page) => {
      assert.equal(await page.$('.captain[data-state="blocked"]'), null);
      assert.equal(await page.getAttribute('.captain[data-role="chief"]', "data-state"), "idle");
      assert.equal(await page.getAttribute('[data-return="escalated"]', "data-occupied"), "false");
    });
  });

  it("reads ≥0 ? when only stale jobs are held", async () => {
    const model = staleModel();
    model.stations.needs_you.jobs = model.stations.needs_you.jobs.filter((j) => j.stale_since);
    await served(model, async (page) => {
      assert.equal(await page.textContent('[data-meta="needs"]'), "Needs you ≥0 ?");
    });
  });

  it("marks stale jobs in the overflow list and the job panel", async () => {
    const model = staleModel();
    const first = model.stations.intake.jobs[0];
    model.stations.intake.jobs = Array.from({ length: 7 }, (_, i) => ({ ...first, issue: 500 + i }));
    await served(model, async (page) => {
      await page.click('[data-more="intake"]');
      const notes = await page.$$eval("#panel .row .stale-note", (els) => els.map((e) => e.textContent));
      assert.equal(notes.length, 7);
      assert.ok(notes.every((n) => /^stale \d+[sm] ago$/.test(n)), `${notes}`);
      await page.click("#panel .row");
      assert.match(await page.textContent("#panel .facts"), /Stalestale, last seen \d+[sm] ago/);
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
