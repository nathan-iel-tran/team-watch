import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { serve } from "./chatrig.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

async function withServer(options, body) {
  const server = await serve(options);
  try {
    await body(server);
  } finally {
    await server.stop();
  }
}

async function page(server) {
  const opened = await open(browser, server.url, { cookies: server.cookies });
  await opened.page.waitForSelector('[data-conn="live"]');
  return opened;
}

async function openChat(page, directory = "app") {
  await page.click("#chat-button");
  await page.waitForFunction(() => document.querySelectorAll("#chat-dir option").length > 2);
  await page.selectOption("#chat-dir", { label: directory });
}

async function say(page, text) {
  await page.fill("#chat-prompt", text);
  await page.press("#chat-prompt", "Enter");
}

const exits = (page, count) =>
  page.waitForFunction((n) => document.querySelectorAll(".chat-line.exit").length >= n, count);
const stoppable = (page) => page.waitForFunction(() => document.querySelector(".chat-stop:not(:disabled)"));
const focused = (page) => page.evaluate(() => document.activeElement.id);

async function fakeStream(page) {
  await page.evaluate(() => {
    window.__fake = new EventTarget();
    document.dispatchEvent(new CustomEvent("team-watch:stream", { detail: window.__fake }));
  });
  return (frame) =>
    page.evaluate(
      (data) => window.__fake.dispatchEvent(Object.assign(new Event("chat"), { data })),
      JSON.stringify(frame),
    );
}

function held(context, method, path, { beforeServer = false } = {}) {
  let release;
  const gate = new Promise((done) => (release = done));
  let reached;
  const arrived = new Promise((done) => (reached = done));
  const ready = context.route(path, async (route) => {
    if (route.request().method() !== method) return route.continue();
    if (beforeServer) {
      reached();
      await gate;
      return route.continue();
    }
    const reply = await route.fetch();
    reached();
    await gate;
    await route.fulfill({ response: reply });
  });
  return { ready, arrived, release };
}

describe("chat pane behaviours", () => {
  it("shows the error tail of an exit, and no empty block when there is none", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await say(p, "hostile please");
      await exits(p, 1);
      const tails = await p.$$eval(".chat-line.exit .chat-pre", (n) => n.map((e) => e.textContent));
      assert.equal(tails.length, 1);
      assert.ok(tails[0].includes(server.MARKUP), tails[0]);
      await p.waitForFunction(() => document.querySelector(".chat-status").dataset.busy === "false");
      await say(p, "list the files");
      await exits(p, 2);
      assert.equal(await p.$$eval(".chat-line.exit .chat-pre", (n) => n.length), 1);
      assert.equal(await p.$$eval(".chat-line.exit", (n) => n.at(-1).querySelector("pre")), null);
      await context.close();
    }));

  it("shows nothing from another pane's turn that streams while its own start is pending", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      const start = held(context, "POST", "**/chat");
      await start.ready;
      await say(p, "hang on");
      await start.arrived;
      const inject = await fakeStream(p);
      await inject({ type: "session", turn: "t99", session_id: "sess-other" });
      await inject({ type: "text", turn: "t99", text: "intruder" });
      await inject({ type: "exit", turn: "t99", code: 0, signal: null, stderr: "" });
      start.release();
      await stoppable(p);
      assert.equal(await p.textContent(".chat-status"), "turn running");
      assert.ok(!(await p.textContent("#chat-log")).includes("intruder"));
      assert.equal(await p.$$eval(".chat-line.exit", (n) => n.length), 0);
      await context.unroute("**/chat");
      await p.click(".chat-stop");
      await exits(p, 1);
      assert.equal(await p.$$eval(".chat-line.exit", (n) => n.length), 1);
      assert.ok(!(await p.textContent("#chat-log")).includes("t99"));
      await context.close();
    }));

  it("keeps Stop disabled while a start is pending, also for a resumed message", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await say(p, "list the files");
      await exits(p, 1);
      await p.waitForFunction(() => document.querySelector(".chat-status").dataset.busy === "false");
      const start = held(context, "POST", "**/chat");
      await start.ready;
      await say(p, "hang on");
      await start.arrived;
      assert.equal(await p.textContent(".chat-status"), "turn running");
      assert.equal(await p.isDisabled(".chat-stop"), true);
      start.release();
      await stoppable(p);
      await context.unroute("**/chat");
      await p.click(".chat-stop");
      await exits(p, 2);
      await context.close();
    }));

  it("keeps Stop disabled while a stop is in flight, so it is sent once", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await say(p, "hang on");
      await stoppable(p);
      const stops = [];
      p.on("request", (r) => r.url().endsWith("/chat/stop") && stops.push(r.postData()));
      const stop = held(context, "POST", "**/chat/stop", { beforeServer: true });
      await stop.ready;
      await p.click(".chat-stop");
      await stop.arrived;
      assert.equal(await p.textContent(".chat-status"), "stopping");
      assert.equal(await p.isDisabled(".chat-stop"), true);
      stop.release();
      await exits(p, 1);
      assert.deepEqual(stops, ['{"turn":"t1"}']);
      await context.close();
    }));

  it("puts focus back on the Chat button when the pane closes by button or Escape", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await p.click(".chat-close");
      assert.equal(await focused(p), "chat-button");
      await p.click("#chat-button");
      await p.focus("#chat-prompt");
      await p.press("#chat-prompt", "Escape");
      assert.equal(await p.isHidden("#chat"), true);
      assert.equal(await focused(p), "chat-button");
      await context.close();
    }));

  it("does not carry a tool name from one turn into the next", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await say(p, "list the files");
      await exits(p, 1);
      assert.equal(await p.textContent(".chat-tool.result .chat-tool-name"), "Bash result");
      await p.waitForFunction(() => document.querySelector(".chat-status").dataset.busy === "false");
      await say(p, "hang on");
      await stoppable(p);
      const inject = await fakeStream(p);
      await inject({ type: "tool_result", turn: "t2", id: "toolu_1", content: "late", is_error: false });
      const names = await p.$$eval(".chat-tool.result .chat-tool-name", (n) => n.map((e) => e.textContent));
      assert.deepEqual(names, ["Bash result", "tool result"]);
      await p.click(".chat-stop");
      await exits(p, 2);
      await context.close();
    }));

  it("sends a Content-Type only on requests that have a body", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      const seen = [];
      p.on("request", (r) => {
        const { pathname } = new URL(r.url());
        if (pathname === "/chat" || pathname.startsWith("/chat/")) seen.push([r.method(), pathname, r.headers()["content-type"]]);
      });
      await p.reload();
      await p.waitForSelector('[data-conn="live"]');
      await p.waitForFunction(() => !document.querySelector(".chat-send").disabled);
      await openChat(p);
      await say(p, "list the files");
      await exits(p, 1);
      assert.deepEqual(seen, [
        ["GET", "/chat/turns", undefined],
        ["GET", "/chat/dirs", undefined],
        ["POST", "/chat", "application/json"],
      ]);
      await context.close();
    }));
});
