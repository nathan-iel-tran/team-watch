import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch } from "./browser.mjs";
import { exits, idle, openChat, openPage, say, texts, withServer } from "./chat.helpers.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

const page = (server, size) => openPage(browser, server, size);

describe("chat panel: running turns, stop and reload", () => {
  it("takes a turn that is running after a reload back and stops it by its turn id", () =>
    withServer({}, async (server) => {
      const { page: p, context, problems } = await page(server);
      await openChat(p);
      await say(p, "hang on");
      await p.waitForFunction(() => document.querySelector(".chat-stop:not(:disabled)"));
      await p.reload();
      await p.waitForSelector('[data-conn="live"]');
      await p.waitForFunction(() => document.querySelector(".chat-status")?.dataset.busy === "true");
      await p.waitForFunction(() => document.querySelector(".chat-stop:not(:disabled)"));
      await p.click("#chat-button");
      assert.equal(await p.isDisabled(".chat-send"), true);
      const stops = [];
      p.on("request", (r) => r.url().endsWith("/chat/stop") && stops.push(r.postData()));
      await p.click(".chat-stop");
      await exits(p, 1);
      assert.deepEqual(stops, ['{"turn":"t1"}']);
      assert.match(await p.textContent(".chat-line.exit"), /killed by signal 15/);
      await idle(p);
      assert.deepEqual(problems, []);
      await context.close();
    }));

  it("ends a turn that exited while its live list was still loading", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await say(p, "hang on");
      await p.waitForFunction(() => document.querySelector(".chat-stop:not(:disabled)"));
      const [cookie] = server.cookies;
      const headers = {
        Cookie: `${cookie.name}=${cookie.value}`,
        Origin: new URL(server.url).origin,
        "Content-Type": "application/json",
      };
      let release;
      const gate = new Promise((done) => (release = done));
      let entered;
      const inside = new Promise((done) => (entered = done));
      await context.route("**/chat/turns", async (route) => {
        const response = await route.fetch();
        await fetch(`${server.url}chat/stop`, { method: "POST", headers, body: JSON.stringify({ turn: "t1" }) });
        for (let i = 0; i < 100; i += 1) {
          const left = await (await fetch(`${server.url}chat/turns`, { headers })).json();
          if (left.turns.length === 0) break;
          await new Promise((done) => setTimeout(done, 50));
        }
        await new Promise((done) => setTimeout(done, 300));
        entered();
        await gate;
        await route.fulfill({ response });
      });
      await p.reload();
      await inside;
      assert.equal(await p.isDisabled(".chat-send"), true, "no send while the list loads");
      release();
      await idle(p);
      await p.click("#chat-button");
      await exits(p, 1);
      assert.match(await p.textContent(".chat-line.exit"), /killed by signal 15/);
      assert.equal(await p.isEnabled(".chat-send"), true);
      assert.equal(await p.isDisabled(".chat-stop"), true);
      await context.close();
    }));

  it("stops every live turn it takes back after a reload", () =>
    withServer({}, async (server) => {
      const a = await page(server);
      const b = await page(server);
      for (const { page: p } of [a, b]) {
        await openChat(p);
        await say(p, "hang on");
        await p.waitForFunction(() => document.querySelector(".chat-stop:not(:disabled)"));
      }
      await a.page.reload();
      await a.page.waitForSelector('[data-conn="live"]');
      await a.page.click("#chat-button");
      await a.page.waitForFunction(() => document.querySelector(".chat-stop:not(:disabled)"));
      const stops = [];
      a.page.on("request", (r) => r.url().endsWith("/chat/stop") && stops.push(r.postData()));
      await a.page.click(".chat-stop");
      await exits(a.page, 2);
      assert.deepEqual(stops.sort(), ['{"turn":"t1"}', '{"turn":"t2"}']);
      await idle(a.page);
      assert.equal(await a.page.isEnabled(".chat-send"), true);
      await a.context.close();
      await b.context.close();
    }));

  it("stops a running turn", () =>
    withServer({}, async (server) => {
      const { page: p, context, problems } = await page(server);
      await openChat(p);
      await say(p, "hang on");
      await p.waitForFunction(() => document.querySelector(".chat-stop:not(:disabled)"));
      assert.equal(await p.textContent(".chat-status"), "turn running");
      assert.equal(await p.isDisabled(".chat-send"), true);
      assert.equal(await p.isDisabled("#chat-dir"), true);
      const stops = [];
      p.on("request", (r) => r.url().endsWith("/chat/stop") && stops.push(r.postData()));
      const shownWhenSent = [];
      await context.route("**/chat/stop", async (route) => {
        shownWhenSent.push(await p.textContent(".chat-status"));
        await route.continue();
      });
      await p.click(".chat-stop");
      await exits(p, 1);
      assert.deepEqual(shownWhenSent, ["stopping"]);
      assert.deepEqual(stops, ['{"turn":"t1"}']);
      assert.match(await p.textContent(".chat-line.exit"), /killed by signal 15/);
      await idle(p);
      assert.equal(await p.textContent(".chat-status"), "");
      assert.equal(await p.isEnabled(".chat-send"), true);
      assert.deepEqual(problems, []);
      await context.close();
    }));

  it("says the stop failed, lets the reader try again and ends the turn when it works", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await say(p, "hang on");
      await p.waitForFunction(() => document.querySelector(".chat-stop:not(:disabled)"));
      await context.route("**/chat/stop", (route) => route.fulfill({ status: 404, body: "no such turn\n" }));
      await p.click(".chat-stop");
      await p.waitForSelector(".chat-line.error");
      assert.equal(await p.textContent(".chat-line.error"), "Could not stop: 404 no such turn");
      assert.equal(await p.textContent(".chat-status"), "turn running");
      assert.equal(await p.isEnabled(".chat-stop"), true);
      assert.equal(await p.isDisabled(".chat-send"), true);
      await context.unroute("**/chat/stop");
      await p.click(".chat-stop");
      await exits(p, 1);
      await idle(p);
      assert.equal(await p.$$eval(".chat-line.error", (n) => n.length), 1);
      await context.close();
    }));

  it("shows a turn whose events and exit arrive before the reply to its start", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      const finished = p.evaluate(
        () =>
          new Promise((done) => {
            const source = new EventSource("/events");
            source.addEventListener("chat", (m) => JSON.parse(m.data).type === "exit" && (source.close(), done()));
          }),
      );
      await context.route("**/chat", async (route) => {
        const reply = await route.fetch();
        await finished;
        await p.waitForTimeout(200);
        await route.fulfill({ response: reply });
      });
      await say(p, "list the files");
      await exits(p, 1);
      await idle(p);
      assert.deepEqual(await texts(p, ".chat-line.claude"), ["Listing the files.", "Two files: <b>a</b> and b."]);
      assert.equal(await p.$$eval(".chat-line.exit", (n) => n.length), 1);
      assert.equal(await p.textContent(".chat-status"), "");
      assert.equal(await p.isEnabled(".chat-send"), true);
      assert.equal(await p.isEnabled("#chat-dir"), true);
      await context.unroute("**/chat");
      await say(p, "and again");
      await exits(p, 2);
      assert.deepEqual(server.argv().slice(1), [
        "-p --output-format stream-json --verbose --permission-prompts none --resume sess-abc",
      ]);
      await context.close();
    }));

  it("keeps the session of a turn whose session event arrives before the reply to its start, so Stop works", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      const known = p.evaluate(
        () =>
          new Promise((done) => {
            const source = new EventSource("/events");
            source.addEventListener("chat", (m) => JSON.parse(m.data).type === "session" && (source.close(), done()));
          }),
      );
      await context.route("**/chat", async (route) => {
        const reply = await route.fetch();
        await known;
        await p.waitForTimeout(200);
        await route.fulfill({ response: reply });
      });
      await say(p, "hang on");
      await p.waitForFunction(() => document.querySelector(".chat-stop:not(:disabled)"));
      await context.unroute("**/chat");
      await p.click(".chat-stop");
      await exits(p, 1);
      assert.match(await p.textContent(".chat-line.exit"), /killed by signal 15/);
      await context.close();
    }));

  it("sends nothing for an empty prompt, a blank one, a composing Enter or Enter during a turn", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      const starts = [];
      p.on("request", (r) => r.method() === "POST" && r.url().endsWith("/chat") && starts.push(r.url()));
      await p.press("#chat-prompt", "Enter");
      await p.fill("#chat-prompt", "   \n ");
      await p.press("#chat-prompt", "Enter");
      await p.fill("#chat-prompt", "composing");
      await p.dispatchEvent("#chat-prompt", "keydown", { key: "Enter", isComposing: true });
      await p.waitForTimeout(200);
      assert.equal(starts.length, 0);
      assert.deepEqual(server.argv(), []);
      await say(p, "hang on");
      await p.waitForFunction(() => document.querySelector(".chat-stop:not(:disabled)"));
      await p.fill("#chat-prompt", "second");
      await p.press("#chat-prompt", "Enter");
      await p.waitForTimeout(200);
      assert.equal(starts.length, 1);
      assert.equal(await p.$eval("#chat-prompt", (e) => e.value), "second");
      assert.equal(server.argv().length, 1);
      await p.click(".chat-stop");
      await exits(p, 1);
      await context.close();
    }));
});
