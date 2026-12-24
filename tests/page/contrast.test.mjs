import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open, settled } from "./browser.mjs";
import { measureText } from "./contrast.mjs";
import { Fake } from "./fake.mjs";
import { once, snapshot } from "./fixtures.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

describe("the contrast measure", () => {
  it("applies ancestor opacity and translucent grounds to the pair it reports", async () => {
    const page = await browser.newPage();
    await page.setContent(`<body style="margin:0;background:#fff">
<p style="margin:0;color:#767676">plain</p>
<div style="opacity:.5"><p style="margin:0;color:#000">faded ink</p></div>
<div style="background:rgba(0,0,0,.5)"><p style="margin:0;color:#fff">translucent ground</p></div>
<div style="opacity:.5;background:#000"><p style="margin:0;color:#fff">faded group</p></div>
<p style="margin:0;color:#000;font-size:24px;background:#777">large</p>
</body>`);
    const got = Object.fromEntries((await page.evaluate(measureText)).map((m) => [m.text, m]));
    await page.close();
    assert.ok(Math.abs(got.plain.ratio - 4.54) < 0.02, `${got.plain.ratio}`);
    assert.ok(Math.abs(got["faded ink"].ratio - 3.98) < 0.02, `${got["faded ink"].ratio}`);
    assert.ok(Math.abs(got["translucent ground"].ratio - 3.98) < 0.02, `${got["translucent ground"].ratio}`);
    assert.ok(Math.abs(got["faded group"].ratio - 3.98) < 0.02, `${got["faded group"].ratio}`);
    assert.equal(got.plain.need, 4.5);
    assert.equal(got.large.need, 3);
  });
});

describe("the filter box", () => {
  for (const scheme of ["dark", "light"]) {
    for (const width of [1280, 390]) {
      it(`keeps its placeholder at AA contrast (${scheme}, ${width}px)`, async () => {
        const { page, context } = await open(browser, snapshot("healthy").url, { width, height: 844, scheme });
        await page.keyboard.press("/");
        await settled(page);
        const measured = await page.evaluate(measureText);
        await context.close();
        const holder = measured.find((m) => m.where === "input::placeholder");
        assert.ok(holder, "the placeholder was not measured");
        assert.ok(holder.ratio >= holder.need, `${holder.ratio.toFixed(2)}:1, needs ${holder.need}:1`);
      });
    }
  }
});

describe("the filtered state", () => {
  const viewports = [
    { width: 1280, height: 800 },
    { width: 390, height: 844 },
  ];

  for (const scheme of ["dark", "light"]) {
    for (const viewport of viewports) {
      it(`keeps every text element at AA contrast while a repo filter dims jobs (${scheme}, ${viewport.width}px)`, async () => {
        const failures = [];
        for (const name of ["healthy", "busy", "github-down"]) {
          const { page, context } = await open(browser, snapshot(name).url, { ...viewport, scheme });
          await page.keyboard.press("/");
          await page.keyboard.type("web");
          await page.keyboard.press("Enter");
          assert.ok((await page.$$eval('[data-dim="true"]', (e) => e.length)) > 0, `${name}: nothing is dimmed`);
          await settled(page);
          const measured = await page.evaluate(measureText);
          await context.close();
          assert.ok(measured.length > 25, `${name}: only ${measured.length} text elements measured`);
          for (const m of measured) {
            if (m.ratio < m.need) failures.push(`${name}: ${m.where} "${m.text}" ${m.ratio.toFixed(2)}:1, needs ${m.need}:1`);
          }
        }
        assert.deepEqual(failures, []);
      });
    }
  }
});

describe("the disconnected state", () => {
  const scenarios = ["healthy", "busy", "github-down"];
  const viewports = [
    { width: 1280, height: 800 },
    { width: 390, height: 844 },
  ];

  async function measureDisconnected(name, options) {
    const fake = new Fake("manual", once(name));
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, options);
    try {
      await page.waitForSelector('[data-conn="live"]');
      await fake.stop();
      await page.waitForSelector('[data-conn="disconnected"]', { timeout: 15000 });
      await settled(page);
      return await page.evaluate(measureText);
    } finally {
      await context.close();
      await fake.stop();
    }
  }

  for (const scheme of ["dark", "light"]) {
    for (const viewport of viewports) {
      it(`keeps every text element at AA contrast with opacity applied (${scheme}, ${viewport.width}px)`, async () => {
        const failures = [];
        for (const name of scenarios) {
          const measured = await measureDisconnected(name, { ...viewport, scheme });
          assert.ok(measured.length > 25, `${name}: only ${measured.length} text elements measured`);
          for (const m of measured) {
            if (m.ratio < m.need) {
              failures.push(`${name}: ${m.where} "${m.text}" ${m.ratio.toFixed(2)}:1, needs ${m.need}:1`);
            }
          }
        }
        assert.deepEqual(failures, []);
      });
    }
  }
});
