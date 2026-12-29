import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { snapshot } from "./fixtures.mjs";
import { selected, targets, clearance, assertClear, focusedBoardControl, active } from "./interaction-helpers.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

describe("the panel on a short desktop window", () => {
  const { url } = snapshot("busy");

  it("stays at the top of the window while the page scrolls", async () => {
    const { page, context } = await open(browser, url, { width: 1280, height: 300 });
    const room = await page.evaluate(() => document.documentElement.scrollHeight - window.innerHeight);
    assert.ok(room > 200, `only ${room}px to scroll`);
    const rest = await page.$eval("#panel", (p) => p.getBoundingClientRect().top);
    assert.ok(rest > 0, `the panel starts at ${rest}`);
    await page.evaluate(() => window.scrollTo(0, 200));
    assert.equal(await page.$eval("#panel", (p) => p.getBoundingClientRect().top), 0);
    await context.close();
  });
});

describe("the sheet on a phone", () => {
  for (const scenario of ["healthy", "busy"]) {
    const { url } = snapshot(scenario);

    it(`leaves every tapped job and +n in view above the sheet (${scenario})`, async () => {
      const { page, context } = await open(browser, url, { width: 390, height: 844 });
      const list = await targets(page);
      assert.ok(list.length >= 8, `${list.length} targets`);
      for (const sel of list) {
        await page.keyboard.press("Escape");
        await page.click(sel);
        assert.equal(await page.getAttribute("#panel", "data-open"), "true", sel);
        const got = await clearance(page, sel);
        assertClear(sel, got);
        assert.equal(got.covered, false, `${sel} is covered`);
      }
      await context.close();
    });
  }
});

describe("the sheet while the arrow keys walk the line", () => {
  const { url } = snapshot("healthy");

  for (const [width, height] of [
    [390, 844],
    [844, 390],
  ]) {
    it(`leaves the selected job in view above the sheet at ${width}x${height}`, async () => {
      const { page, context } = await open(browser, url, { width, height });
      const walked = new Set();
      for (let i = 0; i < 10; i++) {
        await page.keyboard.press("ArrowRight");
        const [key] = await selected(page);
        assert.ok(key, `step ${i} selected nothing`);
        walked.add(key);
        assertClear(key, await clearance(page, `[data-job="${key}"]`));
      }
      assert.equal(walked.size, 10);
      await context.close();
    });
  }
});

describe("the sheet while Tab walks the line", () => {
  const { url } = snapshot("healthy");

  for (const [width, height] of [
    [390, 844],
    [844, 390],
  ]) {
    for (const [direction, key, from] of [
      ["forwards", "Tab", '[data-job="example-owner/app#10"]'],
      ["backwards", "Shift+Tab", '[data-job="example-owner/web#5"]'],
    ]) {
      it(`keeps every focused job above the sheet, ${direction}, at ${width}x${height}`, async () => {
        const { page, context } = await open(browser, url, { width, height });
        await page.click(from);
        assert.equal(await page.getAttribute("#panel", "data-open"), "true");
        let stops = 0;
        for (let i = 0; i < 24; i++) {
          await page.keyboard.press(key);
          const sel = await focusedBoardControl(page);
          if (!sel) continue;
          stops++;
          const got = await clearance(page, sel);
          assertClear(sel, got);
          assert.equal(got.covered, false, `${sel} is covered`);
        }
        assert.ok(stops >= 9, `${stops} board controls took focus`);
        await context.close();
      });
    }
  }
});

describe("focus when the panel closes", () => {
  const { url } = snapshot("healthy");

  it("returns to the job after Enter moved focus into the panel and Escape closed it", async () => {
    const { page, context } = await open(browser, url);
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("Enter");
    assert.equal(await active(page), "panel");
    await page.keyboard.press("Escape");
    assert.equal(await page.getAttribute("#panel", "data-open"), "false");
    assert.equal(await active(page), "job example-owner/app#10");
    await context.close();
  });

  it("returns to the job when Escape is pressed on a control inside the panel", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="review"] [data-job]');
    await page.focus("#panel a.btn");
    await page.keyboard.press("Escape");
    assert.equal(await active(page), "job example-owner/web#4");
    await context.close();
  });

  it("returns to the job when the Close button is pressed with the keyboard", async () => {
    const { page, context } = await open(browser, url, { width: 390, height: 844 });
    await page.click('[data-station="review"] [data-job]');
    await page.focus("#panel .close");
    await page.keyboard.press("Enter");
    assert.equal(await page.getAttribute("#panel", "data-open"), "false");
    assert.equal(await active(page), "job example-owner/web#4");
    await context.close();
  });

  it("returns to the job when the Close button is clicked", async () => {
    const { page, context } = await open(browser, url, { width: 390, height: 844 });
    await page.click('[data-station="engineers"] [data-job]');
    await page.click("#panel .close");
    assert.equal(await active(page), "job example-owner/app#1");
    await context.close();
  });

  it("leaves focus alone when the user has moved it to another job", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="review"] [data-job]');
    await page.focus('[data-station="shipped"] [data-job]');
    await page.keyboard.press("Escape");
    assert.equal(await page.getAttribute("#panel", "data-open"), "false");
    assert.equal(await active(page), "job example-owner/web#5");
    await context.close();
  });

  it("returns to the selected job when the board background was clicked and Escape closes the panel", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="review"] [data-job]');
    await page.click('[data-station="miner"] .note');
    await page.keyboard.press("Escape");
    assert.equal(await page.getAttribute("#panel", "data-open"), "false");
    assert.equal(await active(page), "job example-owner/web#4");
    await context.close();
  });

  it("returns to the selected job when focus was nowhere, and not before it closes", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="review"] [data-job]');
    await page.click("h1");
    assert.equal(await active(page), "body");
    await page.keyboard.press("Escape");
    assert.equal(await active(page), "job example-owner/web#4");
    await context.close();
  });
});
