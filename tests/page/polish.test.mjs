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

const SIZES = [
  { width: 390, height: 844 },
  { width: 1280, height: 800 },
];

async function served(model, size, body) {
  const fake = new Fake("manual", model);
  const port = await fake.listen();
  const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, { ...size, timezoneId: "Australia/Sydney" });
  try {
    await page.waitForSelector('[data-conn="live"]');
    await body(page);
  } finally {
    await context.close();
    await fake.stop();
  }
}

const pageText = (page) => page.evaluate(() => document.body.innerText);
const count = (text, part) => text.split(part).length - 1;

for (const size of SIZES) {
  describe(`page polish at ${size.width}x${size.height}`, () => {
    it("shows the dispatch countdown once, in the header, on every panel view", async () => {
      const model = once("healthy");
      const jobs = model.stations.intake.jobs;
      while (jobs.length < 9) jobs.push({ ...jobs[0], issue: 900 + jobs.length });
      await served(model, size, async (page) => {
        const exactlyOnce = async (view) => {
          assert.equal(await page.$$eval("[data-countdown]", (n) => n.length), 1, view);
          assert.equal(await page.$$eval("#panel [data-countdown]", (n) => n.length), 0, view);
          assert.equal(await page.$$eval('[data-meta="tick"] [data-countdown]', (n) => n.length), 1, view);
          const clock = await page.textContent("[data-countdown]");
          assert.match(clock, /^\d+:\d\d$/, view);
          assert.equal(count(await pageText(page), clock), 1, view);
        };
        await exactlyOnce("overview");
        await page.click("[data-job]");
        assert.equal(await page.getAttribute("#panel", "data-open"), "true");
        await exactlyOnce("job");
        await page.keyboard.press("Escape");
        await page.click(".more");
        assert.equal(await page.getAttribute("#panel", "data-open"), "true");
        await exactlyOnce("list");
        await page.keyboard.press("Escape");
        await page.click("#keys-button");
        await exactlyOnce("help");
      });
    });

    it("shows a failed source's reason once and points to it elsewhere", async () => {
      const { page, context } = await open(browser, snapshot("github-down").url, size);
      const reason = await page.$eval("#notes .source", (e) => e.textContent.replace(/^GitHub: /, ""));
      assert.ok(reason.length > 20, reason);
      const text = await pageText(page);
      assert.equal(count(text, reason), 1, text);
      assert.match(await page.textContent("#panel"), /GitHub failed, reason at the top/);
      assert.match(await page.textContent("#panel"), /failed, reason at the top/);
      await context.close();
    });

    it("tells an empty station from one that failed to read", async () => {
      const { page, context } = await open(browser, snapshot("empty").url, size);
      for (const name of ["intake", "dispatch", "review", "shipped"]) {
        const jobs = `[data-station="${name}"] .jobs`;
        assert.equal(await page.textContent(`${jobs} .empty`), "none", name);
        assert.equal(await page.$(`${jobs} .empty-mark`), null, name);
      }
      await context.close();
      const down = await open(browser, snapshot("github-down").url, size);
      const states = await down.page.$$eval("[data-station]", (all) =>
        all
          .filter((s) => s.dataset.state && s.dataset.state !== "ok" && s.querySelector(".empty-mark"))
          .map((s) => ({ name: s.dataset.station, none: !!s.querySelector(".empty"), mark: s.querySelector(".empty-mark").textContent })),
      );
      assert.ok(states.length > 0);
      for (const s of states) {
        assert.equal(s.mark, "?", s.name);
        assert.equal(s.none, false, s.name);
      }
      await down.context.close();
    });

    it("sets uppercase labels at 12px", async () => {
      const { page, context } = await open(browser, snapshot("healthy").url, size);
      const sizes = await page.$$eval(".label, .panel-title, .stuck-tag", (all) =>
        [...new Set(all.map((e) => getComputedStyle(e).fontSize))],
      );
      assert.deepEqual(sizes, ["12px"]);
      await context.close();
    });

    it("says closed or title unavailable on a Needs you row with no title, in the row and the footer", async () => {
      const model = once("healthy");
      const [first, second] = model.stations.needs_you.jobs;
      first.title = null;
      first.closed = true;
      second.title = null;
      delete second.closed;
      model.needs_you_first = { ref: `${first.repo}#${first.issue}`, title: null, reason: first.reason };
      await served(model, size, async (page) => {
        const rows = await page.$$eval('[data-station="needs_you"] .need', (all) =>
          all.map((r) => [r.querySelector(".ref").textContent, r.querySelector(".need-title")?.textContent]),
        );
        assert.deepEqual(rows[0], [`#${first.issue}`, "closed"]);
        assert.deepEqual(rows[1], [`#${second.issue}`, "title unavailable"]);
        assert.match(await page.textContent('[data-foot="needs"]'), new RegExp(`#${first.issue} · closed$`));
      });
    });

    it("keeps a failed job's reason out of the footer", async () => {
      const model = once("healthy");
      const failed = model.stations.needs_you.jobs.find((j) => j.status === "failed");
      assert.ok(failed && failed.reason);
      model.needs_you_first = { ref: `${failed.repo}#${failed.issue}`, title: failed.title, reason: failed.reason };
      await served(model, size, async (page) => {
        const foot = await page.textContent('[data-foot="needs"]');
        assert.match(foot, / failed$/);
        assert.ok(!foot.includes(failed.reason), foot);
      });
    });

    it("counts PRs merged by hand in the footer, and shows ? while GitHub is unknown", async () => {
      const model = once("healthy");
      model.today.by_hand = 3;
      await served(model, size, async (page) => {
        assert.match(await page.textContent('[data-foot="today"]'), /^Today 1 shipped · 3 merged by hand · 1 failed/);
      });
      model.today.by_hand = null;
      await served(model, size, async (page) => {
        assert.match(await page.textContent('[data-foot="today"]'), /· \? merged by hand ·/);
      });
    });

    it("names no failed source for an unknown queue when every source is ok", async () => {
      const model = once("healthy");
      model.up_next.claims = null;
      model.up_next.claims_unknown_because = ["truncated"];
      model.header.truncated = true;
      for (const source of Object.values(model.sources)) assert.equal(source.ok, true);
      await served(model, size, async (page) => {
        const note = await page.textContent("#panel .queue-note");
        assert.match(note, /^The queue is unknown because the list was cut off, see the note at the top\./);
        assert.doesNotMatch(note, /failed/);
      });
    });

    it("shows times without seconds and drops the day when it is the model's day", async () => {
      const model = once("healthy");
      assert.equal(model.up_next.librarian.at, "2026-12-17T14:00:00Z");
      await served(model, size, async (page) => {
        assert.equal(await page.textContent("#panel dd"), "18 Dec 01:00");
      });
      model.up_next.librarian.at = "2026-12-17T03:00:00Z";
      await served(model, size, async (page) => {
        assert.equal(await page.textContent("#panel dd"), "14:00");
      });
    });
  });
}

describe("the Disconnected banner", () => {
  it("always carries the day of the model it shows", async () => {
    const model = once("healthy");
    model.now = new Date().toISOString();
    const fake = new Fake("manual", model);
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, SIZES[0]);
    try {
      await page.waitForSelector('[data-conn="live"]');
      await fake.stop();
      await page.waitForSelector('[data-conn="disconnected"]', { timeout: 15000 });
      assert.match(await page.textContent("#notes"), /Showing the model from \d{1,2} [A-Z][a-z]{2} \d{2}:\d{2}\./);
    } finally {
      await context.close();
      await fake.stop().catch(() => {});
    }
  });
});

describe("an unknown's cause comes from the model and its reason shows once", () => {
  it("points to GitHub's failure and shows its reason once", async () => {
    const model = once("github-down");
    assert.ok(model.up_next.claims_unknown_because.includes("github"));
    await served(model, SIZES[1], async (page) => {
      assert.match(await page.textContent("#panel .queue-note"), /GitHub failed, reason at the top/);
      const reason = model.sources.github.error;
      assert.ok(reason.length > 10, reason);
      assert.equal(count(await pageText(page), reason), 1);
    });
  });

  it("points to the run records' failure and shows its reason once", async () => {
    const model = once("records-down");
    assert.ok(model.up_next.claims_unknown_because.includes("records"));
    await served(model, SIZES[1], async (page) => {
      assert.match(await page.textContent("#panel .queue-note"), /Run records failed, reason at the top/);
      const reason = model.sources.local.error.replace(/^records: /, "");
      assert.ok(reason.length > 10, reason);
      assert.equal(count(await pageText(page), reason), 1);
    });
  });

  it("points to the scope's failure", async () => {
    const model = once("healthy");
    model.up_next.claims = null;
    model.up_next.claims_unknown_because = ["scope"];
    model.sources.scope = { ok: false, error: "team-status exited 2", at: model.now };
    await served(model, SIZES[1], async (page) => {
      assert.match(await page.textContent("#panel .queue-note"), /Scope failed, reason at the top/);
      assert.equal(count(await pageText(page), "team-status exited 2"), 1);
    });
  });

  it("points to the config's failure", async () => {
    const model = once("healthy");
    model.up_next.claims = null;
    model.up_next.claims_unknown_because = ["config"];
    await served(model, SIZES[1], async (page) => {
      assert.match(await page.textContent("#panel .queue-note"), /config failed, reason at the top/);
    });
  });

  it("renders truncation as a pointer to the cut-off note and shows that note once", async () => {
    const model = once("truncated");
    assert.deepEqual(model.up_next.claims_unknown_because, ["truncated"]);
    await served(model, SIZES[1], async (page) => {
      assert.match(await page.textContent("#panel .queue-note"), /the list was cut off, see the note at the top/);
      assert.equal(count(await pageText(page), "may be cut off"), 1);
    });
  });

  it("blames only truncation when the schedule also failed, and shows the schedule error once", async () => {
    const model = once("truncated");
    model.sources.schedule = { ok: false, error: "no timer installed", at: model.now };
    model.header.next_tick = null;
    model.header.next_tick_cause = "schedule";
    await served(model, SIZES[1], async (page) => {
      const note = await page.textContent("#panel .queue-note");
      assert.match(note, /cut off/);
      assert.doesNotMatch(note, /Schedule/);
      assert.match(await page.textContent("#panel .panel-title + .caption"), /^Schedule failed, reason at the top/);
      assert.equal(count(await pageText(page), "no timer installed"), 1);
    });
  });

  it("keeps the reason out of every attribute too, not only the text", async () => {
    const model = once("github-down");
    const reason = model.sources.github.error;
    await served(model, SIZES[1], async (page) => {
      const held = await page.$$eval("[title], [aria-label]", (all) =>
        all.flatMap((e) => [e.getAttribute("title"), e.getAttribute("aria-label")]).filter(Boolean),
      );
      assert.ok(held.length > 0);
      assert.deepEqual(held.filter((v) => v.includes("HTTP 502")), []);
      assert.equal(count(await pageText(page), reason), 1);
    });
  });

  it("points the Librarian and Miner rows to the banner when the schedule failed", async () => {
    const model = once("schedule-down");
    assert.equal(model.up_next.librarian.cause, "schedule");
    assert.equal(model.up_next.miner.cause, "schedule");
    await served(model, SIZES[1], async (page) => {
      const rows = await page.$$eval("#panel .facts dd", (all) => all.map((d) => d.textContent));
      assert.deepEqual(rows.slice(0, 2), ["? Schedule failed, reason at the top", "? Schedule failed, reason at the top"]);
    });
  });
});
