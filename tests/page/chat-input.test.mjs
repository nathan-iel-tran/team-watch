import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch } from "./browser.mjs";
import { exits, openChat, openPage, say, texts, withServer } from "./chat.helpers.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

const page = (server, size) => openPage(browser, server, size);

describe("chat panel: input, errors and event frames", () => {
  it("does not show an unreadable event while no turn runs, and logs it", () =>
    withServer({}, async (server) => {
      const { page: p, context, problems } = await page(server);
      await p.evaluate(() => {
        window.__fake = new EventTarget();
        document.dispatchEvent(new CustomEvent("team-watch:stream", { detail: window.__fake }));
        window.__fake.dispatchEvent(Object.assign(new Event("chat"), { data: "{not json", lastEventId: "900001" }));
      });
      assert.equal(await p.$$eval("#chat-log > *", (n) => n.length), 0);
      assert.ok(problems.some((m) => m.includes("A chat event could not be read")), problems.join());
      await context.close();
    }));

  it("sends on Enter and adds a line on Shift+Enter", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await p.fill("#chat-prompt", "first");
      await p.press("#chat-prompt", "Shift+Enter");
      await p.type("#chat-prompt", "second");
      assert.equal(await p.$eval("#chat-prompt", (e) => e.value), "first\nsecond");
      assert.equal(await p.$$eval(".chat-line.you", (n) => n.length), 0);
      assert.deepEqual(server.argv(), []);
      await p.press("#chat-prompt", "Enter");
      await exits(p, 1);
      assert.equal((await texts(p, ".chat-line.you"))[0], "first\nsecond");
      await context.close();
    }));

  it("needs a directory, and says so", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await p.click("#chat-button");
      await p.waitForFunction(() => document.querySelectorAll("#chat-dir option").length > 2);
      await say(p, "hello");
      assert.equal(await p.textContent(".chat-line.note"), "Pick a directory first.");
      assert.equal(await p.$eval("#chat-prompt", (e) => e.value), "hello");
      assert.deepEqual(server.argv(), []);
      await context.close();
    }));

  it("keeps the log at the bottom unless the reader scrolled up", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server, { width: 1280, height: 800 });
      await openChat(p);
      await say(p, "slow stream");
      await p.waitForFunction(() => document.querySelectorAll(".chat-line.claude").length >= 12);
      const gap = () => p.$eval("#chat-log", (e) => e.scrollHeight - e.scrollTop - e.clientHeight);
      assert.ok((await gap()) <= 24, `pinned, gap ${await gap()}`);
      await p.$eval("#chat-log", (e) => (e.scrollTop = 0));
      const before = await p.$$eval(".chat-line.claude", (n) => n.length);
      await p.waitForFunction((n) => document.querySelectorAll(".chat-line.claude").length >= n + 8, before);
      assert.equal(await p.$eval("#chat-log", (e) => e.scrollTop), 0);
      await exits(p, 1);
      await say(p, "again");
      await exits(p, 2);
      assert.ok((await gap()) <= 24, `after send, gap ${await gap()}`);
      await context.close();
    }));

  it("hears every stream the page opens, the first one included", () =>
    withServer({}, async (server) => {
      const context = await browser.newContext();
      await context.addCookies(server.cookies);
      const p = await context.newPage();
      await p.addInitScript(() => {
        window.__streams = 0;
        document.addEventListener("team-watch:stream", () => (window.__streams += 1));
      });
      await p.goto(server.url);
      await p.waitForSelector('[data-conn="live"]');
      assert.equal(await p.evaluate(() => window.__streams), 1);
      await context.close();
    }));

  it("reports a refused start and gives the prompt back", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await context.route("**/chat", (route) => route.fulfill({ status: 401, body: "unauthorized\n" }));
      await say(p, "hello");
      await p.waitForSelector(".chat-line.error");
      assert.match(await p.textContent(".chat-line.error"), /Not sent: 401 .*open the link team-watch printed/);
      assert.equal(await p.$eval("#chat-prompt", (e) => e.value), "hello");
      assert.equal(await p.isEnabled(".chat-send"), true);
      await context.close();
    }));

  it("says the directory list failed, keeps the picker empty and tries again on the next open", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await context.route("**/chat/dirs", (route) => route.fulfill({ status: 500, body: "" }));
      await p.click("#chat-button");
      await p.waitForSelector(".chat-line.error");
      assert.match(await p.textContent(".chat-line.error"), /^Could not list directories: 500 Internal Server Error$/);
      assert.equal(await p.$$eval("#chat-dir option", (n) => n.length), 0);
      await context.unroute("**/chat/dirs");
      await p.click(".chat-close");
      await p.click("#chat-button");
      await p.waitForFunction(() => document.querySelectorAll("#chat-dir option").length > 2);
      assert.equal(await p.$$eval(".chat-line.error", (n) => n.length), 1);
      await context.close();
    }));

  it("says so when the directory list was cut off", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      const listing = { root: server.root, dirs: ["app"], truncated: true };
      await context.route("**/chat/dirs", (route) => route.fulfill({ status: 200, json: listing }));
      await p.click("#chat-button");
      await p.waitForSelector(".chat-line.note");
      assert.equal(await p.textContent(".chat-line.note"), "The directory list was cut off at 500 names.");
      await context.close();
    }));

  const FRAMES = [
    ["tool input null", { type: "tool_use", id: "a", name: "T", input: null }, ["T", "", ""]],
    ["tool input absent", { type: "tool_use", id: "a", name: "T" }, ["T", "", ""]],
    ["tool input a string", { type: "tool_use", id: "a", name: "T", input: "plain  words" }, ["T", "plain words", '"plain  words"']],
    ["tool input a number", { type: "tool_use", id: "a", name: "T", input: 5 }, ["T", "5", "5"]],
    ["tool input with a known key", { type: "tool_use", id: "a", name: "T", input: { x: "first", command: "ls" } }, ["T", "ls", '{\n  "x": "first",\n  "command": "ls"\n}']],
    ["tool input with only an unlisted string", { type: "tool_use", id: "a", name: "T", input: { n: 1, old_string: "was" } }, ["T", "was", '{\n  "n": 1,\n  "old_string": "was"\n}']],
    ["tool input with no string", { type: "tool_use", id: "a", name: "T", input: { todos: [1] } }, ["T", '{"todos":[1]}', '{\n  "todos": [\n    1\n  ]\n}']],
    ["result content a string", { type: "tool_result", id: "a", content: "one\ntwo" }, ["T result", "one", "one\ntwo"]],
    ["result content an array of text blocks", { type: "tool_result", id: "a", content: [{ type: "text", text: "p" }, { type: "text", text: "q" }] }, ["T result", "p", "p\nq"]],
    ["result content an array with a block that has no text", { type: "tool_result", id: "a", content: [{ type: "image" }] }, ["T result", "{",'{\n  "type": "image"\n}']],
    ["tool input of exactly 80 characters is not cut", { type: "tool_use", id: "a", name: "T", input: "b".repeat(80) }, ["T", "b".repeat(80), JSON.stringify("b".repeat(80))]],
    ["tool input of 81 characters is cut to 79 and an ellipsis", { type: "tool_use", id: "a", name: "T", input: "c".repeat(81) }, ["T", `${"c".repeat(79)}…`, JSON.stringify("c".repeat(81))]],
    ["result content an array with a null block", { type: "tool_result", id: "a", content: [null] }, ["T result", "(empty)", ""]],
    ["result content an object", { type: "tool_result", id: "a", content: { k: 1 } }, ["T result", "{", '{\n  "k": 1\n}']],
    ["result content null", { type: "tool_result", id: "a", content: null }, ["T result", "(empty)", ""]],
    ["result content absent and failed", { type: "tool_result", id: "a", is_error: true }, ["T failed", "(empty)", ""]],
    ["result that failed with no text", { type: "result", is_error: true }, "The turn failed."],
    ["result that failed with a reason", { type: "result", is_error: true, text: "rate limited" }, "rate limited"],
    ["error", { type: "error", message: "malformed line" }, "malformed line"],
    ["unknown type", { type: "bogus" }, "Unrecognised chat event: bogus"],
    ["no type", {}, "Unrecognised chat event: undefined"],
    ["unreadable frame", "{not json", /^A chat event could not be read: /],
  ];

  it("turns every kind of frame into one fixed shape on screen", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await say(p, "hang on");
      await p.waitForFunction(() => document.querySelector(".chat-stop:not(:disabled)"));
      const turn = await p.evaluate(
        () =>
          new Promise((done) => {
            const source = new EventSource("/events");
            source.addEventListener("chat", (m) => (source.close(), done(JSON.parse(m.data).turn)));
          }),
      );
      await p.evaluate(() => {
        window.__fake = new EventTarget();
        document.dispatchEvent(new CustomEvent("team-watch:stream", { detail: window.__fake }));
      });
      let seq = 900000;
      const send = (frame) =>
        p.evaluate(
          ([data, id]) => window.__fake.dispatchEvent(Object.assign(new Event("chat"), { data, lastEventId: id })),
          [typeof frame === "string" ? frame : JSON.stringify(frame), String((seq += 1))],
        );
      const last = () =>
        p.$eval("#chat-log", (log) => {
          const node = log.lastElementChild;
          if (node.tagName !== "DETAILS") return node.textContent;
          return [".chat-tool-name", ".chat-tool-sum", ".chat-pre"].map((s) => node.querySelector(s).textContent);
        });
      for (const [what, frame, expected] of FRAMES) {
        await send(typeof frame === "string" ? frame : { turn, ...frame });
        const shown = await last();
        if (expected instanceof RegExp) assert.match(shown, expected, what);
        else assert.deepEqual(shown, expected, what);
      }
      await p.evaluate((id) => {
        const frame = Object.assign(new Event("chat"), { data: JSON.stringify({ type: "text", turn: id, text: "twice" }) });
        window.__fake.dispatchEvent(frame);
        window.__fake.dispatchEvent(frame);
      }, turn);
      assert.equal((await texts(p, ".chat-line.claude")).filter((t) => t === "twice").length, 2);
      await send({ turn, type: "exit", code: null, signal: null, stderr: "" });
      assert.match(await last(), /Turn .* ended: exit \?/);
      assert.equal(await p.textContent(".chat-status"), "");
      await context.close();
    }));

  it("closes on Escape except from the picker, and ignores a key aimed at the document", () =>
    withServer({}, async (server) => {
      const { page: p, context, problems } = await page(server);
      await openChat(p);
      await p.focus("#chat-dir");
      await p.press("#chat-dir", "Escape");
      assert.equal(await p.isVisible("#chat"), true);
      await p.evaluate(() => document.dispatchEvent(new KeyboardEvent("keydown", { key: "j" })));
      await p.press("#chat-prompt", "Escape");
      assert.equal(await p.isHidden("#chat"), true);
      assert.deepEqual(problems, []);
      await context.close();
    }));

  it("keeps what the reader typed while a start failed, and puts the prompt back only into an empty box", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await context.route("**/chat", async (route) => {
        await p.fill("#chat-prompt", "typed meanwhile");
        await route.fulfill({ status: 500, body: "boom" });
      });
      await say(p, "first try");
      await p.waitForSelector(".chat-line.error");
      assert.match(await p.textContent(".chat-line.error"), /^Not sent: 500 boom$/);
      assert.equal(await p.$eval("#chat-prompt", (e) => e.value), "typed meanwhile");
      await context.close();
    }));
});
