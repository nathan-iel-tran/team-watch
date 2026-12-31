import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { Fake } from "./fake.mjs";
import { once, snapshot } from "./fixtures.mjs";
import { focused, text } from "./needs.helpers.mjs";
import { contrasts } from "./paint.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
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
