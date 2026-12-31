import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { Fake } from "./fake.mjs";
import { once, SCHEDULE_ERROR, TICK_REASON } from "./fixtures.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

async function served(model, mode, body, options) {
  const fake = new Fake(mode, model);
  const port = await fake.listen();
  const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, options);
  try {
    await body(page, fake);
  } finally {
    await context.close();
    await fake.stop();
  }
}

const live = (page) => page.waitForSelector('[data-conn="live"]');
const text = (page, selector) => page.textContent(selector);

describe("unknown values are never drawn as known ones", () => {
  it("shows unknown review, CI, answered count, tick time and librarian date as ?", async () => {
    const model = once("healthy");
    model.stations.review.jobs[0].ci = "unknown";
    model.stations.review.jobs[0].reviewed = null;
    model.header.next_tick = null;
    model.header.next_tick_reason = null;
    model.today.answered = null;
    model.stations.librarian = { state: "unknown", error: "no librarian record", last: "2026-12-16" };
    await served(model, "manual", async (page) => {
      await live(page);
      assert.equal(await text(page, '[data-station="review"] .caption'), "CI ? · review ?");
      assert.equal(await text(page, '[data-meta="tick"]'), "next tick ?");
      assert.match(await text(page, "#panel .panel-title + .caption"), /^tick time unknown · /);
      assert.equal(await text(page, '[data-station="chief_answer"] .note'), "? answered today");
      assert.equal(await text(page, '[data-foot="today"]'), "Today 1 shipped · 0 merged by hand · 1 failed · ? answered");
      assert.match(await text(page, '[data-station="librarian"] .note'), /last \?$/);
    });
  });

  it("says why the next tick is unknown under the question mark", async () => {
    const model = once("tick-unknown");
    assert.equal(model.header.next_tick, null);
    assert.equal(model.header.next_tick_reason, TICK_REASON);
    await served(model, "manual", async (page) => {
      await live(page);
      assert.equal(await text(page, '[data-meta="tick"]'), "next tick ?");
      assert.match(await text(page, "#panel .panel-title + .caption"), new RegExp(`^${TICK_REASON} · `));
    });
  });

  it("points to the banner for a failed schedule and shows its error once", async () => {
    const model = once("schedule-down");
    assert.equal(model.header.next_tick, null);
    assert.equal(model.header.next_tick_reason, null);
    assert.ok(model.sources.schedule.error.includes(SCHEDULE_ERROR), model.sources.schedule.error);
    await served(model, "manual", async (page) => {
      await live(page);
      assert.equal(await text(page, '[data-meta="tick"]'), "next tick ?");
      assert.ok((await text(page, "#panel .panel-title + .caption")).startsWith("Schedule failed, reason at the top · "));
      const all = await page.evaluate(() => document.body.innerText);
      assert.equal(all.split(SCHEDULE_ERROR).length - 1, 1, all);
    });
  });

  it("shows known review and CI states in words", async () => {
    const model = once("healthy");
    model.stations.review.jobs[0].ci = "success";
    model.stations.review.jobs[0].reviewed = false;
    await served(model, "manual", async (page) => {
      await live(page);
      assert.equal(await text(page, '[data-station="review"] .caption'), "CI passed · not reviewed");
    });
  });

  it("says GitHub is failing when it has a last good time but the latest fetch failed", async () => {
    const model = once("healthy");
    model.sources.github = { ok: false, error: "HTTP 502", at: model.now };
    await served(model, "manual", async (page) => {
      await live(page);
      assert.match(await text(page, '[data-meta="github"]'), /failing$/);
    });
  });

  it("shows an unknown engineer run time as ? and never ticks it", async () => {
    const model = once("healthy");
    model.stations.engineers.slots[0].elapsed_s = null;
    await served(
      model,
      "manual",
      async (page) => {
        await live(page);
        assert.equal(await text(page, ".card .elapsed"), "?");
        await page.clock.fastForward(20000);
        assert.equal(await text(page, ".card .elapsed"), "?");
      },
      { fakeClock: true },
    );
  });

  it("shows an unknown engineer run time as ? in the panel too and never ticks it", async () => {
    const model = once("healthy");
    model.stations.engineers.slots[0].elapsed_s = null;
    await served(
      model,
      "manual",
      async (page) => {
        await live(page);
        await page.click(".card");
        assert.equal(await text(page, "#panel .elapsed"), "?");
        assert.equal(await page.$$eval("#panel [data-elapsed]", (e) => e.length), 0);
        await page.clock.fastForward(20000);
        assert.equal(await text(page, "#panel .elapsed"), "?");
      },
      { fakeClock: true },
    );
  });

  it("wraps source errors in full instead of cutting them off", async () => {
    const model = once("github-down");
    model.sources.github.error = "x".repeat(400);
    await served(model, "manual", async (page) => {
      await live(page);
      const line = await page.$eval("#notes .source", (n) => [n.scrollWidth, n.clientWidth, n.scrollHeight, n.clientHeight]);
      assert.ok(line[0] <= line[1] && line[2] <= line[3], `note is clipped ${line}`);
    }, { width: 390, height: 844 });
  });

  it("rebuilds the notes only when their text changes", async () => {
    const model = once("github-down");
    await served(model, "manual", async (page, fake) => {
      await live(page);
      await page.$eval("#notes .source", (n) => (n.dataset.mark = "same node"));
      fake.send(model);
      const later = structuredClone(model);
      later.today.answered = 7;
      fake.send(later);
      await page.waitForFunction(() => document.querySelector('[data-foot="today"]').textContent.includes("7 answered"));
      assert.equal(await page.$eval("#notes .source", (n) => n.dataset.mark), "same node");
    });
  });
});

describe("a stream that never speaks", () => {
  it("says so after 30 s instead of staying connecting", async () => {
    await served(
      once("healthy"),
      "hang",
      async (page) => {
        await page.clock.fastForward(20000);
        assert.equal(await page.getAttribute("[data-conn]", "data-conn"), "connecting");
        await page.clock.fastForward(12000);
        await page.waitForSelector('[data-conn="disconnected"]');
        assert.match(await text(page, "#notes"), /event stream went silent/);
      },
      { fakeClock: true },
    );
  });

  it("keeps the reason it went silent when the retry is refused at once", async () => {
    await served(
      once("healthy"),
      "silent",
      async (page, fake) => {
        await live(page);
        fake.mode = "refuse";
        await page.clock.fastForward(32000);
        await page.waitForSelector('[data-conn="disconnected"]');
        for (let step = 0; fake.eventRequests < 3; step++) {
          assert.ok(step < 15, `the refusal never led to a retry (${fake.eventRequests} stream requests)`);
          await page.clock.fastForward(1000);
          await new Promise((done) => setTimeout(done, 50));
        }
        assert.match(await text(page, "#notes"), /event stream went silent/);
      },
      { fakeClock: true },
    );
  });

  it("keeps retrying a refused stream and goes live when it answers", async () => {
    await served(
      once("healthy"),
      "refuse",
      async (page, fake) => {
        await page.waitForSelector('[data-conn="disconnected"]');
        fake.mode = "manual";
        await page.clock.fastForward(4000);
        await page.waitForSelector('[data-conn="live"]');
      },
      { fakeClock: true },
    );
  });

  it("does not call a live stream silent at 28 s", async () => {
    await served(
      once("healthy"),
      "silent",
      async (page, fake) => {
        await live(page);
        fake.mode = "hang";
        await page.clock.fastForward(28000);
        assert.equal(await page.getAttribute("[data-conn]", "data-conn"), "live");
        await page.clock.fastForward(4000);
        await page.waitForSelector('[data-conn="disconnected"]');
      },
      { fakeClock: true },
    );
  });

  it("freezes every clock while disconnected", async () => {
    await served(
      once("healthy"),
      "silent",
      async (page, fake) => {
        await live(page);
        fake.mode = "hang";
        await page.clock.fastForward(40000);
        await page.waitForSelector('[data-conn="disconnected"]');
        const read = () =>
          page.$$eval("[data-elapsed], [data-countdown], [data-ago], [data-since]", (els) => els.map((e) => e.textContent));
        const before = await read();
        assert.ok(before.length >= 3, `clocks found: ${before}`);
        await page.clock.fastForward(60000);
        assert.deepEqual(await read(), before);
      },
      { fakeClock: true },
    );
  });
});
