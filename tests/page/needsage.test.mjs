import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { Fake } from "./fake.mjs";
import { once } from "./fixtures.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

const NEEDS = '[data-station="needs_you"]';
const metaOf = (page, job) => page.textContent(`${NEEDS} .need:has([data-job="${job}"]) .need-meta`);

function modelWith(edit) {
  const model = once("healthy");
  const jobs = model.stations.needs_you.jobs;
  edit(Object.fromEntries(jobs.map((j) => [`${j.repo.split("/").pop()}#${j.issue}`, j])), model);
  return model;
}

async function served(model, body, options) {
  const fake = new Fake("manual", model);
  const port = await fake.listen();
  const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, options);
  try {
    await page.waitForSelector('[data-conn="live"]');
    await body(page);
  } finally {
    await context.close();
    await fake.stop();
  }
}

describe("the meta line of a Needs you row", () => {
  it("names the kind of stop for each status", async () => {
    const model = modelWith((jobs) => {
      jobs["web#6"].status = "blocked";
    });
    await served(model, async (page) => {
      assert.match(await metaOf(page, "example-owner/web#6"), /^Blocked · waiting /);
      assert.match(await metaOf(page, "example-owner/app#7"), /^Needs your answer · waiting /);
      assert.equal(await metaOf(page, "example-owner/web#13"), "Needs a human");
    });
  });

  it("reads Needs a human for a status it does not know, and CI ? for a CI it does not know", async () => {
    const model = modelWith((jobs) => {
      jobs["web#6"].status = "handoff";
      jobs["web#6"].ended = null;
      jobs["web#6"].started = null;
      jobs["web#6"].pr_url = "https://github.com/example-owner/web/pull/60";
      jobs["web#6"].ci = "mystery";
    });
    await served(model, async (page) => {
      assert.equal(await metaOf(page, "example-owner/web#6"), "Needs a human · PR CI ?");
    });
  });

  it("says Failed for a failed record and counts from ended", async () => {
    const model = modelWith((jobs) => {
      jobs["web#6"].ended = "2026-12-16T20:31:20Z";
    });
    await served(
      model,
      async (page) => {
        assert.equal(await metaOf(page, "example-owner/web#6"), "Failed · waiting 28m");
      },
      { fakeClock: true },
    );
  });

  it("counts a long wait in days with no ago, in the row and in the panel", async () => {
    const model = modelWith((jobs, m) => {
      jobs["web#6"].status = "blocked";
      jobs["web#6"].ended = new Date(Date.parse(m.now) - 78 * 3600 * 1000).toISOString();
    });
    await served(
      model,
      async (page) => {
        assert.equal(await metaOf(page, "example-owner/web#6"), "Blocked · waiting 3d");
        await page.click(`${NEEDS} [data-job="example-owner/web#6"]`);
        assert.equal(await page.textContent("#panel .facts [data-since]"), "3d");
      },
      { fakeClock: true },
    );
  });

  it("falls back to started when there is no ended, and leaves the age out when neither parses", async () => {
    const model = modelWith((jobs) => {
      jobs["app#7"].ended = null;
      jobs["app#7"].started = "2026-12-16T20:31:20Z";
      jobs["web#6"].ended = "not a time";
      jobs["web#6"].started = null;
    });
    await served(
      model,
      async (page) => {
        assert.equal(await metaOf(page, "example-owner/app#7"), "Needs your answer · waiting 28m");
        assert.equal(await metaOf(page, "example-owner/web#6"), "Failed");
        assert.equal(await page.$(`${NEEDS} .need:has([data-job="example-owner/web#6"]) [data-since], ${NEEDS} .need:has([data-job="example-owner/web#6"]) [data-ago]`), null);
      },
      { fakeClock: true },
    );
  });

  it("adds the PR and its CI word only when the job has a PR", async () => {
    const model = modelWith((jobs) => {
      jobs["web#6"].pr_url = "https://github.com/example-owner/web/pull/60";
      jobs["web#6"].ci = "failure";
      jobs["app#7"].pr_url = null;
      jobs["app#7"].ci = "failure";
    });
    await served(model, async (page) => {
      assert.match(await metaOf(page, "example-owner/web#6"), / · PR CI failed$/);
      assert.ok(!/PR/.test(await metaOf(page, "example-owner/app#7")));
    });
  });

  it("keeps the age moving with the tick", async () => {
    const model = modelWith((jobs) => {
      jobs["web#6"].ended = "2026-12-16T20:31:20Z";
    });
    await served(
      model,
      async (page) => {
        const age = () => page.textContent(`${NEEDS} .need:has([data-job="example-owner/web#6"]) .need-meta [data-since]`);
        assert.equal(await age(), "28m");
        await page.clock.fastForward(20000);
        assert.equal(await age(), "29m");
      },
      { fakeClock: true },
    );
  });

  it("keeps every existing element of the row", async () => {
    await served(once("healthy"), async (page) => {
      const parts = await page.$$eval(`${NEEDS} .need:has([data-job="example-owner/app#7"]) > *`, (els) =>
        els.map((e) => e.className.split(" ")[0]),
      );
      assert.deepEqual(parts, ["pill", "need-title", "need-meta", "reason"]);
    });
  });

  it("draws hostile text as text and leaves the meta line alone", async () => {
    const hostile = '<img src=x onerror="window.pwned=1"><b>bold</b>';
    const model = modelWith((jobs) => {
      jobs["web#6"].title = hostile;
      jobs["web#6"].reason = hostile;
      jobs["web#6"].ended = "2026-12-16T20:31:20Z";
    });
    await served(
      model,
      async (page) => {
        const row = `${NEEDS} .need:has([data-job="example-owner/web#6"])`;
        assert.equal(await page.textContent(`${row} .need-title`), hostile);
        assert.equal(await page.textContent(`${row} .reason`), hostile);
        assert.equal(await page.$(`${row} img, ${row} b`), null);
        assert.equal(await page.evaluate(() => window.pwned), undefined);
        assert.equal(await metaOf(page, "example-owner/web#6"), "Failed · waiting 28m");
      },
      { fakeClock: true },
    );
  });

  it("is at least 12px in plain ink at 390px", async () => {
    await served(
      once("healthy"),
      async (page) => {
        const style = await page.$eval(`${NEEDS} .need-meta`, (e) => {
          const probe = document.createElement("i");
          probe.style.color = "var(--ink)";
          document.body.append(probe);
          const ink = getComputedStyle(probe).color;
          probe.remove();
          return { size: Number.parseFloat(getComputedStyle(e).fontSize), colour: getComputedStyle(e).color, ink };
        });
        assert.ok(style.size >= 12, `font is ${style.size}px`);
        assert.equal(style.colour, style.ink);
        assert.ok((await page.evaluate(() => document.documentElement.scrollWidth)) <= 390);
      },
      { width: 390, height: 844 },
    );
  });
});

describe("the Waiting fact in the panel", () => {
  it("shows the same age for a Needs you job and for no other job", async () => {
    const model = modelWith((jobs) => {
      jobs["web#6"].ended = "2026-12-16T20:31:20Z";
    });
    await served(
      model,
      async (page) => {
        await page.click(`${NEEDS} [data-job="example-owner/web#6"]`);
        assert.equal(await page.textContent("#panel .facts [data-since]"), "28m");
        assert.equal(await page.$("#panel .facts [data-ago]"), null);
        await page.click('[data-station="handoff"] [data-job]');
        assert.ok(!/Waiting/.test(await page.textContent("#panel .facts")));
      },
      { fakeClock: true },
    );
  });

  it("keeps the whole row above the sheet at 844x390 and the sheet at 70vh on a tall phone", async () => {
    const probe = (page) =>
      page.evaluate(() => {
        const row = document.querySelector('[data-job="example-owner/app#7"]').closest(".need").getBoundingClientRect();
        const sheet = document.querySelector("#panel").getBoundingClientRect();
        return { bottom: row.bottom, sheetTop: sheet.top, sheetHeight: Number.parseFloat(getComputedStyle(document.querySelector("#panel")).maxHeight), viewport: innerHeight };
      });
    await served(
      once("healthy"),
      async (page) => {
        await page.click('[data-job="example-owner/app#7"]');
        const got = await probe(page);
        assert.ok(got.bottom <= got.sheetTop, JSON.stringify(got));
        assert.ok(Math.abs(got.sheetHeight - got.viewport * 0.6) < 1, JSON.stringify(got));
      },
      { width: 844, height: 390 },
    );
    await served(
      once("healthy"),
      async (page) => {
        await page.click('[data-job="example-owner/app#7"]');
        const got = await probe(page);
        assert.ok(Math.abs(got.sheetHeight - 844 * 0.7) < 1, JSON.stringify(got));
      },
      { width: 390, height: 844 },
    );
  });

  it("is left out when the job has no time", async () => {
    await served(once("healthy"), async (page) => {
      await page.click(`${NEEDS} [data-job="example-owner/web#13"]`);
      assert.ok(!/Waiting/.test(await page.textContent("#panel .facts")));
    });
  });
});

describe("long ages in days", () => {
  const hoursBefore = (model, h) => new Date(Date.parse(model.now) - h * 3600 * 1000).toISOString();

  it("writes an engineer's run past a day as days and hours", async () => {
    const model = once("healthy");
    model.stations.engineers.slots[0].elapsed_s = 78 * 3600 + 20 * 60;
    await served(model, async (page) => {
      assert.equal(await page.textContent(".card .elapsed"), "3d 6h");
    });
  });

  it("writes the GitHub age in days from 24 hours and in hours below", async () => {
    const model = once("healthy");
    model.header.github_at = hoursBefore(model, 49);
    await served(model, async (page) => {
      assert.equal(await page.textContent('[data-meta="github"]'), "GitHub 2d ago");
    });
    model.header.github_at = hoursBefore(model, 23);
    await served(model, async (page) => {
      assert.equal(await page.textContent('[data-meta="github"]'), "GitHub 23h ago");
    });
  });

  it("switches to days at exactly 24 hours and not a second before", async () => {
    const model = modelWith((jobs, m) => {
      jobs["web#6"].status = "blocked";
      jobs["web#6"].ended = hoursBefore(m, 24);
      jobs["app#7"].ended = new Date(Date.parse(m.now) - (86400 - 1) * 1000).toISOString();
    });
    model.header.github_at = hoursBefore(model, 24);
    await served(model, async (page) => {
      assert.equal(await metaOf(page, "example-owner/web#6"), "Blocked · waiting 1d");
      assert.match(await metaOf(page, "example-owner/app#7"), /^Needs your answer · waiting 23h$/);
      assert.equal(await page.textContent('[data-meta="github"]'), "GitHub 1d ago");
    });
  });

  it("switches an engineer's run to days at exactly 24 hours", async () => {
    const model = once("stuck");
    model.stations.engineers.slots[0].elapsed_s = 86400;
    model.stations.engineers.slots[2].elapsed_s = 86399;
    await served(
      model,
      async (page) => {
        const elapsed = await page.$$eval(".card .elapsed", (els) => els.map((e) => e.textContent));
        assert.ok(elapsed.includes("1d 0h") && elapsed.includes("23h 59m"), `${elapsed}`);
      },
      { fakeClock: true },
    );
  });

  it("writes a stale age past a day in days", async () => {
    const model = once("healthy");
    model.stations.intake.state = "unknown";
    model.stations.intake.error = "example-owner: gh exited 1";
    model.stations.intake.jobs = model.stations.intake.jobs.map((j) => ({ ...j, stale_since: hoursBefore(model, 30) }));
    await served(model, async (page) => {
      assert.equal(await page.textContent('[data-station="intake"] .stale-note'), "stale 1d ago");
    });
  });

  it("writes a stuck age past a day in days", async () => {
    const model = once("stuck");
    const gone = model.stations.engineers.slots.find((s) => s.job.issue === 51);
    gone.job.stuck.since = hoursBefore(model, 52);
    await served(model, async (page) => {
      assert.equal(await page.textContent('.card[data-job="example-owner/app#51"] [data-ago]'), "2d ago");
    });
  });

  it("reads zero for an age whose time is ahead of the page clock", async () => {
    const model = modelWith((jobs, m) => {
      jobs["web#6"].ended = new Date(Date.parse(m.now) + 5 * 60 * 1000).toISOString();
    });
    model.header.github_at = new Date(Date.parse(model.now) + 5 * 60 * 1000).toISOString();
    await served(
      model,
      async (page) => {
        assert.equal(await metaOf(page, "example-owner/web#6"), "Failed · waiting 0s");
        assert.equal(await page.textContent('[data-meta="github"]'), "GitHub 0s ago");
      },
      { fakeClock: true },
    );
  });

  it("reads ? for an age with no parseable time", async () => {
    const model = once("open-prs");
    model.header.github_at = "not a time";
    model.prs.jobs[0].created = "not a time";
    await served(model, async (page) => {
      assert.equal(await page.textContent('[data-meta="github"]'), "GitHub ?");
      assert.ok((await page.$$eval("#panel .pr-age", (els) => els.map((e) => e.textContent))).includes("?"));
      assert.equal(await page.$$eval("[data-ago]", (els) => els.filter((e) => /NaN/.test(e.textContent)).length), 0);
    });
  });
});
