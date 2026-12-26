import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { copyFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "node:net";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { binary, sources } from "./fixtures.mjs";

const sprites = resolve(dirname(fileURLToPath(import.meta.url)), "../../assets/sprites");

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

function freePort() {
  return new Promise((resolve, reject) => {
    const probe = createServer();
    probe.once("error", reject);
    probe.listen(0, "127.0.0.1", () => {
      const { port } = probe.address();
      probe.close(() => resolve(port));
    });
  });
}

async function serve(name, options) {
  const port = await freePort();
  const { env } = sources(name, options);
  const child = spawn(binary(), ["--no-open", "--port", String(port)], { env, stdio: ["ignore", "pipe", "inherit"] });
  await new Promise((resolve, reject) => {
    child.once("exit", (code) => reject(new Error(`server exited ${code}`)));
    child.stdout.on("data", (chunk) => String(chunk).includes("team-watch on") && resolve());
  });
  const running = () => child.exitCode === null && child.signalCode === null;
  const stop = () => (running() ? new Promise((done) => (child.once("exit", done), child.kill())) : null);
  return { url: `http://127.0.0.1:${port}/`, stop };
}

async function withServer(name, body, options) {
  const server = await serve(name, options);
  try {
    await body(server);
  } finally {
    await server.stop();
  }
}

describe("served page", () => {
  it("is live, loads fonts, and has zero CSP violations and console errors", () =>
    withServer("healthy", async ({ url }) => {
      const { page, context, problems, violations } = await open(browser, url);
      await page.waitForSelector('[data-conn="live"]');
      await page.waitForSelector("[data-job]");
      await page.evaluate(() => document.fonts.ready);
      assert.deepEqual(await violations(), []);
      assert.deepEqual(problems, []);
      assert.equal(await page.$$eval("[style]", (e) => e.length), 0);
      const loaded = await page.evaluate(() => [...document.fonts].filter((f) => f.status === "loaded").length);
      assert.ok(loaded >= 2, `loaded fonts ${loaded}`);
      const csp = await page.evaluate(async () => (await fetch("/")).headers.get("content-security-policy"));
      assert.match(csp, /style-src 'self'/);
      await context.close();
    }));

  it("serves the sprite sheet the strip draws from, under the page CSP", () =>
    withServer("healthy", async ({ url }) => {
      const { page, context, problems, violations } = await open(browser, url);
      await page.waitForSelector('[data-conn="live"]');
      await page.waitForSelector(".captain");
      const sheet = await page.$eval(".captains", (e) => getComputedStyle(e).getPropertyValue("--sheet"));
      assert.match(sheet, /^url\("\/sprites\/[0-9a-f]{16}\.png"\)$/);
      const width = await page.evaluate(
        (css) =>
          new Promise((resolve) => {
            const image = new Image();
            image.onload = () => resolve(image.naturalWidth);
            image.onerror = () => resolve(0);
            image.src = css.slice(5, -2);
          }),
        sheet,
      );
      assert.equal(width, 160);
      assert.deepEqual(await violations(), []);
      assert.deepEqual(problems, []);
      await context.close();
    }));

  it("draws the default sheet and says why when the browser cannot decode the custom one", async () => {
    const art = mkdtempSync(join(tmpdir(), "team-watch-art-"));
    copyFileSync(join(sprites, "sheet.png"), join(art, "sheet.png"));
    copyFileSync(join(sprites, "frames.json"), join(art, "frames.json"));
    await withServer(
      "healthy",
      async ({ url }) => {
        const { page, context, violations } = await open(browser, url);
        await context.route(/\/sprites\/[0-9a-f]{16}\.png$/, (route) =>
          route.fulfill({ status: 200, contentType: "image/png", body: "not an image" }),
        );
        await page.reload();
        await page.waitForSelector(".captains-note");
        const note = await page.$eval(".captains-note", (e) => e.textContent);
        assert.match(note, /^\?/);
        assert.match(note, /could not be decoded/);
        assert.match(note, /default/i);
        const sheet = await page.$eval(".captains", (e) => getComputedStyle(e).getPropertyValue("--sheet"));
        assert.match(sheet, /\/sprites\/default\.png/);
        const width = await page.evaluate(
          (css) =>
            new Promise((resolve) => {
              const image = new Image();
              image.onload = () => resolve(image.naturalWidth);
              image.onerror = () => resolve(0);
              image.src = css.trim().slice(5, -2);
            }),
          sheet,
        );
        assert.equal(width, 160);
        assert.equal((await page.$$(".captain")).length, 8);
        assert.deepEqual(await violations(), []);
        await context.close();
      },
      { sprites: { path: art } },
    );
  });

  it("renders a hostile title and a javascript: PR as text when served live", () =>
    withServer("hostile", async ({ url }) => {
      const { page, context, problems, violations } = await open(browser, url);
      await page.waitForSelector('[data-conn="live"]');
      await page.click('[data-station="engineers"] [data-job]');
      const text = await page.textContent("#panel");
      assert.ok(text.includes("javascript:alert(1)"));
      assert.equal(await page.$$eval("img, [href^='javascript' i]", (e) => e.length), 0);
      assert.equal(await page.$eval('[data-station="engineers"] [data-job]', (e) => e.title.includes("<img src=x")), true);
      assert.deepEqual(await violations(), []);
      assert.deepEqual(problems, []);
      await context.close();
    }));

  it("looks disconnected, not live, when the event stream is lost", () =>
    withServer("healthy", async (server) => {
      const { page, context } = await open(browser, server.url);
      await page.waitForSelector('[data-conn="live"]');
      await server.stop();
      await page.waitForSelector('[data-conn="disconnected"]', { timeout: 15000 });
      assert.match(await page.textContent("#notes"), /Disconnected/);
      const opacity = (selector) => page.$eval(selector, (e) => getComputedStyle(e).opacity);
      assert.equal(await opacity(".board"), "1");
      for (const graphic of [".board .node", ".board .rail", ".board .dot", ".board .ret-escalated .stroke"]) {
        assert.equal(await opacity(graphic), "0.5", graphic);
      }
      await context.close();
    }));

  it("greys the countdown and the engineer card refs when the event stream is lost", () =>
    withServer("healthy", async (server) => {
      const frozen = { dark: "rgb(161, 156, 150)", light: "rgb(95, 90, 84)" };
      const opened = {};
      for (const scheme of Object.keys(frozen)) {
        opened[scheme] = await open(browser, server.url, { scheme });
        await opened[scheme].page.waitForSelector('[data-conn="live"]');
        await opened[scheme].page.waitForSelector(".board .card .ref");
      }
      await server.stop();
      for (const [scheme, { page, context }] of Object.entries(opened)) {
        await page.waitForSelector('[data-conn="disconnected"]', { timeout: 15000 });
        const color = (selector) => page.$eval(selector, (e) => getComputedStyle(e).color);
        for (const selector of [".board .clock", ".board .card .ref"]) {
          assert.equal(await color(selector), frozen[scheme], `${scheme} ${selector}`);
        }
        await context.close();
      }
    }));
});
