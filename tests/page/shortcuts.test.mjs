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

const KEY = "team-watch.shortcuts";
const FIRST_ISSUE = "https://github.com/example-owner/app/issues/10";

const active = (page) =>
  page.evaluate(() => {
    const a = document.activeElement;
    return a === document.body ? "body" : a.id || a.tagName.toLowerCase();
  });
const watching = (page) =>
  page.evaluate(() => {
    window.__opened = [];
    window.open = (target) => window.__opened.push(target);
  });
const opened = (page) => page.evaluate(() => window.__opened);
const filterHidden = (page) => page.$eval("#filter", (e) => e.hidden);
const showsKeys = (page) => page.$$eval("#panel .panel-title", (t) => t.some((x) => x.textContent === "Keys"));
const selected = (page) => page.$$eval('[data-job][data-selected="true"]', (e) => [...new Set(e.map((x) => x.dataset.job))]);
const stored = (page) => page.evaluate((key) => localStorage.getItem(key), KEY);

async function reload(page) {
  await page.reload();
  await page.waitForSelector("[data-station] [data-job]");
}

async function turnOff(page) {
  await page.evaluate((key) => localStorage.setItem(key, "off"), KEY);
  await reload(page);
}

async function above(page, id) {
  const button = await (await page.$(`#${id}`)).boundingBox();
  const sheet = await (await page.$("#panel")).boundingBox();
  assert.ok(button.y >= 0, `${id} starts at ${button.y}`);
  assert.ok(button.y + button.height <= sheet.y, `${id} ends at ${button.y + button.height}, the sheet starts at ${sheet.y}`);
}

async function nothingHappens(page) {
  assert.deepEqual(await opened(page), [], "a tab opened");
  assert.equal(await filterHidden(page), true, "the filter box opened");
  assert.equal(await showsKeys(page), false, "the keys view opened");
}

describe("typing in a field", () => {
  const { url } = snapshot("healthy");

  it("types o, / and ? into the repo filter and runs none of them", async () => {
    const { page, context } = await open(browser, url);
    await page.click('[data-station="review"] [data-job]');
    await watching(page);
    await page.keyboard.press("/");
    await page.keyboard.type("o/?");
    assert.equal(await page.inputValue("#filter"), "o/?");
    assert.equal(await active(page), "filter");
    assert.deepEqual(await opened(page), []);
    assert.equal(await showsKeys(page), false);
    assert.deepEqual(await selected(page), ["example-owner/web#4"]);
    await context.close();
  });

  const fields = {
    "a text area": "<textarea></textarea>",
    "a select": "<select><option>a</option><option>o</option></select>",
    "editable content": '<div contenteditable="true">x</div>',
    "a text input": '<input type="text">',
    "a search input": '<input type="search">',
  };

  for (const [name, markup] of Object.entries(fields)) {
    it(`runs none of o, / and ? while focus is in ${name}`, async () => {
      const { page, context } = await open(browser, url);
      await page.click('[data-station="review"] [data-job]');
      await watching(page);
      await page.evaluate((html) => {
        const host = document.createElement("div");
        host.innerHTML = html;
        document.body.append(host);
        host.firstElementChild.focus();
      }, markup);
      const field = await page.evaluate(() => document.activeElement.tagName);
      assert.notEqual(field, "BODY", "the field took focus");
      for (const key of ["o", "/", "?"]) await page.keyboard.press(key);
      await nothingHappens(page);
      assert.equal(await page.evaluate(() => document.activeElement.tagName), field, "focus stayed in the field");
      await context.close();
    });
  }
});

describe("with the setting on, the default", () => {
  const { url } = snapshot("healthy");

  it("runs o, ? and / from the page", async () => {
    const { page, context } = await open(browser, url);
    await watching(page);
    await page.keyboard.press("ArrowRight");
    await page.evaluate(() => document.activeElement.blur());
    assert.equal(await active(page), "body");
    await page.keyboard.press("o");
    assert.deepEqual(await opened(page), [FIRST_ISSUE]);
    await page.keyboard.press("?");
    assert.equal(await showsKeys(page), true);
    await page.keyboard.press("?");
    assert.equal(await showsKeys(page), false);
    await page.keyboard.press("/");
    assert.equal(await filterHidden(page), false);
    assert.equal(await active(page), "filter");
    await context.close();
  });

  it("shows the checkbox checked and nothing saved", async () => {
    const { page, context } = await open(browser, url);
    assert.equal(await stored(page), null);
    await page.click("#keys-button");
    assert.equal(await page.isChecked("#shortcuts"), true);
    assert.equal(await page.textContent("#panel .setting-name"), "Single-key shortcuts");
    await context.close();
  });
});

describe("with the setting off", () => {
  const { url } = snapshot("healthy");

  it("runs none of o, / and ?, and leaves their key presses to the browser", async () => {
    const { page, context, problems } = await open(browser, url);
    await turnOff(page);
    await watching(page);
    await page.keyboard.press("ArrowRight");
    assert.deepEqual(await selected(page), ["example-owner/app#10"]);
    for (const key of ["o", "/", "?"]) await page.keyboard.press(key);
    await nothingHappens(page);
    assert.match(await page.textContent("#panel"), /example-owner\/app #10/);
    for (const key of ["o", "/", "?"]) {
      const cancelled = await page.evaluate(
        (k) => !document.body.dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true })),
        key,
      );
      assert.equal(cancelled, false, `${key} was cancelled`);
    }
    assert.deepEqual(problems, []);
    await context.close();
  });

  it("keeps the arrow keys, Enter and Esc working", async () => {
    const { page, context } = await open(browser, url);
    await turnOff(page);
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("ArrowRight");
    assert.deepEqual(await selected(page), ["example-owner/app#11"]);
    await page.keyboard.press("Enter");
    assert.equal(await active(page), "panel");
    await page.keyboard.press("Escape");
    assert.deepEqual(await selected(page), []);
    assert.equal(await page.getAttribute("#panel", "data-open"), "false");
    await context.close();
  });

  it("marks o, / and ? as off in the keys view and no other key", async () => {
    const { page, context } = await open(browser, url);
    await turnOff(page);
    await page.click("#keys-button");
    const rows = await page.$$eval("#panel .keys dt", (dts) => dts.map((dt) => [dt.textContent, dt.nextElementSibling.textContent]));
    assert.equal(rows.length, 6);
    for (const [key, what] of rows) {
      assert.equal(/\boff$/.test(what), ["o", "/", "?"].includes(key), `${key}: ${what}`);
    }
    await context.close();
  });

  it("is turned on again from the keyboard alone through the footer button", async () => {
    const { page, context } = await open(browser, url);
    await turnOff(page);
    await watching(page);
    await page.focus("#keys-button");
    assert.equal(await page.getAttribute("#keys-button", "aria-expanded"), "false");
    await page.keyboard.press("Enter");
    assert.equal(await showsKeys(page), true);
    assert.equal(await page.getAttribute("#keys-button", "aria-expanded"), "true");
    assert.equal(await active(page), "panel");
    await page.keyboard.press("Tab");
    assert.equal(await active(page), "shortcuts");
    assert.equal(await page.isChecked("#shortcuts"), false);
    await page.keyboard.press("Space");
    assert.equal(await page.isChecked("#shortcuts"), true);
    assert.equal(await active(page), "shortcuts", "focus stays on the checkbox through the repaint");
    assert.equal(await stored(page), "on");
    await page.keyboard.press("Escape");
    assert.equal(await active(page), "keys-button");
    assert.equal(await page.getAttribute("#keys-button", "aria-expanded"), "false");
    await page.keyboard.press("?");
    assert.equal(await showsKeys(page), true);
    await page.keyboard.press("?");
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("o");
    assert.deepEqual(await opened(page), [FIRST_ISSUE]);
    await context.close();
  });
});

describe("the setting is kept", () => {
  const { url } = snapshot("healthy");

  it("stays off after a reload and on after it is turned on again", async () => {
    const { page, context } = await open(browser, url);
    await page.click("#keys-button");
    await page.uncheck("#shortcuts");
    assert.equal(await stored(page), "off");
    await reload(page);
    await page.click("#keys-button");
    assert.equal(await page.isChecked("#shortcuts"), false);
    await page.check("#shortcuts");
    assert.equal(await stored(page), "on");
    await reload(page);
    await page.click("#keys-button");
    assert.equal(await page.isChecked("#shortcuts"), true);
    await watching(page);
    await page.keyboard.press("Escape");
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("o");
    assert.deepEqual(await opened(page), [FIRST_ISSUE]);
    await context.close();
  });

  it("keeps focus on the checkbox through a live update", async () => {
    const model = once("healthy");
    const fake = new Fake("manual", model);
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`);
    try {
      await page.waitForSelector('[data-conn="live"]');
      await page.click("#keys-button");
      await page.keyboard.press("Tab");
      assert.equal(await active(page), "shortcuts");
      fake.send({ ...model, today: { shipped: 9, failed: 0, answered: 0 } });
      await page.waitForFunction(() => document.querySelector('[data-foot="today"]').textContent.includes("Today 9 shipped"), null, {
        timeout: 10000,
      });
      assert.equal(await active(page), "shortcuts", "a live update keeps focus on the checkbox");
    } finally {
      await context.close();
      await fake.stop();
    }
  });
});

describe("a browser that refuses to store the setting", () => {
  const { url } = snapshot("healthy");

  it("applies the choice until a reload and says it is not saved", async () => {
    const { page, context, problems } = await open(browser, url);
    await context.addInitScript(() => {
      Object.defineProperty(window, "localStorage", {
        get() {
          throw new DOMException("storage is blocked", "SecurityError");
        },
      });
    });
    await reload(page);
    await page.click("#keys-button");
    assert.match(await page.textContent("#panel"), /Not saved/);
    await page.uncheck("#shortcuts");
    await watching(page);
    await page.keyboard.press("Escape");
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("o");
    assert.deepEqual(await opened(page), []);
    await page.click("#keys-button");
    await page.check("#shortcuts");
    await page.keyboard.press("Escape");
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("o");
    assert.equal((await opened(page)).length, 1);
    assert.deepEqual(problems, []);
    await context.close();
  });
});

describe("the Filter button", () => {
  const { url } = snapshot("healthy");

  it("shows the filter box with focus in it while the shortcuts are off, and typing filters", async () => {
    const { page, context } = await open(browser, url);
    await turnOff(page);
    assert.equal(await filterHidden(page), true);
    await page.focus("#filter-button");
    await page.keyboard.press("Enter");
    assert.equal(await filterHidden(page), false);
    assert.equal(await active(page), "filter");
    await page.keyboard.type("web");
    assert.equal(await page.inputValue("#filter"), "web");
    const dimmed = await page.$$eval('[data-dim="true"]', (e) => [...new Set(e.map((x) => x.dataset.repo))]);
    assert.ok(dimmed.length > 0 && dimmed.every((repo) => !repo.includes("web")), `dimmed: ${dimmed}`);
    assert.ok((await page.$$eval('[data-job]:not([data-dim="true"])', (e) => e.length)) > 0);
    await context.close();
  });

  it("does the same with a click, and focuses the box again when it is already open", async () => {
    const { page, context } = await open(browser, url);
    await page.click("#filter-button");
    assert.equal(await active(page), "filter");
    await page.evaluate(() => document.activeElement.blur());
    await page.click("#filter-button");
    assert.equal(await active(page), "filter");
    assert.equal(await filterHidden(page), false);
    await context.close();
  });
});

describe("the Keys button", () => {
  it("is disabled, with the Filter button, until the first model arrives", async () => {
    const fake = new Fake("hang", once("healthy"));
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`);
    try {
      assert.equal(await page.isDisabled("#keys-button"), true);
      assert.equal(await page.isDisabled("#filter-button"), true);
    } finally {
      await context.close();
      await fake.stop();
    }
  });

  it("shows the keys view and, pressed again, brings back the job the panel showed", async () => {
    const { page, context } = await open(browser, snapshot("healthy").url);
    await page.click('[data-station="review"] [data-job]');
    await page.click("#keys-button");
    assert.equal(await showsKeys(page), true);
    await page.click("#keys-button");
    assert.equal(await showsKeys(page), false);
    assert.match(await page.textContent("#panel"), /example-owner\/web #4/);
    assert.equal(await page.getAttribute("#keys-button", "aria-expanded"), "false");
    await context.close();
  });
});

describe("the keys view at phone width and in both themes", () => {
  const { url } = snapshot("healthy");

  it("keeps both footer buttons and the checkbox 44 px tall with no sideways scroll at 390 px", async () => {
    const { page, context } = await open(browser, url, { width: 390, height: 844 });
    await page.click("#keys-button");
    for (const selector of ["#filter-button", "#keys-button", ".setting"]) {
      const box = await (await page.$(selector)).boundingBox();
      assert.ok(box && box.height >= 44, `${selector} is ${box?.height}px`);
    }
    assert.ok((await page.evaluate(() => document.documentElement.scrollWidth)) <= 390);
    const text = await (await page.$('[data-foot="today"]')).boundingBox();
    const filter = await (await page.$("#filter-button")).boundingBox();
    assert.ok(Math.abs(filter.x + 8 - text.x) <= 1, `Filter text starts at ${filter.x + 8}, the footer text at ${text.x}`);
    await context.close();
  });

  for (const [width, height] of [
    [390, 844],
    [844, 390],
  ]) {
    it(`scrolls each footer button above the sheet when Tab reaches it at ${width}x${height}`, async () => {
      const { page, context } = await open(browser, url, { width, height });
      await page.keyboard.press("?");
      await page.focus("#panel");
      for (let i = 0; i < 2; i++) await page.keyboard.press("Tab");
      assert.equal(await active(page), "shortcuts");
      for (const id of ["filter-button", "keys-button"]) {
        await page.keyboard.press("Tab");
        assert.equal(await active(page), id);
        await above(page, id);
      }
      await context.close();
    });

    it(`keeps the Keys button above the sheet it just opened after a click at ${width}x${height}`, async () => {
      const { page, context } = await open(browser, url, { width, height });
      await page.click("#keys-button");
      assert.equal(await showsKeys(page), true);
      await above(page, "keys-button");
      assert.equal(await page.evaluate(() => {
        const b = document.getElementById("keys-button").getBoundingClientRect();
        return document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2).id;
      }), "keys-button", "something covers the button");
      await context.close();
    });
  }

  it("shows the Keys button as pressed while the keys view is open", async () => {
    const { page, context } = await open(browser, url);
    const look = async () => {
      await page.mouse.move(0, 0);
      return page.$eval("#keys-button", (b) => {
        const s = getComputedStyle(b);
        return { color: s.color, thickness: s.textDecorationThickness, expanded: b.getAttribute("aria-expanded") };
      });
    };
    const closed = await look();
    await page.click("#keys-button");
    const showing = await look();
    assert.equal(showing.expanded, "true");
    assert.notEqual(showing.color, closed.color);
    assert.equal(showing.thickness, "2px");
    assert.notEqual(closed.thickness, "2px");
    await page.click("#keys-button");
    assert.deepEqual(await look(), closed);
    await context.close();
  });

  for (const scheme of ["dark", "light"]) {
    for (const width of [1280, 390]) {
      for (const mode of ["on", "off"]) {
        it(`keeps every text element at AA contrast with the setting ${mode} (${scheme}, ${width}px)`, async () => {
          const { page, context } = await open(browser, url, { width, height: 844, scheme });
          if (mode === "off") await turnOff(page);
          await page.click("#keys-button");
          await settled(page);
          const measured = await page.evaluate(measureText);
          await context.close();
          assert.ok(measured.some((m) => m.text === "Single-key shortcuts"), "the setting was not measured");
          for (const name of ["Keys", "Filter"]) {
            assert.ok(measured.some((m) => m.text === name && m.where.startsWith("button")), `the ${name} button was not measured`);
          }
          const low = measured.filter((m) => m.ratio < m.need).map((m) => `${m.where} "${m.text}" ${m.ratio.toFixed(2)}:1`);
          assert.deepEqual(low, []);
        });
      }
    }
  }
});
