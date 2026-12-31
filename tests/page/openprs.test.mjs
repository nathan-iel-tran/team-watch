import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { Fake } from "./fake.mjs";
import { HOSTILE_PR_TITLE, once, snapshot } from "./fixtures.mjs";
import { contrasts } from "./paint.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

const PHONE = { width: 390, height: 844 };
const DESKTOP = { width: 1280, height: 800 };
const ORDER = [67, 61, 62, 63, 64, 65, 68];
const WORDS = [
  "Ready to merge",
  "Ready to merge",
  "Green, not reviewed",
  "CI failed",
  "CI running",
  "No checks",
  "No checks",
];

const rowsIn = (page, scope) =>
  page.$$eval(`${scope} .pr-row`, (els) =>
    els.map((e) => ({
      tag: e.tagName,
      ref: e.querySelector(".pr-ref").textContent,
      title: e.querySelector(".pr-title").textContent,
      titleAttr: e.querySelector(".pr-title").title,
      wait: e.querySelector(".pr-wait").textContent,
      age: e.querySelector(".pr-age")?.textContent ?? null,
      href: e.getAttribute("href"),
      target: e.getAttribute("target"),
      rel: e.getAttribute("rel"),
    })),
  );

async function served(model, body, options = DESKTOP) {
  const fake = new Fake("manual", model);
  const port = await fake.listen();
  const { page, context, problems } = await open(browser, `http://127.0.0.1:${port}/`, options);
  try {
    await page.waitForSelector('[data-conn="live"]');
    await body(page, problems);
  } finally {
    await context.close();
    await fake.stop();
  }
}

describe("Open PRs in the overview panel on desktop", () => {
  it("lists every open non-draft PR, ready first, with the wait word and age", async () => {
    const { page, context } = await open(browser, snapshot("open-prs").url, DESKTOP);
    try {
      assert.equal(await page.textContent("#panel .prs-title"), "Open PRs 7 · 2 ready");
      const rows = await rowsIn(page, "#panel");
      assert.deepEqual(
        rows.map((r) => r.ref.match(/#(\d+)/)[1]).map(Number),
        ORDER,
      );
      assert.deepEqual(
        rows.map((r) => r.wait),
        WORDS,
      );
      assert.match(rows[1].ref, /^#61 app$/);
      assert.equal(rows[1].title, "Add retry to the intake poller");
      for (const row of rows) assert.match(row.age, /^\d+[hd] ago$/);
    } finally {
      await context.close();
    }
  });

  it("sits above Up next and the phone block stays empty", async () => {
    const { page, context } = await open(browser, snapshot("open-prs").url, DESKTOP);
    try {
      const tops = await page.evaluate(() => ({
        prs: document.querySelector("#panel .prs-title").getBoundingClientRect().top,
        next: document.querySelector("#panel .panel-title").getBoundingClientRect().top,
        text: document.querySelector("#panel .panel-title").textContent,
      }));
      assert.equal(tops.text, "Up next");
      assert.ok(tops.prs < tops.next, JSON.stringify(tops));
      assert.equal(await page.$("#open-prs .pr-row"), null);
      assert.equal(await page.$eval("#open-prs", (e) => getComputedStyle(e).display), "none");
    } finally {
      await context.close();
    }
  });

  it("links each row to its PR in a new tab and gives the unsafe address no link", async () => {
    const { page, context } = await open(browser, snapshot("open-prs").url, DESKTOP);
    try {
      const rows = await rowsIn(page, "#panel");
      const safe = rows.filter((r) => r.tag === "A");
      assert.equal(safe.length, 6);
      for (const row of safe) {
        assert.match(row.href, /^https:\/\/github\.com\/example-owner\/[a-z]+\/pull\/\d+$/);
        assert.equal(row.target, "_blank");
        assert.equal(row.rel, "noopener noreferrer");
      }
      const unsafe = rows.find((r) => r.ref.startsWith("#68"));
      assert.equal(unsafe.tag, "DIV");
      assert.equal(unsafe.href, null);
    } finally {
      await context.close();
    }
  });

  it("sets a hostile title as text, on one line with an ellipsis, with the whole title on hover", async () => {
    const { page, context, problems } = await open(browser, snapshot("open-prs").url, DESKTOP);
    try {
      const rows = await rowsIn(page, "#panel");
      assert.equal(rows[0].title, HOSTILE_PR_TITLE);
      assert.equal(rows[0].titleAttr, HOSTILE_PR_TITLE);
      assert.equal(await page.$("#panel .pr-title b"), null);
      assert.equal(await page.$("#panel .pr-title img"), null);
      const clip = await page.$eval("#panel .pr-title", (e) => {
        const style = getComputedStyle(e);
        return {
          overflow: style.overflow,
          textOverflow: style.textOverflow,
          whiteSpace: style.whiteSpace,
          clipped: e.scrollWidth > e.clientWidth,
          lines: Math.round(e.getBoundingClientRect().height / parseFloat(style.lineHeight)),
        };
      });
      assert.deepEqual(clip, { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", clipped: true, lines: 1 });
      assert.deepEqual(problems, []);
    } finally {
      await context.close();
    }
  });

  it("draws the wait words at AA contrast in both themes", async () => {
    for (const scheme of ["dark", "light"]) {
      const { page, context } = await open(browser, snapshot("open-prs").url, { ...DESKTOP, scheme });
      try {
        const words = await contrasts(page, "#panel .prs-title, #panel .pr-row, #panel .pr-row *", { ownText: true });
        assert.ok(words.length >= 7, `only ${words.length} words drawn`);
        for (const { text: word, ratio } of words) assert.ok(ratio >= 4.5, `${scheme}: "${word}" is ${ratio.toFixed(2)}:1`);
      } finally {
        await context.close();
      }
    }
  });
});

describe("Open PRs on a phone", () => {
  it("is directly after Needs you and above the captains strip", async () => {
    const { page, context } = await open(browser, snapshot("open-prs").url, PHONE);
    try {
      const order = await page.evaluate(() => {
        const needs = document.querySelector('[data-station="needs_you"]');
        const prs = document.querySelector("#open-prs");
        return {
          after: needs.nextElementSibling === prs,
          before: prs.nextElementSibling === document.querySelector("#captains"),
          needsTop: needs.getBoundingClientRect().top,
          prsTop: prs.getBoundingClientRect().top,
          stripTop: document.querySelector("#captains").getBoundingClientRect().top,
        };
      });
      assert.ok(order.after && order.before, JSON.stringify(order));
      assert.ok(order.needsTop < order.prsTop && order.prsTop < order.stripTop, JSON.stringify(order));
      assert.equal(await page.textContent("#open-prs .prs-title"), "Open PRs 7 · 2 ready");
      assert.equal(await page.$("#panel .prs-title"), null);
    } finally {
      await context.close();
    }
  });

  it("is the first block above the captains strip when Needs you is empty and stays out of the flow line", async () => {
    const { page, context } = await open(browser, snapshot("empty").url, PHONE);
    try {
      const order = await page.evaluate(() => {
        const prs = document.querySelector("#open-prs");
        return {
          before: prs.nextElementSibling === document.querySelector("#captains"),
          needsInFlow: document.querySelector('[data-station="needs_you"]').parentElement.classList.contains("flow"),
        };
      });
      assert.deepEqual(order, { before: true, needsInFlow: true });
    } finally {
      await context.close();
    }
  });

  it("keeps every row at least 44px tall at 390px and inside the screen width", async () => {
    const { page, context } = await open(browser, snapshot("open-prs").url, PHONE);
    try {
      const boxes = await page.$$eval("#open-prs .pr-row", (els) =>
        els.map((e) => {
          const box = e.getBoundingClientRect();
          return { height: box.height, left: box.left, right: box.right };
        }),
      );
      assert.equal(boxes.length, 7);
      for (const box of boxes) {
        assert.ok(box.height >= 44, `row is ${box.height}px tall`);
        assert.ok(box.left >= 0 && box.right <= 390, `row spans ${box.left}..${box.right}`);
      }
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= 390), true);
    } finally {
      await context.close();
    }
  });

  it("moves with the viewport: panel on desktop, strip block on a phone", async () => {
    await served(once("open-prs"), async (page) => {
      assert.equal(await page.$$eval("#panel .pr-row", (e) => e.length), 7);
      await page.setViewportSize(PHONE);
      await page.waitForFunction(() => document.querySelectorAll("#open-prs .pr-row").length === 7);
      assert.equal(await page.$$eval("#panel .pr-row", (e) => e.length), 0);
      await page.setViewportSize(DESKTOP);
      await page.waitForFunction(() => document.querySelectorAll("#panel .pr-row").length === 7);
      assert.equal(await page.$$eval("#open-prs .pr-row", (e) => e.length), 0);
    });
  });

  it("keeps focus on a PR link across a model update", async () => {
    const model = once("open-prs");
    const fake = new Fake("manual", model);
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, DESKTOP);
    try {
      await page.waitForSelector('[data-conn="live"]');
      await page.focus("#panel .pr-row");
      const url = await page.evaluate(() => document.activeElement.getAttribute("href"));
      fake.send(structuredClone(model));
      await page.waitForTimeout(200);
      assert.equal(await page.evaluate(() => document.activeElement.getAttribute("href")), url);
    } finally {
      await context.close();
      await fake.stop();
    }
  });
});

describe("Open PRs when empty or unknown", () => {
  for (const [label, size] of [
    ["desktop", DESKTOP],
    ["phone", PHONE],
  ]) {
    it(`says No open PRs on an empty board (${label})`, async () => {
      const { page, context } = await open(browser, snapshot("empty").url, size);
      try {
        const scope = label === "phone" ? "#open-prs" : "#panel";
        assert.equal(await page.textContent(`${scope} .prs-title`), "Open PRs 0");
        assert.equal(await page.textContent(`${scope} .prs-empty`), "No open PRs");
        assert.equal(await page.$(`${scope} .pr-row`), null);
      } finally {
        await context.close();
      }
    });

    it(`shows ? and points to the reason at the top, never an empty list, when GitHub is down (${label})`, async () => {
      const { page, context } = await open(browser, snapshot("github-down").url, size);
      try {
        const scope = label === "phone" ? "#open-prs" : "#panel";
        assert.equal(await page.textContent(`${scope} .prs-title`), "Open PRs ?");
        assert.match(await page.textContent(`${scope} .prs-reason`), /reason at the top/);
        assert.equal(await page.$(`${scope} .prs-empty`), null);
      } finally {
        await context.close();
      }
    });
  }

  it("draws the last good PRs under the ? header marked stale, with no wait word guessed", async () => {
    const model = once("open-prs");
    const since = "2026-12-16T20:58:00Z";
    model.prs.state = "unknown";
    model.prs.error = "example-owner: gh exited 1";
    model.prs.jobs = model.prs.jobs.map((job) => ({ ...job, stale_since: since, ci: "unknown", reviewed: null, wait: "none" }));
    await served(model, async (page) => {
      assert.equal(await page.textContent("#panel .prs-title"), "Open PRs ?");
      assert.match(await page.textContent("#panel .prs-reason"), /reason at the top/);
      const rows = await rowsIn(page, "#panel");
      assert.equal(rows.length, 7);
      for (const row of rows) assert.match(row.wait, /^stale \d+[sm] ago$/);
    });
  });

  it("counts a live PR beside the stale ones as at least that many", async () => {
    const model = once("open-prs");
    model.prs.state = "unknown";
    model.prs.error = "example-org: gh exited 1";
    model.prs.jobs = model.prs.jobs.map((job, n) => (n < 2 ? job : { ...job, stale_since: "2026-12-16T20:58:00Z", wait: "none" }));
    await served(model, async (page) => {
      assert.equal(await page.textContent("#panel .prs-title"), "Open PRs ≥2 ? · 2 ready");
    });
  });

  it("counts a PR open a day or more in days and a younger one in hours", async () => {
    const model = once("open-prs");
    const hoursBefore = (h) => new Date(Date.parse(model.now) - h * 3600 * 1000).toISOString();
    model.prs.jobs[0].created = hoursBefore(98);
    model.prs.jobs[1].created = hoursBefore(5);
    model.prs.jobs[2].created = hoursBefore(30);
    await served(model, async (page) => {
      const ages = (await rowsIn(page, "#panel")).map((r) => r.age);
      assert.deepEqual(ages.slice(0, 3).sort(), ["1d ago", "4d ago", "5h ago"]);
    });
  });

  it("draws no age for a PR whose creation time is unknown and a new wait word as it comes", async () => {
    const model = once("open-prs");
    model.prs.jobs[0].created = null;
    model.prs.jobs[0].wait = "mystery";
    await served(model, async (page) => {
      const [first] = await rowsIn(page, "#panel");
      assert.equal(first.age, null);
      assert.equal(first.wait, "mystery");
    });
  });
});
