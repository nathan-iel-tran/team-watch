import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { Fake } from "./fake.mjs";
import { once, snapshot } from "./fixtures.mjs";
import { selected, panelText, serving, push, active } from "./interaction.helpers.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

describe("Enter on the open panel's anchor", () => {
  it("reaches the panel from the keys view", async () => {
    const { page, context } = await open(browser, snapshot("healthy").url);
    await page.keyboard.press("?");
    assert.match(await panelText(page), /Keys/);
    await page.keyboard.press("Enter");
    assert.equal(await active(page), "panel");
    await context.close();
  });

  it("reaches the panel from the +n whose list is open", async () => {
    const { page, context } = await open(browser, snapshot("busy").url);
    await page.click('[data-station="intake"] .more');
    await page.focus('[data-station="intake"] .more');
    await page.keyboard.press("Enter");
    assert.equal(await active(page), "panel");
    assert.equal(await page.$$eval("#panel [data-list-job]", (e) => e.length), 9);
    await context.close();
  });
});

describe("focus when the control that had it disappears", () => {
  const model = once("healthy");
  const clone = () => structuredClone(model);

  const applied = (page, fake, next) => push(page, fake, next, 7);

  it("parks focus on the panel when a board control leaves while the panel is open", async () => {
    await serving(browser, clone(), async ({ page, fake }) => {
      await page.click('[data-station="review"] [data-job]');
      await page.focus('[data-station="shipped"] [data-job]');
      const next = clone();
      next.stations.shipped.jobs = [];
      await applied(page, fake, next);
      assert.equal(await page.$$eval('[data-station="shipped"] [data-job]', (e) => e.length), 0);
      assert.equal(await active(page), "panel");
    });
  });

  it("follows a focused job to the +n of the station it moved to when it has no pill there", async () => {
    await serving(browser, clone(), async ({ page, fake }) => {
      await page.focus('[data-station="review"] [data-job]');
      const next = clone();
      const [job] = next.stations.review.jobs.splice(0, 1);
      const filler = (n) => ({ ...structuredClone(next.stations.shipped.jobs[0]), issue: 200 + n });
      next.stations.shipped.jobs.push(...[1, 2, 3, 4, 5].map(filler), job);
      await applied(page, fake, next);
      assert.equal(await page.$$eval('[data-station="review"] [data-job]', (e) => e.length), 0);
      assert.equal(await page.$$eval(`[data-job="${job.repo}#${job.issue}"]`, (e) => e.length), 0);
      assert.equal(await active(page), "more shipped");
    });
  });

  it("parks focus on the board when a focused job leaves the line and nothing is open", async () => {
    await serving(browser, clone(), async ({ page, fake }) => {
      await page.focus('[data-station="review"] [data-job]');
      const next = clone();
      next.stations.review.jobs = [];
      await applied(page, fake, next);
      assert.equal(await active(page), "main.board");
    });
  });

  it("lets the arrow keys take focus to a job and Enter reach the panel after focus parked on the board", async () => {
    await serving(browser, clone(), async ({ page, fake }) => {
      await page.focus('[data-station="review"] [data-job]');
      const next = clone();
      next.stations.review.jobs = [];
      await applied(page, fake, next);
      assert.equal(await active(page), "main.board");
      await page.keyboard.press("ArrowRight");
      assert.deepEqual(await selected(page), ["example-owner/app#10"]);
      assert.equal(await active(page), "job example-owner/app#10");
      await page.keyboard.press("Enter");
      assert.equal(await active(page), "panel");
    });
  });

  it("parks focus on the board, not the page, when the +n it should return to is gone", async () => {
    const busy = once("busy");
    await serving(browser, busy, async ({ page, fake }) => {
      await page.click('[data-station="intake"] .more');
      await page.focus('#panel [data-list-job="example-owner/app#100"]');
      const next = structuredClone(busy);
      next.stations.intake.jobs = next.stations.intake.jobs.slice(0, 5);
      await applied(page, fake, next);
      assert.equal(await page.$$eval('[data-station="intake"] .more', (e) => e.length), 0);
      assert.equal(await active(page), "button.row");
      await page.keyboard.press("Escape");
      assert.equal(await page.getAttribute("#panel", "data-open"), "false");
      assert.equal(await active(page), "main.board");
    });
  });
});

describe("live updates", () => {
  const model = once("healthy");
  const clone = () => structuredClone(model);

  async function session(body, size) {
    const fake = new Fake("manual", model);
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, size);
    try {
      await page.waitForSelector('[data-conn="live"]');
      await body({ page, fake, context });
    } finally {
      await context.close();
      await fake.stop();
    }
  }

  const recordAnimations = (page) =>
    page.evaluate(() => {
      const calls = [];
      const original = Element.prototype.animate;
      Element.prototype.animate = function animate(keyframes, options) {
        calls.push({ job: this.dataset.job, duration: options.duration, keyframes: JSON.parse(JSON.stringify(keyframes)) });
        return original.call(this, keyframes, options);
      };
      window.__animateCalls = calls;
    });

  const animateCalls = (page) => page.evaluate(() => window.__animateCalls.splice(0));

  it("keeps selection, focus and the panel across updates", async () => {
    await session(async ({ page, fake }) => {
      await page.click('[data-station="review"] [data-job]');
      await page.focus('[data-station="shipped"] [data-job]');
      await push(page, fake, clone(), 7);
      assert.deepEqual(await selected(page), ["example-owner/web#4"]);
      assert.equal(await page.evaluate(() => document.activeElement.dataset.job), "example-owner/web#5");
      assert.match(await panelText(page), /example-owner\/web #4/);
    });
  });

  it("keeps an open overflow list and its scroll", async () => {
    const busy = once("busy");
    const fake = new Fake("manual", busy);
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, { height: 300 });
    try {
      await page.waitForSelector('[data-conn="live"]');
      await page.click('[data-station="intake"] .more');
      await page.$eval("#panel", (p) => (p.scrollTop = 40));
      const before = await page.$eval("#panel", (p) => p.scrollTop);
      assert.ok(before > 0, `the list cannot scroll (${before})`);
      await push(page, fake, busy, 7);
      assert.equal(await page.$$eval("#panel [data-list-job]", (e) => e.length), 9);
      assert.equal(await page.$eval("#panel", (p) => p.scrollTop), before);
    } finally {
      await context.close();
      await fake.stop();
    }
  });

  it("titles an open list that shrinks to one job in the singular", async () => {
    const busy = once("busy");
    await serving(browser, busy, async ({ page, fake }) => {
      await page.click('[data-station="intake"] .more');
      assert.match(await page.textContent("#panel .panel-title"), /· 9 jobs$/);
      const next = structuredClone(busy);
      next.stations.intake.jobs = next.stations.intake.jobs.slice(0, 1);
      await push(page, fake, next, 7);
      assert.match(await page.textContent("#panel .panel-title"), /· 1 job$/);
    });
  });

  it("keeps the panel scroll for the same job across an update and starts at the top for another", async () => {
    await session(
      async ({ page, fake }) => {
        await page.evaluate(() => document.fonts.ready);
        await page.click('[data-station="review"] [data-job]');
        await page.$eval("#panel", (p) => (p.scrollTop = 40));
        const before = await page.$eval("#panel", (p) => p.scrollTop);
        assert.ok(before > 0, `the panel cannot scroll (${before})`);
        await push(page, fake, clone(), 7);
        assert.equal(await page.$eval("#panel", (p) => p.scrollTop), before);
        await page.keyboard.press("ArrowRight");
        assert.deepEqual(await selected(page), ["example-owner/web#5"]);
        assert.match(await panelText(page), /example-owner\/web #5/);
        assert.equal(await page.$eval("#panel", (p) => p.scrollTop), 0);
      },
      { width: 844, height: 390 },
    );
  });

  it("animates only a job that changed station, even with reduced motion", async () => {
    await session(async ({ page, fake }) => {
      await page.emulateMedia({ reducedMotion: "reduce" });
      await recordAnimations(page);
      const next = clone();
      const [job] = next.stations.intake.jobs.splice(0, 1);
      next.stations.dispatch.jobs.push(job);
      await push(page, fake, next, 7);
      assert.equal(await page.$$eval('[data-station="dispatch"] [data-job="example-owner/app#10"]', (e) => e.length), 1);
      const [move, ...rest] = await animateCalls(page);
      assert.deepEqual(rest, []);
      assert.equal(move.job, "example-owner/app#10");
      assert.equal(move.duration, 400);
      assert.equal(move.keyframes.length, 2);
      const offset = String(move.keyframes[0].transform).match(/^translate\((-?[\d.]+)px, (-?[\d.]+)px\)$/);
      assert.ok(offset, `the job starts from its old place: ${JSON.stringify(move.keyframes)}`);
      assert.ok(Number(offset[1]) !== 0 || Number(offset[2]) !== 0, `the job starts where it already is: ${offset[0]}`);
      assert.deepEqual(move.keyframes[1], { transform: "none" });
      await page.waitForFunction(
        () => document.getAnimations().filter((a) => !a.effect?.target?.closest(".captains")).length === 0,
      );
      await push(page, fake, next, 8);
      assert.deepEqual(await animateCalls(page), [], "an unchanged update animates nothing");
    });
  });

  it("fades a new job in once and animates nothing else", async () => {
    await session(async ({ page, fake }) => {
      await recordAnimations(page);
      const next = clone();
      const arrival = { ...structuredClone(next.stations.intake.jobs[0]), issue: 77 };
      next.stations.intake.jobs.push(arrival);
      await push(page, fake, next, 7);
      assert.equal(await page.$$eval('[data-job="example-owner/app#77"]', (e) => e.length), 1);
      assert.deepEqual(await animateCalls(page), [
        { job: "example-owner/app#77", duration: 400, keyframes: [{ opacity: 0 }, { opacity: 1 }] },
      ]);
    });
  });

  it("does not take focus on an update while the panel is open and focus is nowhere", async () => {
    await session(async ({ page, fake }) => {
      await page.click('[data-station="review"] [data-job]');
      await page.click("h1");
      await push(page, fake, clone(), 7);
      assert.equal(await active(page), "body");
    });
  });

  it("leaves the scroll alone on an update while the sheet is open and the focused job is out of view", async () => {
    await session(
      async ({ page, fake }) => {
        await page.click('[data-station="intake"] [data-job]');
        await page.keyboard.press("Tab");
        await page.focus('[data-station="shipped"] [data-job]');
        await page.evaluate(() => window.scrollTo(0, 0));
        const before = await page.evaluate(() => window.scrollY);
        await push(page, fake, clone(), 7);
        assert.equal(await active(page), "job example-owner/web#5");
        assert.equal(await page.evaluate(() => window.scrollY), before);
      },
      { width: 390, height: 844 },
    );
  });

  it("keeps focus on the PR link in the panel across an update", async () => {
    await session(async ({ page, fake }) => {
      await page.click('[data-station="review"] [data-job]');
      await page.focus("#panel dd a");
      await push(page, fake, clone(), 7);
      assert.equal(await page.evaluate(() => document.activeElement.matches("#panel dd a")), true);
    });
  });

  it("parks focus on the panel when the control it was on goes away", async () => {
    await session(async ({ page, fake }) => {
      await page.click('[data-station="review"] [data-job]');
      await page.focus("#panel a.btn");
      const next = clone();
      next.stations.review.jobs = [];
      fake.send(next);
      await page.waitForFunction(() => !document.querySelector('[data-station="review"] [data-job]'));
      assert.equal(await active(page), "panel");
    });
  });

  it("says so when the selected job leaves the model", async () => {
    await session(async ({ page, fake }) => {
      await page.click('[data-station="intake"] [data-job]');
      const next = clone();
      next.stations.intake.jobs = [];
      fake.send(next);
      await page.waitForFunction(() => !document.querySelector('[data-station="intake"] [data-job]'));
      assert.match(await panelText(page), /no longer/);
      assert.deepEqual(await selected(page), []);
    });
  });
});
