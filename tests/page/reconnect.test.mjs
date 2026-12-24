import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { Fake } from "./fake.mjs";
import { once } from "./fixtures.mjs";

let browser;
let model;
before(async () => {
  browser = await launch();
  model = once("healthy");
});
after(async () => {
  await browser.close();
});

const state = (page) => page.getAttribute("[data-conn]", "data-conn");

describe("event stream loss", () => {
  it("calls a silent but open stream disconnected after 30 s and reconnects by itself", async () => {
    const fake = new Fake("silent", model);
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, { fakeClock: true });
    try {
      await page.waitForSelector('[data-conn="live"]');
      await page.clock.fastForward(20000);
      assert.equal(await state(page), "live", "20 s of silence is within the slow collector's range");
      fake.mode = "hang";
      await page.clock.fastForward(12000);
      await page.waitForSelector('[data-conn="disconnected"]');
      assert.match(await page.textContent("#notes"), /event stream went silent/);
      fake.mode = "healthy";
      await page.clock.fastForward(32000);
      await page.waitForSelector('[data-conn="live"]');
    } finally {
      await context.close();
      await fake.stop();
    }
  });

  it("looks disconnected when the server is killed and recovers when it is back", async () => {
    const fake = new Fake("healthy", model);
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, { fakeClock: true });
    let again;
    try {
      await page.waitForSelector('[data-conn="live"]');
      await fake.stop();
      await page.waitForSelector('[data-conn="disconnected"]');
      assert.match(await page.textContent("#notes"), /Disconnected/);
      again = new Fake("healthy", model);
      await again.listen(port);
      await page.waitForSelector('[data-conn="live"]', { timeout: 20000 });
    } finally {
      await context.close();
      await again?.stop();
    }
  });

  it("reports the failed confirmation when a silent stream's /model also fails", async () => {
    const fake = new Fake("silent", model);
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, { fakeClock: true });
    try {
      await page.waitForSelector('[data-conn="live"]');
      fake.modelStatus = 500;
      fake.mode = "hang";
      await page.clock.fastForward(32000);
      await page.waitForSelector('[data-conn="disconnected"]');
      assert.match(await page.textContent("#notes"), /answered 500/);
    } finally {
      await context.close();
      await fake.stop();
    }
  });
});
