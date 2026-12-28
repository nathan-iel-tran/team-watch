import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { launch, open } from "./browser.mjs";
import { snapshot } from "./fixtures.mjs";
import { contrasts, opacities, textContrasts } from "./paint.mjs";

const STROKES = { handoff: ".u", question: ".drop", escalated: ".stroke" };
const WORDS = { handoff: [".label", ".count"], question: [".note"], escalated: [".note"] };
const within = (scope, parts) => parts.map((part) => `${scope} ${part}`).join(", ");

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

const jobs = (page, station) =>
  page.$$eval(`[data-station="${station}"] [data-job]`, (els) => els.map((e) => e.dataset.job));

describe("healthy snapshot", () => {
  const { url } = snapshot("healthy");

  it("shows a job at each station under its label", async () => {
    const { page, context } = await open(browser, url);
    const expected = {
      intake: ["example-owner/app#10"],
      dispatch: ["example-owner/app#11"],
      engineers: ["example-owner/app#1"],
      review: ["example-owner/web#4"],
      shipped: ["example-owner/web#5"],
      chief_answer: ["example-owner/app#2"],
      handoff: ["example-owner/app#3"],
    };
    for (const [station, keys] of Object.entries(expected)) {
      assert.deepEqual(await jobs(page, station), keys, station);
    }
    assert.equal((await jobs(page, "needs_you")).length, 3);
    const labels = await page.$$eval("[data-station] .label", (els) => els.map((e) => e.textContent));
    assert.deepEqual(labels, [
      "You + chief",
      "Dispatch",
      "Engineers",
      "Handoff",
      "Chief answer",
      "Needs you",
      "Review",
      "Shipped",
      "Librarian",
    ]);
    await context.close();
  });

  it("draws every return path occupied at full strength", async () => {
    const { page, context } = await open(browser, url);
    for (const path of ["handoff", "question", "escalated"]) {
      const sel = `[data-return="${path}"]`;
      assert.equal(await page.getAttribute(sel, "data-occupied"), "true", path);
      assert.equal(await page.$eval(sel, (e) => getComputedStyle(e).opacity), "1", path);
      assert.deepEqual(await opacities(page, `${sel} ${STROKES[path]}`), [1], `${path} stroke`);
    }
    await context.close();
  });

  it("fills the header and footer from the model", async () => {
    const { page, context } = await open(browser, url);
    assert.match(await page.textContent('[data-meta="engineers"]'), /^engineers 1 of 2$/);
    assert.match(await page.textContent('[data-meta="tick"]'), /^next tick \d+:\d\d$/);
    assert.match(await page.textContent('[data-meta="github"]'), /^GitHub 0s ago$/);
    assert.match(await page.textContent('[data-foot="needs"]'), /^Needs you 3 · /);
    assert.equal(await page.textContent('[data-foot="today"]'), "Today 1 shipped · 0 merged by hand · 1 failed · 1 answered");
    assert.equal(await page.getAttribute("[data-conn]", "data-conn"), "snapshot");
    await context.close();
  });

  it("shows idle slots only because the station is known", async () => {
    const { page, context } = await open(browser, url);
    assert.equal(await page.$$eval('[data-station="engineers"] .idle', (e) => e.length), 1);
    await context.close();
  });
});

describe("busy snapshot", () => {
  const { url } = snapshot("busy");

  it("holds four engineers in four repos", async () => {
    const { page, context } = await open(browser, url);
    const repos = await page.$$eval('[data-station="engineers"] [data-job]', (e) => e.map((x) => x.dataset.repo));
    assert.equal(new Set(repos).size, 4);
    assert.equal(repos.length, 4);
    assert.match(await page.textContent('[data-meta="engineers"]'), /^engineers 4 of 4$/);
    assert.equal(await page.$$eval('[data-station="engineers"] .gone', (e) => e.length), 1);
    await context.close();
  });

  it("shows four pills and +5 when a station overflows", async () => {
    const { page, context } = await open(browser, url);
    assert.equal((await jobs(page, "intake")).length, 4);
    assert.equal(await page.textContent('[data-station="intake"] .more'), "+5");
    await context.close();
  });
});

describe("empty snapshot", () => {
  const { url } = snapshot("empty");

  it("draws return strokes at half strength, keeps their words full, and counts zero as zero", async () => {
    const { page, context } = await open(browser, url);
    for (const path of ["handoff", "question", "escalated"]) {
      const sel = `[data-return="${path}"]`;
      assert.equal(await page.getAttribute(sel, "data-occupied"), "false", path);
      assert.deepEqual(await opacities(page, `${sel} ${STROKES[path]}`), [0.5], `${path} stroke`);
      const words = await opacities(page, within(sel, WORDS[path]));
      assert.ok(words.length > 0, `${path} has words`);
      assert.ok(words.every((o) => o === 1), `${path} words ${words}`);
    }
    assert.equal(await page.textContent('[data-foot="needs"]'), "Needs you 0");
    assert.equal(await page.textContent('[data-foot="today"]'), "Today 0 shipped · 0 merged by hand · 0 failed · 0 answered");
    assert.equal(await page.$$eval('[data-station="engineers"] .idle', (e) => e.length), 2);
    await context.close();
  });
});

describe("return path words meet AA contrast", () => {
  const sizes = [
    { width: 1280, height: 800, least: 4 },
    { width: 390, height: 844, least: 2 },
  ];
  for (const name of ["healthy", "empty"]) {
    const { url } = snapshot(name);
    for (const scheme of ["dark", "light"]) {
      for (const { width, height, least } of sizes) {
        it(`${name}, ${scheme}, ${width}px`, async () => {
          const { page, context } = await open(browser, url, { scheme, width, height });
          const words = await contrasts(page, "[data-return] .label, [data-return] .count, [data-return] .note");
          assert.ok(words.length >= least, `only ${words.length} words drawn`);
          for (const { text, ratio } of words) assert.ok(ratio >= 4.5, `${text} is ${ratio.toFixed(2)}:1`);
          await context.close();
        });
      }
    }
  }
});

describe("Needs you card text meets AA contrast on its own background", () => {
  const sizes = [
    { width: 1280, height: 800 },
    { width: 390, height: 844 },
  ];
  const cases = {
    healthy: "three jobs",
    empty: "nothing waiting",
    "github-down": "unknown with one job",
    "github-down-quiet": "unknown with no job",
    "needs-7": "overflow",
  };
  for (const [name, what] of Object.entries(cases)) {
    const { url } = snapshot(name);
    for (const scheme of ["dark", "light"]) {
      for (const { width, height } of sizes) {
        it(`${name} (${what}), ${scheme}, ${width}px`, async () => {
          const { page, context } = await open(browser, url, { scheme, width, height });
          const words = await textContrasts(page, '[data-station="needs_you"]');
          assert.ok(words.length >= 2, `only ${words.length} words drawn`);
          for (const { text, ratio } of words) assert.ok(ratio >= 4.5, `"${text}" is ${ratio.toFixed(2)}:1`);
          await context.close();
        });
      }
    }
  }
});

describe("GitHub down snapshot", () => {
  const { url, status, stderr } = snapshot("github-down");

  it("exits 1, names the failed source on stderr and still writes the file", () => {
    assert.equal(status, 1);
    assert.match(stderr, /source failed, github: .*HTTP 502/);
  });

  it("marks GitHub stations with ? and keeps record stations", async () => {
    const { page, context } = await open(browser, url);
    for (const station of ["intake", "dispatch", "review", "shipped", "needs_you"]) {
      assert.equal(await page.getAttribute(`[data-station="${station}"]`, "data-state"), "unknown", station);
      assert.equal(await page.textContent(`[data-station="${station}"] .unknown-mark`), "?", station);
    }
    for (const station of ["engineers", "chief_answer", "handoff"]) {
      assert.equal(await page.getAttribute(`[data-station="${station}"]`, "data-state"), "ok", station);
    }
    assert.equal((await jobs(page, "engineers")).length, 1);
    assert.equal(await page.textContent('[data-station="needs_you"] .count'), "≥1");
    assert.equal(await page.textContent('[data-foot="needs"]'), "Needs you ≥1 ? · app #7 · title unavailable");
    assert.equal(await page.textContent('[data-foot="today"]'), "Today ? shipped · ? merged by hand · ? failed · 1 answered");
    assert.match(await page.textContent('[data-meta="github"]'), /^GitHub \?/);
    assert.match(await page.textContent("#notes"), /GitHub.*HTTP 502/);
    await context.close();
  });

  it("gives each unknown mark an accessible name pointing to the reason", async () => {
    const { page, context } = await open(browser, url);
    const marks = page.getByRole("img", { name: /^unknown, reason at the top$/ });
    assert.equal(await marks.count(), 5);
    await context.close();
  });
});

describe("run records down snapshot", () => {
  const { url } = snapshot("records-down");

  it("does not call unknown engineer slots idle", async () => {
    const { page, context } = await open(browser, url);
    assert.equal(await page.getAttribute('[data-station="engineers"]', "data-state"), "unknown");
    assert.equal(await page.$$eval(".idle", (e) => e.length), 0);
    assert.equal(await page.textContent('[data-station="engineers"] .unknown-mark'), "?");
    assert.match(await page.textContent("#notes"), /Run records: .*cannot read run records/);
    assert.equal(await page.textContent('[data-meta="engineers"]'), "engineers ? of 2");
    await context.close();
  });
});

describe("truncated snapshot", () => {
  const { url } = snapshot("truncated");

  it("says the list may be cut off and shows unknown counts as ?", async () => {
    const { page, context } = await open(browser, url);
    assert.match(await page.textContent("#notes"), /may be cut off/);
    assert.equal(await page.textContent('[data-meta="engineers"]'), "engineers ? of 2");
    assert.equal(await page.textContent('[data-foot="today"]'), "Today ? shipped · ? merged by hand · ? failed · ? answered");
    await context.close();
  });
});

describe("hostile snapshot", () => {
  const { url, file } = snapshot("hostile");

  it("keeps hostile text inside the data block", () => {
    const html = readFileSync(file, "utf8");
    assert.equal(html.includes("</script><script>alert"), false);
    assert.equal(html.includes("<img src=x"), false);
    assert.ok(html.includes("\\u003c/script\\u003e\\u003cscript\\u003ealert(1)"));
    assert.equal(html.match(/<script/g).length, 2);
  });

  it("renders titles as text and never links javascript: URLs", async () => {
    const { page, context, problems } = await open(browser, url);
    assert.equal(await page.$$eval("img", (e) => e.length), 0);
    const titles = await page.$$eval("[data-job]", (e) => e.map((x) => x.title));
    assert.ok(titles.some((t) => t.includes("<img src=x onerror=alert(1)>")));
    assert.ok(titles.some((t) => t.includes("</script><script>alert(1)</script>")));
    assert.equal(await page.$$eval('[href^="javascript" i], [src^="javascript" i]', (e) => e.length), 0);
    assert.deepEqual(problems, []);
    await context.close();
  });
});

describe("CSP and fonts", () => {
  for (const name of ["healthy", "busy", "github-down", "hostile"]) {
    it(`${name} snapshot loads offline with no violations and its hashes match`, async () => {
      const { file, url } = snapshot(name);
      const { page, context, problems, violations } = await open(browser, url, { offline: true });
      await page.evaluate(() => document.fonts.ready);
      assert.deepEqual(await violations(), []);
      assert.deepEqual(problems, []);
      const loaded = await page.evaluate(() =>
        [...document.fonts].filter((f) => f.status === "loaded").map((f) => f.family),
      );
      assert.ok(loaded.some((f) => f.includes("Inter")), `loaded ${loaded}`);
      assert.ok(loaded.some((f) => f.includes("IBM Plex Mono")), `loaded ${loaded}`);
      const html = readFileSync(file, "utf8");
      const meta = html.match(/http-equiv="Content-Security-Policy" content="([^"]+)"/)[1];
      const hash = (text) => `'sha256-${createHash("sha256").update(text).digest("base64")}'`;
      const script = html.match(/<script>([\s\S]*?)<\/script>/)[1];
      const style = html.match(/<style>([\s\S]*?)<\/style>/)[1];
      assert.ok(meta.includes(`script-src ${hash(script)}`));
      assert.ok(meta.includes(`style-src ${hash(style)}`));
      assert.ok(meta.startsWith("default-src 'none'"));
      assert.equal(await page.$$eval("[style]", (e) => e.length), 0);
      await context.close();
    });
  }
});

describe("phone width", () => {
  const { url } = snapshot("busy");

  it("runs vertically with no sideways scroll and usable targets", async () => {
    const { page, context } = await open(browser, url, { width: 390, height: 844 });
    assert.ok((await page.evaluate(() => document.documentElement.scrollWidth)) <= 390);
    const nodes = await page.$$eval("[data-station] .node", (els) =>
      els.filter((e) => e.offsetParent).map((e) => e.getBoundingClientRect()),
    );
    assert.equal(nodes.length, 5);
    for (let i = 1; i < nodes.length; i++) assert.ok(nodes[i].top > nodes[i - 1].top + 20, "stacked");
    assert.equal(new Set(nodes.map((n) => Math.round(n.left))).size, 1, "one column");
    const labels = await page.$$eval("[data-station] .label", (els) =>
      els.map((e) => ({ text: e.textContent, ...e.getBoundingClientRect().toJSON() })),
    );
    assert.equal(labels.length, 9);
    for (const box of labels) {
      assert.ok(box.width > 0 && box.height > 0, `${box.text} is drawn`);
      assert.ok(box.x >= 0 && box.x + box.width <= 390, `${box.text} inside viewport`);
    }
    for (const [sel, least] of [["[data-job]", 8], [".more", 1]]) {
      const boxes = await Promise.all((await page.$$(sel)).map((h) => h.boundingBox()));
      assert.ok(boxes.length >= least, `${sel}: ${boxes.length} found`);
      for (const box of boxes) {
        assert.ok(box && box.height >= 44, `${sel} ${box?.height}px`);
      }
    }
    await context.close();
  });
});

describe("job references", () => {
  const { url } = snapshot("busy");

  const clipped = (page) =>
    page.evaluate(() => {
      const found = [];
      for (const node of document.body.querySelectorAll("*")) {
        const own = [...node.childNodes]
          .filter((n) => n.nodeType === Node.TEXT_NODE)
          .map((n) => n.textContent)
          .join("");
        if (!/#\d+/.test(own)) continue;
        const box = node.getBoundingClientRect();
        if (box.width === 0) continue;
        const range = document.createRange();
        range.selectNodeContents(node);
        const needed = Math.ceil(Math.max(node.scrollWidth, range.getBoundingClientRect().width));
        if (needed > Math.ceil(box.width)) found.push(`${own.trim()} shows ${Math.floor(box.width)} of ${needed} px`);
      }
      return found;
    });

  for (const [width, height] of [
    [600, 800],
    [800, 700],
    [960, 700],
    [1100, 800],
  ]) {
    it(`never cuts a job number short at ${width}x${height}`, async () => {
      const { page, context } = await open(browser, url, { width, height });
      assert.ok((await page.$$eval('[data-station="engineers"] .gone', (e) => e.length)) > 0);
      assert.deepEqual(await clipped(page), []);
      await context.close();
    });
  }
});

describe("theme and vermillion", () => {
  const { url } = snapshot("healthy");

  it("follows prefers-color-scheme", async () => {
    const colour = async (scheme) => {
      const { page, context } = await open(browser, url, { scheme });
      const bg = await page.$eval(".app", (e) => getComputedStyle(e).backgroundColor);
      await context.close();
      return bg;
    };
    assert.equal(await colour("dark"), "rgb(28, 27, 25)");
    assert.equal(await colour("light"), "rgb(247, 245, 242)");
  });

  for (const scheme of ["dark", "light"]) {
    it(`uses vermillion only inside Needs you (${scheme})`, async () => {
      const { page, context } = await open(browser, url, { scheme });
      const stray = await page.evaluate(() => {
        const shu = new Set(
          ["#D06A4C", "#E8937A", "#2A1F1B", "#C45A3C", "#A8482D", "#F4E6DF"].map((hex) => {
            const n = parseInt(hex.slice(1), 16);
            return `rgb(${n >> 16}, ${(n >> 8) & 255}, ${n & 255})`;
          }),
        );
        const allowed = '[data-station="needs_you"], [data-return="escalated"], [data-foot="needs"], [data-meta="needs"]';
        return [...document.body.querySelectorAll("*")]
          .filter((e) => {
            const s = getComputedStyle(e);
            const used = [s.color, s.backgroundColor, s.borderTopColor, s.borderLeftColor].some((c) => shu.has(c));
            return used && !e.closest(allowed);
          })
          .map((e) => e.className || e.tagName);
      });
      assert.deepEqual(stray, []);
      assert.equal(await page.getAttribute('[data-station="needs_you"]', "data-hot"), "true");
      const inside = await page.$eval('[data-station="needs_you"]', (e) => getComputedStyle(e).borderTopColor);
      assert.equal(inside, scheme === "dark" ? "rgb(208, 106, 76)" : "rgb(196, 90, 60)");
      await context.close();
    });
  }
});
