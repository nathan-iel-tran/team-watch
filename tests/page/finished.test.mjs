import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { snapshot } from "./fixtures.mjs";
import { text } from "./needs.helpers.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

describe("a run that finished normally", () => {
  const { url } = snapshot("finished");
  const card = (n) => `.card[data-job="example-owner/${n}"]`;

  it("reads finished, waiting for the next tick, with no Stuck tag", async () => {
    const { page, context } = await open(browser, url);
    const done = card("app#71");
    assert.equal(await page.getAttribute(done, "data-stuck"), null);
    assert.equal(await page.$$eval(`${done} .stuck-tag`, (e) => e.length), 0);
    assert.equal(await text(page, `${done} .run`), "finished, waiting for the next tick");
    await context.close();
  });

  it("stays one line, as tall as a plain card, with the full text in its title", async () => {
    const { page, context } = await open(browser, url, { width: 1440, height: 900 });
    const height = (selector) => page.$eval(selector, (e) => e.getBoundingClientRect().height);
    assert.equal(await height(card("app#71")), await height('.card[data-job="example-org/svc#74"]'));
    assert.equal(await page.$eval(`${card("app#71")} .run`, (e) => e.title), "finished, waiting for the next tick");
    await context.close();
  });

  it("keeps a crash and a vanished process Stuck", async () => {
    const { page, context } = await open(browser, url);
    for (const n of ["web#72", "worker#73"]) {
      assert.equal(await page.getAttribute(card(n), "data-stuck"), "process_gone");
      assert.match(await text(page, `${card(n)} .run`), /^Stuck process gone/);
    }
    await context.close();
  });

  it("counts only the crash and the vanished process in the bar", async () => {
    const { page, context } = await open(browser, url);
    assert.equal(await text(page, '[data-meta="stuck"]'), "Stuck 2");
    await context.close();
  });

  it("says the same in the detail panel", async () => {
    const { page, context } = await open(browser, url);
    await page.click(card("app#71"));
    const facts = await page.$$eval(".facts > *", (els) => els.map((e) => e.textContent));
    assert.ok(facts.some((f) => f.includes("finished, waiting for the next tick")), facts.join("|"));
    assert.ok(!facts.some((f) => f.includes("process gone")), facts.join("|"));
    assert.ok(!facts.some((f) => f.startsWith("Stuck")), facts.join("|"));
    assert.ok(facts.includes("1 · finished"), facts.join("|"));
    await page.click(card("web#72"));
    const crashed = await page.$$eval(".facts > *", (els) => els.map((e) => e.textContent));
    assert.ok(crashed.includes("1 · gone"), crashed.join("|"));
    await context.close();
  });
});
