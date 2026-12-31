import assert from "node:assert/strict";
import { copyFileSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { after, before, describe, it } from "node:test";
import { fileURLToPath } from "node:url";
import { launch, open } from "./browser.mjs";
import { snapshot } from "./fixtures.mjs";

const assets = resolve(dirname(fileURLToPath(import.meta.url)), "../../assets/sprites");
const ROLES = ["chief", "eng", "designer", "reviewer", "security", "mechanic", "librarian", "miner"];
const SIZES = [
  { width: 390, height: 844 },
  { width: 1440, height: 900 },
];

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

const cards = (page) =>
  page.$$eval(".captains .captain", (els) =>
    els.map((e) => ({
      role: e.dataset.role,
      state: e.dataset.state,
      badge: e.querySelector(".badge").textContent,
      name: e.querySelector(".name").textContent,
      mark: e.querySelector(".mark").textContent,
      label: e.querySelector(".sprite").getAttribute("aria-label"),
    })),
  );
const card = async (page, role) => (await cards(page)).find((c) => c.role === role);

function customSheet(frames) {
  const dir = mkdtempSync(join(tmpdir(), "team-watch-sprites-"));
  copyFileSync(join(assets, "sheet.png"), join(dir, "sheet.png"));
  writeFileSync(join(dir, "frames.json"), frames(readFileSync(join(assets, "frames.json"), "utf8")));
  return dir;
}

for (const size of SIZES) {
  describe(`the captains strip at ${size.width}x${size.height}`, () => {
    it("shows eight cards in role order above the flow line and leaves the flow line where it was", async () => {
      const { page, context, problems, violations } = await open(browser, snapshot("healthy").url, size);
      assert.deepEqual(
        (await cards(page)).map((c) => c.role),
        ROLES,
      );
      const names = (await cards(page)).map((c) => c.name);
      assert.deepEqual(names, ["Chief", "Eng", "Designer", "Reviewer", "Security", "Mechanic", "Librarian", "Miner"]);
      const box = await page.evaluate(() => {
        const rect = (s) => document.querySelector(s).getBoundingClientRect().toJSON();
        const board = document.querySelector(".board");
        const pad = getComputedStyle(board);
        return {
          strip: rect(".captains"),
          flow: rect(".flow"),
          board: rect(".board"),
          left: parseFloat(pad.paddingLeft) + parseFloat(pad.borderLeftWidth),
          inner: board.clientWidth - parseFloat(pad.paddingLeft) - parseFloat(pad.paddingRight),
        };
      });
      assert.ok(box.strip.bottom <= box.flow.top + 0.5, "the strip is above the flow line");
      assert.equal(box.flow.left, box.board.left + box.left);
      assert.equal(box.flow.width, box.inner);
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), true);
      assert.deepEqual(await violations(), []);
      assert.deepEqual(problems, []);
      assert.equal(await page.$$eval("[style]", (e) => e.length), 0);
      await context.close();
    });

    it("lays the cards out as the strip needs for this width", async () => {
      const { page, context } = await open(browser, snapshot("healthy").url, size);
      const info = await page.$eval(".captains", (strip) => {
        const tops = [...strip.querySelectorAll(".captain")].map((c) => Math.round(c.getBoundingClientRect().top));
        return {
          rows: new Set(tops).size,
          scrolls: strip.scrollWidth > strip.clientWidth,
          overflowX: getComputedStyle(strip).overflowX,
          page: document.documentElement.scrollWidth,
          height: strip.getBoundingClientRect().height,
        };
      });
      if (size.width < 600) {
        assert.equal(info.rows, 1, "one row on a phone");
        assert.equal(info.scrolls, true, "the row scrolls sideways");
        assert.equal(info.overflowX, "auto");
        assert.ok(info.height < 130, `strip is ${info.height}px tall`);
      } else {
        assert.equal(info.rows, 1);
        assert.equal(info.scrolls, false);
      }
      assert.ok(info.page <= size.width, `page is ${info.page}px wide`);
      await context.close();
    });

    it("paints the sheet and runs a steps() animation on an idle sprite", async () => {
      const { page, context } = await open(browser, snapshot("empty").url, size);
      const idle = await page.$$eval('.captain[data-state="idle"]', (e) => e.length);
      assert.equal(idle, 8, "nothing is in hand and no report is dated the host's today");
      const info = await page.evaluate(() => {
        const sprite = document.querySelector('.captain[data-state="idle"][data-role="eng"] .sprite');
        const strip = sprite.querySelector(".cell");
        const animation = strip.getAnimations({ subtree: true }).find((a) => a.animationName === "sprite-play");
        const timing = animation.effect.getTiming();
        return {
          state: animation.playState,
          easing: animation.effect.getKeyframes()[0].easing,
          iterations: timing.iterations,
          duration: timing.duration,
          pixelated: getComputedStyle(strip, "::before").imageRendering,
          image: getComputedStyle(strip, "::before").backgroundImage.slice(0, 26),
        };
      });
      assert.equal(info.state, "running");
      assert.equal(info.easing, "steps(2)");
      assert.equal(info.iterations, Infinity);
      assert.ok(info.duration >= 2000, `idle breathes slowly: ${info.duration} ms`);
      assert.equal(info.pixelated, "pixelated");
      assert.match(info.image, /^url\("data:image\/png;base64/);
      await context.close();
    });

    it("shows the right frame at the right time in every state, as before", async () => {
      const { page, context } = await open(browser, snapshot("empty").url, size);
      const frames = JSON.parse(readFileSync(join(assets, "frames.json"), "utf8")).eng;
      const rows = await page.evaluate(
        ({ states }) => {
          const card = document.querySelector('.captain[data-role="eng"]');
          const sprite = card.querySelector(".sprite");
          const cell = parseFloat(getComputedStyle(sprite).width);
          return Object.fromEntries(
            states.map((state) => {
              card.dataset.state = state;
              const strip = sprite.querySelector(".cell");
              const animation = strip.getAnimations({ subtree: true }).find((a) => a.animationName === "sprite-play");
              animation.pause();
              const timing = animation.effect.getTiming();
              const n = Number(getComputedStyle(sprite).getPropertyValue("--n"));
              const at = (ms) => {
                animation.currentTime = ms;
                return Math.round(-new DOMMatrix(getComputedStyle(strip, "::before").transform).m41 / cell) + 0;
              };
              const shown = Array.from({ length: n }, (_, k) => at(((k + 0.5) / n) * timing.duration));
              return [
                state,
                {
                  duration: timing.duration,
                  easing: animation.effect.getKeyframes()[0].easing,
                  n,
                  shown,
                  wraps: at(timing.duration * 1.01),
                  rowY: getComputedStyle(strip, "::before").backgroundPositionY,
                  cell,
                },
              ];
            }),
          );
        },
        { states: ["idle", "working", "blocked", "done"] },
      );
      const durations = { idle: 2400, working: 600, blocked: 500, done: 1200 };
      let from = 0;
      for (const state of ["idle", "working", "blocked", "done"]) {
        const row = rows[state];
        assert.equal(row.duration, durations[state], `${state} step timing`);
        assert.equal(row.n, frames[state]);
        assert.equal(row.easing, `steps(${frames[state]})`);
        assert.deepEqual(
          row.shown,
          Array.from({ length: frames[state] }, (_, k) => from + k),
          `${state} shows its own frames in order`,
        );
        assert.equal(row.wraps, from, `${state} loops back to its first frame`);
        assert.equal(row.rowY, `${-1 * row.cell}px`, "eng is the second row of the sheet");
        from += frames[state];
      }
      await context.close();
    });

    it("animates only compositor properties in the captains strip", async () => {
      const { page, context } = await open(browser, snapshot("healthy").url, size);
      const running = await page.evaluate(() =>
        document
          .getAnimations()
          .filter((a) => a.effect.target?.closest?.(".captains"))
          .map((a) => ({
            name: a.animationName,
            state: a.playState,
            props: [
              ...new Set(
                a.effect.getKeyframes().flatMap((k) => Object.keys(k).filter((p) => !["offset", "easing", "composite", "computedOffset"].includes(p))),
              ),
            ],
          })),
      );
      assert.ok(running.some((a) => a.name === "sprite-play" && a.state === "running"));
      for (const a of running) {
        assert.ok(a.props.every((p) => p === "transform" || p === "opacity"), `${a.name} animates ${a.props}`);
      }
      assert.equal(running.filter((a) => a.name === "sprite-play").length, 8);
      await context.close();
    });

    it("pauses the sprites while disconnected", async () => {
      const { page, context } = await open(browser, snapshot("empty").url, size);
      const state = await page.evaluate(() => {
        document.querySelector(".app").dataset.conn = "disconnected";
        return document
          .querySelector(".captain .cell")
          .getAnimations({ subtree: true })
          .find((a) => a.animationName === "sprite-play").playState;
      });
      assert.equal(state, "paused");
      await context.close();
    });

    it("counts jobs in a role's hands and picks the state", async () => {
      const { page, context } = await open(browser, snapshot("healthy").url, size);
      const chief = await card(page, "chief");
      assert.equal(chief.state, "working");
      assert.equal(chief.badge, "2");
      const eng = await card(page, "eng");
      assert.equal(eng.state, "blocked");
      assert.equal(eng.mark, "!");
      assert.equal(eng.badge, "4");
      assert.match(eng.label, /Eng, blocked/);
      const reviewer = await card(page, "reviewer");
      assert.equal(reviewer.state, "working");
      assert.equal(reviewer.badge, "1");
      assert.equal((await card(page, "designer")).state, "idle");
      assert.equal((await card(page, "designer")).badge, "0");
      assert.equal((await card(page, "librarian")).state, "idle", "its report is from the host's yesterday");
      assert.equal((await card(page, "miner")).state, "idle");
      await context.close();
    });

    it("shows done for a role that shipped and has nothing in hand", async () => {
      const { page, context } = await open(browser, snapshot("shipped-only").url, size);
      const eng = await card(page, "eng");
      assert.equal(eng.state, "done");
      assert.equal(eng.mark, "✓");
      assert.equal((await card(page, "reviewer")).state, "done");
      await context.close();
    });

    it("marks the librarian done when its report is dated the host's today", async () => {
      const { page, context } = await open(browser, snapshot("reported-today").url, size);
      const librarian = await card(page, "librarian");
      assert.equal(librarian.state, "done");
      assert.equal(librarian.mark, "✓");
      assert.equal((await card(page, "miner")).state, "idle");
      await context.close();
    });

    it("gives a role:design job to the designer, not the engineer", async () => {
      const { page, context } = await open(browser, snapshot("designer").url, size);
      const designer = await card(page, "designer");
      assert.equal(designer.state, "working");
      assert.equal(designer.badge, "1");
      assert.equal((await card(page, "eng")).badge, "0");
      await context.close();
    });

    it("reads ? and points to the reason when a station is unknown", async () => {
      const { page, context } = await open(browser, snapshot("github-down").url, size);
      const reviewer = await card(page, "reviewer");
      assert.equal(reviewer.badge, "?");
      const title = await page.$eval('.captain[data-role="reviewer"] .badge', (e) => e.title);
      assert.match(title, /^Review: reason at the top$/);
      assert.doesNotMatch(title, /gh exited 1/);
      await context.close();
    });

    it("uses sprites.path when it is valid", async () => {
      const dir = customSheet((text) => text.replace('"idle": 2', '"idle": 1'));
      const { page, context } = await open(browser, snapshot("empty", { sprites: { path: dir } }).url, size);
      assert.equal(await page.$(".captains-note"), null);
      const easing = await page.evaluate(() => {
        const sprite = document.querySelector('.captain[data-role="chief"] .sprite');
        return sprite.querySelector(".cell").getAnimations({ subtree: true }).find((a) => a.animationName === "sprite-play").effect.getKeyframes()[0].easing;
      });
      assert.equal(easing, "steps(1)");
      await context.close();
    });

    it("shows the default strip and a ? with the reason for a bad sprites.path", async () => {
      const { page, context } = await open(
        browser,
        snapshot("empty", { sprites: { path: "/nonexistent/sprites" } }).url,
        size,
      );
      assert.equal((await cards(page)).length, 8);
      const note = await page.$eval(".captains-note", (e) => e.textContent);
      assert.match(note, /^\?/);
      assert.match(note, /sprites\.path "\/nonexistent\/sprites"/);
      assert.match(note, /sheet\.png/);
      assert.match(note, /default/i);
      const image = await page.$eval(".captain .cell", (e) => getComputedStyle(e, "::before").backgroundImage.slice(0, 22));
      assert.match(image, /^url\("data:image\/png/);
      await context.close();
    });
  });
}
