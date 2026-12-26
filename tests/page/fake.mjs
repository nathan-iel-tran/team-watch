import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const assets = join(resolve(dirname(fileURLToPath(import.meta.url)), "../.."), "assets");
const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".woff2": "font/woff2",
  ".svg": "image/svg+xml",
};

export class Fake {
  constructor(mode, model) {
    this.mode = mode;
    this.model = JSON.stringify(model);
    this.eventRequests = 0;
    this.streams = new Set();
    this.timers = new Set();
    this.sockets = new Set();
    this.server = createServer((req, res) => this.handle(req, res));
    this.server.on("connection", (s) => (this.sockets.add(s), s.on("close", () => this.sockets.delete(s))));
  }

  handle(req, res) {
    const path = req.url.split("?")[0];
    if (path === "/events") this.eventRequests += 1;
    if (path === "/model") {
      res.writeHead(this.modelStatus ?? 200, { "content-type": "application/json" }).end(this.model);
    } else if (path === "/events" && this.mode === "refuse") {
      res.writeHead(503).end();
    } else if (path === "/events") {
      res.writeHead(200, { "content-type": "text/event-stream", "cache-control": "no-store" });
      if (this.mode === "hang") return;
      res.write(`event: model\ndata: ${this.model}\n\n`);
      this.streams.add(res);
      res.on("close", () => this.streams.delete(res));
      if (this.mode === "healthy") {
        const timer = setInterval(() => res.write(`event: model\ndata: ${this.model}\n\n`), 1000);
        this.timers.add(timer);
        res.on("close", () => {
          clearInterval(timer);
          this.timers.delete(timer);
        });
      }
    } else {
      const file = path === "/" ? "index.html" : path.startsWith("/sprites/") ? join("sprites", "sheet.png") : path.slice(1);
      let body;
      try {
        body = readFileSync(join(assets, file));
      } catch {
        res.writeHead(404).end();
        return;
      }
      const ext = file.slice(file.lastIndexOf("."));
      res.writeHead(200, { "content-type": TYPES[ext] ?? "application/octet-stream" }).end(body);
    }
  }

  send(model) {
    this.model = JSON.stringify(model);
    for (const res of this.streams) res.write(`event: model\ndata: ${this.model}\n\n`);
  }

  listen(port = 0) {
    return new Promise((done) => this.server.listen(port, "127.0.0.1", () => done(this.server.address().port)));
  }

  async stop() {
    for (const timer of this.timers) clearInterval(timer);
    this.timers.clear();
    for (const s of this.sockets) s.destroy();
    await new Promise((done) => this.server.close(done));
  }
}
