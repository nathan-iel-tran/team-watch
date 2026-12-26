import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { Fake } from "./fake.mjs";
import { once, snapshot } from "./fixtures.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

const selected = (page) => page.$$eval('[data-job][data-selected="true"]', (e) => [...new Set(e.map((x) => x.dataset.job))]);
const panelText = (page) => page.textContent("#panel");
const pressed = (page) =>
  page.$$eval("[data-job]", (e) => ({
    on: [...new Set(e.filter((x) => x.getAttribute("aria-pressed") === "true").map((x) => x.dataset.job))],
    unset: e.filter((x) => !["true", "false"].includes(x.getAttribute("aria-pressed"))).length,
  }));

async function serving(start, body) {
  const fake = new Fake("manual", start);
  const port = await fake.listen();
  const { page, context } = await open(browser, `http://127.0.0.1:${port}/`);
  try {
    await page.waitForSelector('[data-conn="live"]');
    await body({ page, fake });
  } finally {
    await context.close();
    await fake.stop();
  }
}

async function push(page, fake, next, shipped) {
  fake.send({ ...next, today: { ...next.today, shipped } });
  await page.waitForFunction(
    (n) => document.querySelector('[data-foot="today"]').textContent.includes(`Today ${n} shipped`),
    shipped,
    { timeout: 10000 },
  );
}

async function opens(context, page, action) {
  await context.route("https://github.com/**", (route) => route.fulfill({ body: "ok", contentType: "text/html" }));
  const opened = context.waitForEvent("page");
  await action();
  const popup = await opened;
  const url = popup.url();
  await popup.close();
  return url;
}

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
    await serving(busy, async ({ page }) => {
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

const targets = (page) =>
  page.$$eval(".board [data-job], .board .more", (nodes) =>
    nodes.map((n) => (n.dataset.job ? `[data-job="${n.dataset.job}"]` : `[data-more="${n.dataset.more}"]`)),
  );

const clearance = (page, selector) =>
  page.evaluate((sel) => {
    const node = document.querySelector(sel);
    const own = node.getBoundingClientRect();
    const block = (node.closest(".unit, .need") ?? node).getBoundingClientRect();
    const sheet = document.querySelector("#panel").getBoundingClientRect();
    const hit = document.elementFromPoint(own.left + own.width / 2, own.top + own.height / 2);
    return { top: block.top, bottom: block.bottom, sheetTop: sheet.top, covered: !node.contains(hit) };
  }, selector);

function assertClear(sel, got) {
  assert.ok(got.top >= 0, `${sel} starts above the viewport (${got.top})`);
  assert.ok(got.bottom <= got.sheetTop, `${sel} ends at ${got.bottom}, under the sheet that starts at ${got.sheetTop}`);
}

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

const focusedBoardControl = (page) =>
  page.evaluate(() => {
    const a = document.activeElement;
    if (!a.matches(".board [data-job], .board [data-more]")) return null;
    return a.dataset.job ? `[data-job="${a.dataset.job}"]` : `[data-more="${a.dataset.more}"]`;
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

const reached = (page, sel) =>
  sel.startsWith("[data-more")
    ? page.$$eval("#panel [data-list-job]", (e) => e.length > 0)
    : page.$$eval(`${sel}[data-selected="true"]`, (e) => e.length === 1);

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

const active = (page) =>
  page.evaluate(() => {
    const a = document.activeElement;
    if (a === document.body) return "body";
    if (a.dataset.job) return `job ${a.dataset.job}`;
    if (a.dataset.more) return `more ${a.dataset.more}`;
    return a.id || `${a.tagName.toLowerCase()}.${a.className}`;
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
    await serving(clone(), async ({ page, fake }) => {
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
    await serving(clone(), async ({ page, fake }) => {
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
    await serving(clone(), async ({ page, fake }) => {
      await page.focus('[data-station="review"] [data-job]');
      const next = clone();
      next.stations.review.jobs = [];
      await applied(page, fake, next);
      assert.equal(await active(page), "main.board");
    });
  });

  it("lets the arrow keys take focus to a job and Enter reach the panel after focus parked on the board", async () => {
    await serving(clone(), async ({ page, fake }) => {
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
    await serving(busy, async ({ page, fake }) => {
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
    await serving(busy, async ({ page, fake }) => {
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
