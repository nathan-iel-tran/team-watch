import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { snapshot } from "./fixtures.mjs";
import { selected, panelText, pressed, targets, reached, active } from "./interaction-helpers.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

describe("a real click on the middle of every control", () => {
  for (const scenario of ["healthy", "busy"]) {
    const { url } = snapshot(scenario);

    for (const [width, height] of [
      [1280, 800],
      [960, 700],
      [844, 390],
      [600, 800],
    ]) {
      it(`reaches every job and +n at ${width}x${height} (${scenario})`, async () => {
        const { page, context } = await open(browser, url, { width, height });
        const list = await targets(page);
        assert.ok(list.length >= 8, `${list.length} targets`);
        for (const sel of list) {
          await page.keyboard.press("Escape");
          await page.click(sel, { timeout: 2000 });
          assert.equal(await page.getAttribute("#panel", "data-open"), "true", sel);
          assert.ok(await reached(page, sel), `${sel} did not take the click`);
        }
        await context.close();
      });
    }
  }
});

describe("focus around the overflow list", () => {
  const { url } = snapshot("busy");

  it("returns to the +n button when the list is closed", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="intake"] .more');
    await page.focus("#panel .close");
    await page.keyboard.press("Escape");
    assert.equal(await page.getAttribute("#panel", "data-open"), "false");
    assert.equal(await active(page), "more intake");
    await context.close();
  });

  it("parks focus on the panel after a pick, then returns to that job's pill when it is on the line", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="intake"] .more');
    await page.click('#panel [data-list-job="example-owner/app#100"]');
    assert.equal(await active(page), "panel");
    await page.keyboard.press("Escape");
    assert.equal(await active(page), "job example-owner/app#100");
    await context.close();
  });

  it("returns to the +n button after a pick of a job that has no pill", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="intake"] .more');
    await page.focus('#panel [data-list-job="example-owner/app#105"]');
    await page.keyboard.press("Enter");
    assert.equal(await active(page), "panel");
    assert.match(await panelText(page), /example-owner\/app #105/);
    await page.keyboard.press("Escape");
    assert.equal(await active(page), "more intake");
    await context.close();
  });

  it("walks onto the +n when the next job has no pill, and Enter reaches the panel from there", async () => {
    const { page, context } = await open(browser, url);
    for (let i = 0; i < 5; i++) await page.keyboard.press("ArrowRight");
    assert.deepEqual(await selected(page), []);
    assert.match(await panelText(page), /example-owner\/app #104/);
    assert.equal(await active(page), "more intake");
    await page.keyboard.press("Enter");
    assert.equal(await active(page), "panel");
    assert.match(await panelText(page), /example-owner\/app #104/);
    assert.equal(await page.$$eval("#panel [data-list-job]", (e) => e.length), 0);
    await page.keyboard.press("Escape");
    assert.equal(await active(page), "more intake");
    await context.close();
  });

  it("keeps focus on the job the arrow keys select after it has been on a +n, and Enter reaches the panel", async () => {
    const { page, context } = await open(browser, url);
    for (let i = 0; i < 10; i++) await page.keyboard.press("ArrowRight");
    assert.deepEqual(await selected(page), ["example-owner/worker#23"]);
    assert.equal(await active(page), "job example-owner/worker#23");
    await page.keyboard.press("Enter");
    assert.equal(await active(page), "panel");
    assert.deepEqual(await selected(page), ["example-owner/worker#23"]);
    assert.match(await panelText(page), /example-owner\/worker #23/);
    await context.close();
  });

  it("walks back from a job onto the +n and then onto the pill before it, with focus following", async () => {
    const { page, context } = await open(browser, url);
    for (let i = 0; i < 10; i++) await page.keyboard.press("ArrowRight");
    for (let i = 0; i < 5; i++) await page.keyboard.press("ArrowLeft");
    assert.equal(await active(page), "more intake");
    await page.keyboard.press("ArrowLeft");
    assert.equal(await active(page), "job example-owner/app#103");
    assert.deepEqual(await selected(page), ["example-owner/app#103"]);
    await context.close();
  });

  it("takes focus to the first job when an arrow key is pressed on a +n that was clicked", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="intake"] .more');
    assert.equal(await active(page), "more intake");
    await page.keyboard.press("ArrowRight");
    assert.equal(await active(page), "job example-owner/app#100");
    await context.close();
  });
});
