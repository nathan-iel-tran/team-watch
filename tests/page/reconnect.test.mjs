import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { dirname, join, resolve } from "node:path";
import { after, before, describe, it } from "node:test";
import { fileURLToPath } from "node:url";
import { launch, open } from "./browser.mjs";
import { once } from "./fixtures.mjs";

const assets = join(resolve(dirname(fileURLToPath(import.meta.url)), "../.."), "assets");
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2", ".svg": "image/svg+xml" };

let browser;
let model;
before(async () => {
  browser = await launch();
  model = JSON.stringify(once("healthy"));
});
after(async () => {
  await browser.close();
});

class Fake {
  constructor(mode) {
    this.mode = mode;
    this.sockets = new Set();
    this.server = createServer((req, res) => this.handle(req, res));
    this.server.on("connection", (s) => (this.sockets.add(s), s.on("close", () => this.sockets.delete(s))));
  }

  handle(req, res) {
    const path = req.url.split("?")[0];
    if (path === "/model") {
      res.writeHead(this.modelStatus ?? 200, { "content-type": "application/json" }).end(model);
    } else if (path === "/events") {
      res.writeHead(200, { "content-type": "text/event-stream", "cache-control": "no-store" });
      if (this.mode === "hang") return;
      res.write(`event: model\ndata: ${model}\n\n`);
      if (this.mode === "healthy") this.timer = setInterval(() => res.write(`event: model\ndata: ${model}\n\n`), 1000);
    } else {
      const file = path === "/" ? "index.html" : path.slice(1);
      try {
        const ext = file.slice(file.lastIndexOf("."));
        res.writeHead(200, { "content-type": TYPES[ext] ?? "application/octet-stream" }).end(readFileSync(join(assets, file)));
      } catch {
        res.writeHead(404).end();
      }
    }
  }

  listen(port = 0) {
    return new Promise((done) => this.server.listen(port, "127.0.0.1", () => done(this.server.address().port)));
  }

  async stop() {
    clearInterval(this.timer);
    for (const s of this.sockets) s.destroy();
    await new Promise((done) => this.server.close(done));
  }
}

const state = (page) => page.getAttribute("[data-conn]", "data-conn");

describe("event stream loss", () => {
  it("calls a silent but open stream disconnected after 30 s and reconnects by itself", async () => {
    const fake = new Fake("silent");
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
    const fake = new Fake("healthy");
    const port = await fake.listen();
    const { page, context } = await open(browser, `http://127.0.0.1:${port}/`, { fakeClock: true });
    let again;
    try {
      await page.waitForSelector('[data-conn="live"]');
      await fake.stop();
      await page.waitForSelector('[data-conn="disconnected"]');
      assert.match(await page.textContent("#notes"), /Disconnected/);
      again = new Fake("healthy");
      await again.listen(port);
      await page.waitForSelector('[data-conn="live"]', { timeout: 20000 });
    } finally {
      await context.close();
      await again?.stop();
    }
  });

  it("reports the failed confirmation when a silent stream's /model also fails", async () => {
    const fake = new Fake("silent");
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
