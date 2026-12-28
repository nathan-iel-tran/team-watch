import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { Fake } from "./fake.mjs";
import { QUESTION, once, snapshot } from "./fixtures.mjs";
import { contrasts } from "./paint.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

const text = (page, selector) => page.textContent(selector);
const rows = (page) =>
  page.$$eval('[data-station="needs_you"] .need', (els) =>
    els.map((e) => ({
      job: e.querySelector("[data-job]").dataset.job,
      title: e.querySelector(".need-title")?.textContent ?? null,
      reason: e.querySelector(".reason")?.textContent ?? null,
    })),
  );
const focused = (page) =>
  page.evaluate(() => {
    const a = document.activeElement;
    return a.dataset.job ? `job ${a.dataset.job}` : a.id || a.tagName.toLowerCase();
  });

describe("the Needs you count in the top bar and the tab title", () => {
  it("leads the bar, in vermillion, inside the first 390x844 screen", async () => {
    const { page, context } = await open(browser, snapshot("healthy").url, { width: 390, height: 844 });
    assert.equal(await text(page, '[data-meta="needs"]'), "Needs you 3");
    assert.equal(await page.getAttribute('[data-meta="needs"]', "data-hot"), "true");
    assert.equal(await page.$eval("#meta", (e) => e.firstElementChild.dataset.meta), "needs");
    const box = await page.locator('[data-meta="needs"]').boundingBox();
    assert.ok(box.y >= 0 && box.y + box.height <= 844, `bar count at y ${box.y}`);
    const colour = await page.$eval('[data-meta="needs"]', (e) => getComputedStyle(e).color);
    const vermillion = await page.evaluate(() => {
      const probe = document.createElement("i");
      probe.style.color = "var(--shu-text)";
      document.body.append(probe);
      const value = getComputedStyle(probe).color;
      probe.remove();
      return value;
    });
    assert.equal(colour, vermillion);
    await context.close();
  });

  it("puts the count in the tab title", async () => {
    const { page, context } = await open(browser, snapshot("healthy").url);
    assert.equal(await page.title(), "(3) team-watch");
    await context.close();
  });

  it("reads zero in plain ink and leaves the title alone when nothing waits", async () => {
    const { page, context } = await open(browser, snapshot("empty").url);
    assert.equal(await text(page, '[data-meta="needs"]'), "Needs you 0");
    assert.equal(await page.getAttribute('[data-meta="needs"]', "data-hot"), "false");
    assert.equal(await page.title(), "team-watch");
    await context.close();
  });

  it("reads at least one with a question mark when GitHub is down", async () => {
    const { page, context } = await open(browser, snapshot("github-down").url);
    assert.equal(await text(page, '[data-meta="needs"]'), "Needs you ≥1 ?");
    assert.equal(await page.title(), "(≥1) team-watch");
    await context.close();
  });

  it("follows live updates", async () => {
    const model = once("healthy");
    const fake = new Fake("manual", model);
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`);
    try {
      await page.waitForSelector('[data-conn="live"]');
      assert.equal(await page.title(), "(3) team-watch");
      const next = structuredClone(model);
      next.stations.needs_you.jobs = [];
      next.needs_you_first = null;
      fake.send(next);
      await page.waitForFunction(() => document.title === "team-watch", null, { timeout: 10000 });
      assert.equal(await text(page, '[data-meta="needs"]'), "Needs you 0");
    } finally {
      await context.close();
      await fake.stop();
    }
  });

  for (const scheme of ["dark", "light"]) {
    for (const width of [1280, 390]) {
      it(`keeps the bar at AA contrast (${scheme}, ${width}px)`, async () => {
        const { page, context } = await open(browser, snapshot("stuck").url, { width, height: 844, scheme });
        const words = await contrasts(page, "#meta, #meta [data-meta]");
        assert.ok(words.length >= 4, `only ${words.length} words drawn`);
        for (const { text: word, ratio } of words) assert.ok(ratio >= 4.5, `"${word}" is ${ratio.toFixed(2)}:1`);
        await context.close();
      });
    }
  }
});

describe("Needs you first on a phone", () => {
  const tops = (page) =>
    page.evaluate(() => {
      const top = (s) => document.querySelector(s).getBoundingClientRect().top;
      return {
        needs: top('[data-station="needs_you"]'),
        strip: top(".captains"),
        intake: top('[data-station="intake"]'),
        dispatch: top('[data-station="dispatch"]'),
        shipped: top('[data-station="shipped"]'),
      };
    });

  it("draws Needs you above the strip and the stations at 390x844 when something waits", async () => {
    const { page, context } = await open(browser, snapshot("healthy").url, { width: 390, height: 844 });
    const at = await tops(page);
    assert.ok(at.needs < at.strip, `needs at ${at.needs}, strip at ${at.strip}`);
    assert.ok(at.needs < at.intake && at.needs < at.shipped, JSON.stringify(at));
    assert.ok(at.needs + 100 < 844, `needs at ${at.needs}`);
    await context.close();
  });

  it("moves Needs you in the page order too, so Tab reaches its jobs before the stations", async () => {
    const { page, context } = await open(browser, snapshot("healthy").url, { width: 390, height: 844 });
    const first = await page.$eval(".board", (b) => b.firstElementChild.dataset.station);
    assert.equal(first, "needs_you");
    await page.keyboard.press("Tab");
    const stop = await page.evaluate(() => document.activeElement.closest("[data-station]")?.dataset.station);
    assert.equal(stop, "needs_you");
    await context.close();
  });

  it("keeps focus on a Needs you job when the page crosses 600px either way", async () => {
    const { page, context } = await open(browser, snapshot("healthy").url, { width: 390, height: 844 });
    await page.keyboard.press("Tab");
    const job = await page.evaluate(() => document.activeElement.dataset.job);
    assert.ok(job, "Tab should land on a job pill");
    const held = () => page.evaluate(() => document.activeElement.dataset.job ?? null);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.waitForFunction(() => document.querySelector(".board").firstElementChild.dataset.station !== "needs_you");
    assert.equal(await held(), job);
    await page.setViewportSize({ width: 390, height: 844 });
    await page.waitForFunction(() => document.querySelector(".board").firstElementChild.dataset.station === "needs_you");
    assert.equal(await held(), job);
    await context.close();
  });

  it("puts Needs you back in the flow line when the page widens", async () => {
    const { page, context } = await open(browser, snapshot("healthy").url, { width: 390, height: 844 });
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.waitForFunction(() => document.querySelector(".board").firstElementChild.dataset.station !== "needs_you");
    const at = await tops(page);
    assert.ok(at.strip < at.intake && at.intake < at.needs, JSON.stringify(at));
    await context.close();
  });

  it("draws an unknown Needs you with no jobs above the strip at 390x844", async () => {
    const model = once("github-down");
    model.stations.needs_you.jobs = [];
    const fake = new Fake("manual", model);
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, { width: 390, height: 844 });
    try {
      await page.waitForSelector('[data-conn="live"]');
      assert.equal(await page.getAttribute('[data-station="needs_you"]', "data-state"), "unknown");
      assert.equal(await page.$$eval('[data-station="needs_you"] [data-job]', (e) => e.length), 0);
      assert.equal(await page.$eval(".board", (b) => b.firstElementChild.dataset.station), "needs_you");
      const at = await tops(page);
      assert.ok(at.needs < at.strip, JSON.stringify(at));
    } finally {
      await context.close();
      await fake.stop();
    }
  });

  it("leaves Needs you in the flow line when nothing waits", async () => {
    const { page, context } = await open(browser, snapshot("empty").url, { width: 390, height: 844 });
    const at = await tops(page);
    assert.ok(at.strip < at.intake, JSON.stringify(at));
    assert.ok(at.dispatch < at.needs, JSON.stringify(at));
    await context.close();
  });

  it("keeps the desktop order when something waits", async () => {
    const { page, context } = await open(browser, snapshot("healthy").url, { width: 1440, height: 900 });
    const at = await tops(page);
    assert.ok(at.strip < at.intake && at.intake < at.needs, JSON.stringify(at));
    await context.close();
  });
});

describe("what a Needs you row says", () => {
  const { url } = snapshot("healthy");

  it("shows the title and the engineer's question, and never the label name", async () => {
    const { page, context } = await open(browser, url);
    const byJob = Object.fromEntries((await rows(page)).map((r) => [r.job, r]));
    assert.deepEqual(byJob["example-owner/app#7"], {
      job: "example-owner/app#7",
      title: "Pick the hero image",
      reason: QUESTION,
    });
    assert.deepEqual(byJob["example-owner/web#13"], {
      job: "example-owner/web#13",
      title: "Rotate the signing key",
      reason: null,
    });
    assert.deepEqual(byJob["example-owner/web#6"], { job: "example-owner/web#6", title: "title unavailable", reason: "tests red" });
    const all = await text(page, '[data-station="needs_you"]');
    assert.ok(!/needs-human/.test(all) && !/\bquestion\b/.test(all), all);
    await context.close();
  });

  it("names the first job by its title in the footer", async () => {
    const { page, context } = await open(browser, url);
    assert.equal(await text(page, '[data-foot="needs"]'), "Needs you 3 · web #13 · Rotate the signing key");
    await context.close();
  });

  it("shows the whole question in the panel", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="needs_you"] [data-job="example-owner/app#7"]');
    const panel = await text(page, "#panel");
    assert.ok(panel.includes(QUESTION), panel);
    await context.close();
  });

  it("shows a long question whole in the row and keeps one line for a long title", async () => {
    const model = once("healthy");
    const first = model.stations.needs_you.jobs.find((j) => j.issue === 7);
    first.title = "T".repeat(300);
    first.question = `${"Compare the two layouts and answer in the thread. ".repeat(12)}Then close the issue.`;
    const fake = new Fake("manual", model);
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, { width: 390, height: 844 });
    try {
      await page.waitForSelector('[data-conn="live"]');
      const sizes = await page.$eval('[data-job="example-owner/app#7"]', (pill) => {
        const need = pill.closest(".need");
        const height = (sel) => need.querySelector(sel).getBoundingClientRect().height;
        const line = Number.parseFloat(getComputedStyle(need.querySelector(".reason")).lineHeight);
        const reason = need.querySelector(".reason");
        return {
          title: height(".need-title"),
          reason: height(".reason"),
          full: reason.scrollHeight,
          clamp: getComputedStyle(reason).webkitLineClamp,
          line,
          wide: document.documentElement.scrollWidth,
        };
      });
      assert.ok(sizes.title < sizes.line * 1.6 + 8, `title is ${sizes.title}px tall`);
      assert.equal(sizes.clamp, "none");
      assert.ok(sizes.reason > sizes.line * 3, `reason is ${sizes.reason}px tall`);
      assert.ok(sizes.full <= sizes.reason + 1, `reason shows ${sizes.reason} of ${sizes.full}px`);
      assert.ok(sizes.wide <= 390, `page is ${sizes.wide}px wide`);
    } finally {
      await context.close();
      await fake.stop();
    }
  });

  it("lists twelve jobs with no +n", async () => {
    const { page, context } = await open(browser, snapshot("needs-12").url);
    assert.equal((await rows(page)).length, 12);
    assert.equal(await page.$$eval('[data-station="needs_you"] .more', (e) => e.length), 0);
    assert.equal(await text(page, '[data-station="needs_you"] .count'), "12");
    await context.close();
  });
});

describe("stuck work", () => {
  const { url } = snapshot("stuck");
  const card = (n) => `.card[data-job="example-owner/${n}"]`;

  it("marks a dead process with a Stuck tag and when it started", async () => {
    const { page, context } = await open(browser, url);
    const gone = card("app#51");
    assert.equal(await page.getAttribute(gone, "data-stuck"), "process_gone");
    assert.equal(await text(page, `${gone} .stuck-tag`), "Stuck");
    assert.equal(await text(page, `${gone} .run`), "Stuck process gone · started 28m ago");
    await context.close();
  });

  it("marks a run past max_run_minutes with its time and the limit", async () => {
    const { page, context } = await open(browser, url);
    const over = card("web#52");
    assert.equal(await page.getAttribute(over, "data-stuck"), "overrun");
    assert.equal(await text(page, `${over} .run`), "Stuck 2h 58m · over 90m limit");
    await context.close();
  });

  it("leaves a young run plain", async () => {
    const { page, context } = await open(browser, url);
    const young = card("worker#53");
    assert.equal(await page.getAttribute(young, "data-stuck"), null);
    assert.equal(await page.$$eval(`${young} .stuck-tag`, (e) => e.length), 0);
    assert.equal(await text(page, `${young} .run`), "19m");
    await context.close();
  });

  it("marks a failed CI at review and leaves a passed, reviewed PR alone", async () => {
    const { page, context } = await open(browser, url);
    const caption = (n) => `[data-station="review"] .unit:has([data-job="example-owner/web#${n}"]) .caption`;
    assert.equal(await text(page, caption(54)), "Stuck CI failed · not reviewed · 3h ago");
    assert.equal(await text(page, caption(55)), "CI passed · REVIEWED");
    assert.equal(await page.$$eval('[data-station="review"] .caption.stuck', (e) => e.length), 1);
    await context.close();
  });

  it("counts the stuck jobs in the bar and shows nothing when none are", async () => {
    const { page, context } = await open(browser, url);
    assert.equal(await text(page, '[data-meta="stuck"]'), "Stuck 3");
    await context.close();
    const quiet = await open(browser, snapshot("healthy").url);
    assert.equal(await text(quiet.page, '[data-meta="stuck"]'), "");
    await quiet.context.close();
  });

  it("draws it in full ink, not grey and not vermillion", async () => {
    const { page, context } = await open(browser, url);
    const colours = await page.evaluate(() => {
      const colour = (sel) => getComputedStyle(document.querySelector(sel)).color;
      const probe = document.createElement("i");
      probe.style.color = "var(--shu-text)";
      document.body.append(probe);
      const vermillion = getComputedStyle(probe).color;
      probe.remove();
      return {
        ink: colour(".board"),
        vermillion,
        card: colour('.card[data-stuck="process_gone"] .stuck-text'),
        caption: colour(".caption.stuck"),
        plain: colour('[data-job="example-owner/web#55"] ~ .caption'),
        bar: colour('[data-meta="stuck"]'),
      };
    });
    assert.equal(colours.card, colours.ink);
    assert.equal(colours.caption, colours.ink);
    assert.equal(colours.bar, colours.ink);
    assert.notEqual(colours.plain, colours.ink);
    assert.notEqual(colours.card, colours.vermillion);
    await context.close();
  });

  it("explains it in the panel", async () => {
    const { page, context } = await open(browser, url);
    await page.click(card("app#51"));
    assert.match(await text(page, "#panel"), /Stuckprocess gone, started 28m ago/);
    await context.close();
  });

  for (const scheme of ["dark", "light"]) {
    for (const width of [1280, 390]) {
      it(`keeps every stuck text at AA contrast (${scheme}, ${width}px)`, async () => {
        const { page, context } = await open(browser, url, { width, height: 844, scheme });
        const words = await contrasts(page, ".stuck-tag, .stuck-text, .caption.stuck, .card[data-stuck] .run");
        assert.ok(words.length >= 4, `only ${words.length} words drawn`);
        for (const { text: word, ratio } of words) assert.ok(ratio >= 4.5, `"${word}" is ${ratio.toFixed(2)}:1`);
        await context.close();
      });
    }
  }

  it("ticks the age of a stuck job with the clock", async () => {
    const model = once("stuck");
    const gone = model.stations.engineers.slots.find((s) => s.job.issue === 51);
    gone.job.stuck.since = "2026-12-16T20:31:20Z";
    const fake = new Fake("manual", model);
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, { fakeClock: true });
    try {
      await page.waitForSelector('[data-conn="live"]');
      const age = () => text(page, `${card("app#51")} [data-ago]`);
      assert.equal(await age(), "28m ago");
      await page.clock.fastForward(20000);
      assert.equal(await age(), "29m ago");
    } finally {
      await context.close();
      await fake.stop();
    }
  });
});

describe("Esc and Enter in the filter box", () => {
  const { url } = snapshot("healthy");

  it("return focus to the Filter button after it opened the box", async () => {
    const { page, context } = await open(browser, url);
    await page.click("#filter-button");
    assert.equal(await focused(page), "filter");
    await page.keyboard.type("app");
    await page.keyboard.press("Escape");
    assert.equal(await page.$eval("#filter", (e) => e.hidden), true);
    assert.equal(await focused(page), "filter-button");
    await page.keyboard.press("Enter");
    assert.equal(await focused(page), "filter");
    await page.keyboard.press("Enter");
    assert.equal(await focused(page), "filter-button");
    await context.close();
  });

  it("return focus to the board after / from the page", async () => {
    const { page, context } = await open(browser, url);
    await page.keyboard.press("/");
    await page.keyboard.press("Escape");
    assert.equal(await focused(page), "main");
    await page.keyboard.press("/");
    await page.keyboard.type("web");
    await page.keyboard.press("Enter");
    assert.equal(await focused(page), "main");
    await page.keyboard.press("ArrowRight");
    assert.equal(await page.$$eval('[data-job][data-selected="true"]', (e) => e.length > 0), true);
    await context.close();
  });

  it("return focus to the job that had it when / was pressed", async () => {
    const { page, context } = await open(browser, url);
    await page.focus('[data-station="review"] [data-job]');
    await page.keyboard.press("/");
    await page.keyboard.press("Escape");
    assert.equal(await focused(page), "job example-owner/web#4");
    await context.close();
  });

  it("hand the next Tab to the job after the one that had focus when / was pressed", async () => {
    const busy = snapshot("busy").url;
    const { page, context } = await open(browser, busy, { width: 390, height: 844 });
    const tabsPastScrollableStrip = 7;
    for (let i = 0; i < tabsPastScrollableStrip; i++) await page.keyboard.press("Tab");
    const before = await focused(page);
    assert.match(before, /^job /);
    await page.keyboard.press("/");
    await page.keyboard.type("app");
    await page.keyboard.press("Escape");
    assert.equal(await focused(page), before);
    await page.keyboard.press("Tab");
    assert.notEqual(await focused(page), "body");
    await page.keyboard.press("Shift+Tab");
    assert.equal(await focused(page), before);
    await context.close();
  });

  it("return focus to the selected job when the control that had it is gone", async () => {
    const healthy = once("healthy");
    const fake = new Fake("manual", healthy);
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`);
    try {
      await page.waitForSelector('[data-conn="live"]');
      await page.click('[data-station="intake"] [data-job]');
      const selected = await page.$eval('[data-job][data-selected="true"]', (e) => e.dataset.job);
      await page.focus('[data-station="review"] [data-job]');
      await page.keyboard.press("/");
      const next = structuredClone(healthy);
      next.stations.review.jobs = [];
      fake.send(next);
      await page.waitForFunction(() => !document.querySelector('[data-station="review"] [data-job]'), null, {
        timeout: 10000,
      });
      await page.keyboard.press("Escape");
      assert.equal(await focused(page), `job ${selected}`);
    } finally {
      await context.close();
      await fake.stop();
    }
  });

  it("never leave focus on the document body", async () => {
    const { page, context } = await open(browser, url);
    for (const open of [() => page.keyboard.press("/"), () => page.click("#filter-button")]) {
      await open();
      await page.keyboard.press("Escape");
      assert.notEqual(await focused(page), "body");
    }
    await context.close();
  });
});
