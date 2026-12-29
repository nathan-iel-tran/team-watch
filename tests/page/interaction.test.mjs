import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { Fake } from "./fake.mjs";
import { once, snapshot } from "./fixtures.mjs";
import { selected, panelText, pressed, serving, push, opens, active } from "./interaction-helpers.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

describe("selection and the detail panel", () => {
  const { url } = snapshot("healthy");

  it("selects a review job by click and shows its repo, title, PR, CI and REVIEWED", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="review"] [data-job]');
    assert.deepEqual(await selected(page), ["example-owner/web#4"]);
    const text = await panelText(page);
    assert.match(text, /example-owner\/web #4/);
    assert.match(text, /Station\s*Review/);
    assert.match(text, /CI\s*CI running/);
    assert.match(text, /Reviewed\s*REVIEWED/);
    const link = await page.$eval("#panel a.btn", (a) => [a.href, a.rel, a.target, a.textContent]);
    assert.equal(await page.$eval('#panel dd a[href]', (a) => a.href), "https://github.com/example-owner/web/pull/40");
    assert.deepEqual(link, [
      "https://github.com/example-owner/web/pull/40",
      "noopener noreferrer",
      "_blank",
      "Open PR",
    ]);
    assert.equal(await page.getAttribute("[data-conn]", "data-active"), "review");
    await context.close();
  });

  it("shows engineer details with the slot and the issue link", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="engineers"] [data-job]');
    const text = await panelText(page);
    assert.match(text, /Station\s*Engineer 1/);
    assert.match(text, /PR\s*not yet/);
    assert.equal(await page.$eval("#panel a[href]", (a) => a.textContent), "Open issue");
    await context.close();
  });

  it("moves with the arrow keys in loop order and wraps nowhere", async () => {
    const { page, context } = await open(browser, url);
    const order = [
      "example-owner/app#10",
      "example-owner/app#11",
      "example-owner/app#1",
      "example-owner/web#4",
      "example-owner/web#5",
      "example-owner/app#2",
    ];
    for (const key of order) {
      await page.keyboard.press("ArrowRight");
      assert.deepEqual(await selected(page), [key]);
    }
    const needs = await page.$$eval('[data-station="needs_you"] [data-job]', (e) => e.map((x) => x.dataset.job));
    await page.keyboard.press("ArrowDown");
    assert.deepEqual(await selected(page), [needs[0]]);
    for (let i = 0; i < 20; i++) await page.keyboard.press("ArrowRight");
    assert.deepEqual(await selected(page), ["example-owner/app#3"], "handoff is last and the walk stops there");
    await page.keyboard.press("ArrowLeft");
    assert.deepEqual(await selected(page), [needs.at(-1)]);
    await page.keyboard.press("ArrowUp");
    assert.deepEqual(await selected(page), [needs.at(-2)]);
    await page.keyboard.press("Escape");
    await page.keyboard.press("ArrowRight");
    assert.deepEqual(await selected(page), ["example-owner/app#10"]);
    await page.keyboard.press("ArrowLeft");
    await page.keyboard.press("ArrowUp");
    assert.deepEqual(await selected(page), ["example-owner/app#10"], "the first job is the left edge and the walk stops there");
    await context.close();
  });

  it("Enter focuses the panel, Escape clears, ? lists the keys", async () => {
    const { page, context } = await open(browser, url);
    assert.deepEqual(await pressed(page), { on: [], unset: 0 });
    await page.keyboard.press("ArrowRight");
    assert.deepEqual(await pressed(page), { on: ["example-owner/app#10"], unset: 0 });
    await page.keyboard.press("Enter");
    assert.equal(await page.evaluate(() => document.activeElement.id), "panel");
    await page.keyboard.press("Escape");
    assert.deepEqual(await selected(page), []);
    assert.deepEqual(await pressed(page), { on: [], unset: 0 });
    await page.keyboard.press("?");
    const text = await panelText(page);
    for (const needle of ["Enter", "Esc", "o", "/", "?"]) assert.ok(text.includes(needle), needle);
    assert.ok(text.includes("clear the selection and panel, then the filter"), text);
    assert.ok(text.includes("Esc in the box clears the filter first"), text);
    await page.keyboard.press("?");
    assert.match(await panelText(page), /Up next/);
    await context.close();
  });

  it("Enter focuses the panel when the board background holds focus", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="review"] [data-job]');
    await page.click('[data-station="miner"] .note');
    assert.equal(await active(page), "main.board");
    await page.keyboard.press("Enter");
    assert.equal(await active(page), "panel");
    await context.close();
  });

  it("Esc clears the selection and panel first and the filter on a second press", async () => {
    const { page, context } = await open(browser, url);
    await page.keyboard.press("/");
    await page.keyboard.type("web");
    await page.keyboard.press("Enter");
    await page.keyboard.press("ArrowRight");
    assert.equal(await page.getAttribute("#panel", "data-open"), "true");
    await page.keyboard.press("Escape");
    assert.equal(await page.getAttribute("#panel", "data-open"), "false");
    assert.equal(await page.inputValue("#filter"), "web");
    await page.keyboard.press("Escape");
    assert.equal(await page.inputValue("#filter"), "");
    assert.equal(await page.$$eval('[data-dim="true"]', (e) => e.length), 0);
    await context.close();
  });

  it("Esc in the filter box clears the filter first and leaves the selection and panel", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="review"] [data-job]');
    await page.keyboard.press("/");
    await page.keyboard.type("app");
    assert.equal(await page.inputValue("#filter"), "app");
    await page.keyboard.press("Escape");
    assert.equal(await page.$eval("#filter", (e) => e.hidden), true);
    assert.equal(await page.inputValue("#filter"), "");
    assert.equal(await page.getAttribute("#panel", "data-open"), "true");
    assert.deepEqual(await selected(page), ["example-owner/web#4"]);
    await context.close();
  });

  it("o opens the PR, else the issue, in a new tab", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="review"] [data-job]');
    assert.equal(await opens(context, page, () => page.keyboard.press("o")), "https://github.com/example-owner/web/pull/40");
    await page.click('[data-station="intake"] [data-job]');
    assert.equal(await opens(context, page, () => page.keyboard.press("o")), "https://github.com/example-owner/app/issues/10");
    await context.close();
  });

  it("opens one tab for a held o, not one per key repeat", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="review"] [data-job]');
    await page.evaluate(() => {
      window.__opened = [];
      window.open = (target) => window.__opened.push(target);
    });
    await page.keyboard.press("o");
    for (let i = 0; i < 5; i++) {
      await page.evaluate(() =>
        document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key: "o", repeat: true, bubbles: true })),
      );
    }
    assert.deepEqual(await page.evaluate(() => window.__opened), ["https://github.com/example-owner/web/pull/40"]);
    await context.close();
  });

  it("/ filters by repo, skips the dimmed jobs and Escape clears", async () => {
    const { page, context } = await open(browser, url);
    await page.keyboard.press("/");
    assert.equal(await page.evaluate(() => document.activeElement.id), "filter");
    await page.keyboard.type("web");
    const dimmed = await page.$$eval('[data-job][data-dim="true"]', (e) => e.map((x) => x.dataset.repo));
    assert.ok(dimmed.length > 0 && dimmed.every((r) => !r.includes("web")), `${dimmed}`);
    await page.keyboard.press("Escape");
    assert.equal(await page.$$eval('[data-dim="true"]', (e) => e.length), 0);
    assert.equal(await page.inputValue("#filter"), "");
    await page.keyboard.press("/");
    await page.keyboard.type("web");
    await page.keyboard.press("Enter");
    await page.keyboard.press("ArrowRight");
    assert.ok((await selected(page))[0].includes("/web#"));
    await context.close();
  });
});

describe("hostile text", () => {
  const { url } = snapshot("hostile");

  it("shows the title as text and never links or opens a javascript: PR", async () => {
    const { page, context, problems } = await open(browser, url);
    await page.click('[data-station="engineers"] [data-job]');
    assert.ok((await panelText(page)).includes("<img src=x onerror=alert(1)>"));
    assert.equal(await page.$$eval("#panel img", (e) => e.length), 0);
    assert.ok((await panelText(page)).includes("javascript:alert(1)"));
    assert.equal(await page.$$eval('[href^="javascript" i]', (e) => e.length), 0);
    assert.equal(await page.$eval("#panel a[href]", (a) => a.textContent), "Open issue");
    assert.equal(
      await opens(context, page, () => page.keyboard.press("o")),
      "https://github.com/example-owner/app/issues/31",
    );
    await page.click('[data-job="example-owner/app#33"]');
    assert.ok((await panelText(page)).includes("https://github.com.evil.example/x/y/pull/1"));
    assert.equal(await page.$$eval('#panel a[href*="evil"]', (e) => e.length), 0);
    assert.equal(
      await opens(context, page, () => page.keyboard.press("o")),
      "https://github.com/example-owner/app/issues/33",
    );
    await page.click('[data-station="intake"] [data-job]');
    assert.ok((await panelText(page)).includes("</script><script>alert(1)</script>"));
    assert.deepEqual(problems, []);
    await context.close();
  });
});

describe("overflow", () => {
  const { url } = snapshot("busy");

  it("lists every job of the station in the panel and selects from the list", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="intake"] .more');
    assert.equal(await page.$$eval("#panel [data-list-job]", (e) => e.length), 9);
    await page.click('#panel [data-list-job="example-owner/app#105"]');
    assert.deepEqual(await selected(page), []);
    assert.match(await panelText(page), /example-owner\/app #105/);
    await context.close();
  });

  it("says the title is unavailable in a list row as it does in the job view", async () => {
    const busy = once("busy");
    busy.stations.intake.jobs[6].title = null;
    await serving(browser, busy, async ({ page }) => {
      await page.click('[data-station="intake"] .more');
      const key = `${busy.stations.intake.jobs[6].repo}#${busy.stations.intake.jobs[6].issue}`;
      const row = `#panel [data-list-job="${key}"]`;
      assert.equal(await page.$eval(`${row} .row-title`, (e) => e.textContent), "Title unavailable");
      await page.click(row);
      assert.equal(await page.textContent("#panel .job-title"), "Title unavailable");
    });
  });

  it("drops the selection when the list opens, so the board and o agree with the panel", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="intake"] [data-job]');
    assert.equal((await selected(page)).length, 1);
    await page.evaluate(() => {
      window.__opened = [];
      window.open = (target) => window.__opened.push(target);
    });
    await page.click('[data-station="intake"] .more');
    assert.deepEqual(await selected(page), []);
    await page.keyboard.press("o");
    assert.deepEqual(await page.evaluate(() => window.__opened), []);
    await context.close();
  });
});

describe("a repo name that a plain selector cannot hold", () => {
  it("still paints, selects and focuses its job without a page error", async () => {
    const model = once("healthy");
    model.stations.intake.jobs[0].repo = "example-owner/odd\nrepo";
    const fake = new Fake("manual", model);
    const port = await fake.listen();
    const { page, context, problems } = await open(browser, `http://127.0.0.1:${port}/`);
    try {
      await page.waitForSelector('[data-conn="live"]');
      await page.click('[data-station="intake"] [data-job]');
      assert.deepEqual(await selected(page), ["example-owner/odd\nrepo#10"]);
      assert.match(await panelText(page), /example-owner\/odd\nrepo #10/);
      assert.equal(await active(page), "job example-owner/odd\nrepo#10");
      assert.deepEqual(problems, []);
    } finally {
      await context.close();
      await fake.stop();
    }
  });
});

describe("hiding the keys", () => {
  const { url } = snapshot("busy");

  it("brings back the open overflow list and the +n that focus returns to", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="intake"] .more');
    await page.keyboard.press("?");
    assert.match(await panelText(page), /Keys/);
    await page.keyboard.press("?");
    assert.equal(await page.$$eval("#panel [data-list-job]", (e) => e.length), 9);
    assert.match(await panelText(page), /You \+ chief · 9 jobs/);
    await page.keyboard.press("?");
    await page.click("h1");
    await page.keyboard.press("Escape");
    assert.equal(await page.getAttribute("#panel", "data-open"), "false");
    assert.equal(await active(page), "more intake");
    await context.close();
  });

  it("brings back the selected job", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="engineers"] [data-job]');
    const before = await panelText(page);
    await page.keyboard.press("?");
    await page.keyboard.press("?");
    assert.equal(await panelText(page), before);
    await context.close();
  });
});

describe("phone width", () => {
  const { url } = snapshot("busy");

  it("opens the panel as a bottom sheet and closes it", async () => {
    const { page, context } = await open(browser, url, { width: 390, height: 844 });
    await page.click('[data-station="engineers"] [data-job]');
    const sheet = await page.$eval("#panel", (e) => {
      const r = e.getBoundingClientRect();
      return { position: getComputedStyle(e).position, bottom: r.bottom, width: r.width, open: e.dataset.open };
    });
    assert.equal(sheet.position, "fixed");
    assert.equal(sheet.open, "true");
    assert.ok(sheet.bottom <= 844 && sheet.width <= 390);
    assert.ok((await page.evaluate(() => document.documentElement.scrollWidth)) <= 390);
    const close = await page.$("#panel .close");
    assert.ok((await close.boundingBox()).height >= 44);
    await close.click();
    assert.equal(await page.getAttribute("#panel", "data-open"), "false");
    assert.deepEqual(await selected(page), []);
    await context.close();
  });
});
