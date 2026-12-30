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

async function page(server, size) {
  const opened = await open(browser, server.url, { ...size, cookies: server.cookies });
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

const idle = (page) => page.waitForFunction(() => document.querySelector(".chat-status").dataset.busy === "false");
const exits = (page, count) =>
  page.waitForFunction((n) => document.querySelectorAll(".chat-line.exit").length >= n, count);
const texts = (page, selector) => page.$$eval(selector, (nodes) => nodes.map((n) => n.textContent));

describe("chat panel", () => {
  it("is absent without --chat: no button, no files, no requests", () =>
    withServer({ chat: false }, async (server) => {
      const requested = [];
      const { page: p, context, problems } = await open(browser, server.url);
      p.on("request", (r) => requested.push(new URL(r.url()).pathname));
      await p.waitForSelector('[data-conn="live"]');
      assert.equal(await p.$("#chat-button"), null);
      assert.equal(await p.$("#chat"), null);
      assert.equal(await p.$('meta[name="team-watch-chat"]'), null);
      assert.ok(!requested.some((path) => path.startsWith("/chat")), requested.join());
      for (const path of ["/chat.js", "/chat.css", "/chat/dirs"]) {
        const status = await p.evaluate(async (url) => (await fetch(url)).status, path);
        assert.equal(status, 404, path);
      }
      assert.deepEqual(problems.filter((m) => !m.includes("404")), []);
      await context.close();
    }));

  it("lists directories only when the pane is first opened", () =>
    withServer({}, async (server) => {
      const requested = [];
      const { page: p, context, problems, violations } = await open(browser, server.url, { cookies: server.cookies });
      p.on("request", (r) => requested.push(new URL(r.url()).pathname));
      await p.waitForSelector('[data-conn="live"]');
      assert.equal(await p.getAttribute("#chat", "hidden"), "");
      assert.equal(requested.filter((path) => path === "/chat/dirs").length, 0);
      await p.click("#chat-button");
      await p.waitForFunction(() => document.querySelectorAll("#chat-dir option").length > 2);
      assert.equal(await p.getAttribute("#chat-button", "aria-expanded"), "true");
      const labels = await texts(p, "#chat-dir option");
      assert.deepEqual(labels.slice(2), ["app", "web"]);
      assert.match(labels[1], /\(root\)$/);
      await p.click(".chat-close");
      await p.click("#chat-button");
      assert.equal(requested.filter((path) => path === "/chat/dirs").length, 1);
      assert.deepEqual(await violations(), []);
      assert.deepEqual(problems, []);
      await context.close();
    }));

  it("runs a turn end to end, then resumes the session with the id from the events", () =>
    withServer({}, async (server) => {
      const { page: p, context, problems } = await page(server);
      await openChat(p);
      await say(p, "list the files");
      await exits(p, 1);
      const rows = await p.$$eval("#chat-log > *", (nodes) =>
        nodes.map((n) => `${n.className.replace("chat-tool ", "")}|${n.querySelector("summary")?.textContent ?? n.textContent}`),
      );
      assert.deepEqual(rows.map((r) => r.split("|")[0]), ["chat-line you", "chat-line claude", "use", "result", "chat-line claude", "chat-line exit"]);
      assert.equal(rows[0].split("|")[1], "list the files");
      assert.equal(rows[1].split("|")[1], "Listing the files.");
      assert.equal(rows[2].split("|")[1], "Bashls");
      assert.equal(rows[3].split("|")[1], "Bash resulta.txt");
      assert.equal(rows[4].split("|")[1], "Two files: <b>a</b> and b.");
      assert.match(rows[5].split("|")[1], /Turn t1 ended: exit 0/);
      assert.equal(await p.$("#chat-log b"), null);
      assert.equal(await p.$eval("#chat-prompt", (e) => e.value), "");
      await idle(p);
      assert.equal(await p.isEnabled(".chat-send"), true);
      assert.equal(await p.isDisabled(".chat-stop"), true);
      assert.deepEqual(server.argv(), ["-p --output-format stream-json --verbose --permission-prompts none"]);
      await say(p, "and again");
      await exits(p, 2);
      assert.deepEqual(server.argv().slice(1), [
        "-p --output-format stream-json --verbose --permission-prompts none --resume sess-abc",
      ]);
      assert.deepEqual(problems, []);
      await context.close();
    }));

  it("never resumes a session that another pane started", () =>
    withServer({}, async (server) => {
      const a = await page(server);
      const b = await page(server);
      await openChat(a.page, "web");
      await openChat(b.page);
      await say(b.page, "hostile please");
      await exits(b.page, 1);
      await a.page.waitForFunction(() => document.querySelector("#chat-log").children.length === 0);
      await say(a.page, "mine");
      await exits(a.page, 1);
      const last = server.argv().at(-1);
      assert.ok(!last.includes("--resume"), last);
      const log = await a.page.textContent("#chat-log");
      assert.ok(!log.includes(server.MARKUP), log);
      assert.ok(log.includes("Listing the files."), log);
      assert.equal(await a.page.$$eval(".chat-line.exit", (n) => n.length), 1);
      assert.equal(await b.page.$$eval(".chat-line.claude", (n) => n.length), 1);
      await a.context.close();
      await b.context.close();
    }));

  it("shows nothing from turns this pane did not start, even after a reload", () =>
    withServer({}, async (server) => {
      const a = await page(server);
      await openChat(a.page);
      await say(a.page, "list the files");
      await exits(a.page, 1);
      const b = await page(server);
      await openChat(b.page);
      await say(b.page, "slow stream");
      await exits(b.page, 1);
      assert.equal(await b.page.$$eval(".chat-line.exit", (n) => n.length), 1);
      assert.equal(await b.page.$$eval("#chat-log .chat-tool", (n) => n.length), 0);
      await a.context.close();
      await b.context.close();
    }));

  it("gets its cookie from the printed link, once, and holds no secret in the page", () =>
    withServer({ exchangeLink: false }, async (server) => {
      const { page: p, context } = await open(browser, server.link);
      await p.waitForSelector('[data-conn="live"]');
      assert.equal(new URL(p.url()).pathname, "/");
      assert.equal(new URL(p.url()).search, "");
      assert.equal(await p.evaluate(() => document.cookie), "");
      assert.ok(!(await p.content()).includes(new URL(server.link).searchParams.get("chat")));
      await p.click("#chat-button");
      await p.waitForFunction(() => document.querySelectorAll("#chat-dir option").length > 2);
      const second = await p.evaluate(async (link) => (await fetch(link, { redirect: "manual" })).status, server.link);
      assert.equal(second, 403);
      await context.close();
    }));

  it("says what to do when the page has no cookie", () =>
    withServer({ exchangeLink: false }, async (server) => {
      const { page: p, context } = await open(browser, server.url);
      await p.waitForSelector('[data-conn="live"]');
      await p.click("#chat-button");
      await p.waitForSelector(".chat-line.error");
      const messages = await texts(p, ".chat-line.error");
      assert.ok(messages.some((m) => /^Could not list directories: 401 .*open the link team-watch printed/.test(m)), messages.join());
      assert.ok(messages.some((m) => /^Could not list running turns: 401 /.test(m)), messages.join());
      assert.equal(await p.$$eval(".chat-line.claude, .chat-tool", (n) => n.length), 0);
      await context.close();
    }));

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

  it("leaves the board's keys alone while focus is in the pane", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await p.click('[data-station="engineers"] [data-job]');
      const selected = () => p.$$eval('[data-selected="true"]', (n) => n.map((e) => e.textContent));
      const before = await selected();
      assert.equal(before.length, 1);
      await openChat(p);
      await p.focus("#chat-log");
      for (const key of ["ArrowDown", "ArrowUp", "ArrowRight", "?", "o", "/"]) await p.keyboard.press(key);
      assert.deepEqual(await selected(), before);
      assert.equal(await p.isHidden("#filter"), true);
      await p.focus(".chat-send");
      await p.keyboard.press("Escape");
      assert.equal(await p.isHidden("#chat"), true);
      assert.deepEqual(await selected(), before);
      await context.close();
    }));

  it("cuts a long tool result at 2000 characters and says so, and marks a failed one", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await say(p, "long result");
      await exits(p, 1);
      await p.click(".chat-tool.result summary");
      assert.equal(await p.$eval(".chat-tool.result .chat-pre", (e) => e.textContent.length), 2000);
      assert.equal(await p.textContent(".chat-cut"), "cut at 2000 of 3000 characters");
      assert.match(await p.textContent(".chat-tool.result summary .chat-tool-name"), /^Read failed$/);
      assert.equal(await p.$$eval(".chat-tool.result.bad", (n) => n.length), 1);
      await context.close();
    }));

  it("shows malformed output as errors and carries on", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await say(p, "broken output");
      await exits(p, 1);
      const errors = await texts(p, ".chat-line.error");
      assert.equal(errors.length, 2);
      assert.match(errors[0], /malformed line/);
      assert.match(errors[1], /malformed assistant event/);
      assert.ok((await p.textContent("#chat-log")).includes("Listing the files."));
      await context.close();
    }));

  it("starts a new session when another directory is picked", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await say(p, "list the files");
      await exits(p, 1);
      await idle(p);
      await p.selectOption("#chat-dir", { label: "web" });
      assert.equal(await p.textContent(".chat-line.note"), "New directory, new session.");
      await say(p, "again");
      await exits(p, 2);
      assert.ok(!server.argv().at(-1).includes("--resume"), server.argv().at(-1));
      await context.close();
    }));

  it("shows tool input and a result on demand", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await say(p, "list the files");
      await exits(p, 1);
      assert.equal(await p.$eval(".chat-tool.use", (e) => e.open), false);
      await p.click(".chat-tool.use summary");
      assert.equal(await p.$eval(".chat-tool.use .chat-pre", (e) => e.textContent), '{\n  "command": "ls"\n}');
      await p.click(".chat-tool.result summary");
      assert.equal(await p.$eval(".chat-tool.result .chat-pre", (e) => e.textContent), "a.txt\nb.txt");
      await context.close();
    }));

  it("renders every Claude string as text, never markup", () =>
    withServer({}, async (server) => {
      const { page: p, context, problems, violations } = await page(server);
      await openChat(p);
      await say(p, "hostile please");
      await exits(p, 1);
      for (const summary of await p.$$(".chat-tool summary")) await summary.click();
      const log = await p.textContent("#chat-log");
      assert.ok(log.includes(server.MARKUP), log);
      assert.ok(log.includes("<b>Bash</b>"), log);
      assert.match(log, /exit 3/);
      assert.equal(await p.$$eval("#chat-log img, #chat-log script, #chat-log b, #chat-log svg", (n) => n.length), 0);
      assert.equal(await p.evaluate(() => window.__pwned), undefined);
      assert.equal(await p.$$eval(".chat-line.error", (n) => n.length), 1);
      assert.deepEqual(await violations(), []);
      assert.deepEqual(problems, []);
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

  it("shows each event once when the stream is replayed", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await say(p, "list the files");
      await exits(p, 1);
      const shown = await p.$$eval("#chat-log > *", (n) => n.length);
      const replayed = await p.evaluate(
        () =>
          new Promise((done) => {
            const source = new EventSource("/events");
            let count = 0;
            source.addEventListener("chat", () => {
              count += 1;
              if (count === 7) done(count);
            });
            document.dispatchEvent(new CustomEvent("team-watch:stream", { detail: source }));
          }),
      );
      assert.equal(replayed, 7);
      assert.equal(await p.$$eval("#chat-log > *", (n) => n.length), shown);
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

  it("says a failed turn failed even when it gave no reason", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await say(p, "failed please");
      await exits(p, 1);
      assert.deepEqual(await texts(p, ".chat-line.error"), ["The turn failed."]);
      await context.close();
    }));

  it("names a tool result it never saw the call for and shows an empty one as empty", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server);
      await openChat(p);
      await say(p, "orphan result");
      await exits(p, 1);
      assert.equal(await p.textContent(".chat-tool.result summary .chat-tool-name"), "tool result");
      assert.equal(await p.textContent(".chat-tool.result summary .chat-tool-sum"), "(empty)");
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

  it("fits 390 px with the pane open and leaves the board and footer reachable", () =>
    withServer({}, async (server) => {
      const { page: p, context } = await page(server, { width: 390, height: 844 });
      await openChat(p);
      await say(p, "list the files");
      await exits(p, 1);
      const widths = await p.evaluate(() => ({
        page: document.documentElement.scrollWidth,
        log: document.querySelector("#chat-log").scrollWidth - document.querySelector("#chat-log").clientWidth,
        pane: document.querySelector("#chat").getBoundingClientRect().width,
      }));
      assert.ok(widths.page <= 390, JSON.stringify(widths));
      assert.ok(widths.log <= 0, JSON.stringify(widths));
      assert.ok(widths.pane <= 390, JSON.stringify(widths));
      for (const selector of [".chat-send", ".chat-stop", "#chat-dir", ".chat-close", "#chat-button"]) {
        const box = await p.$eval(selector, (e) => e.getBoundingClientRect().height);
        assert.ok(box >= 44 || selector === "#chat-button", `${selector} ${box}`);
      }
      await p.click(".chat-close");
      assert.equal(await p.isHidden("#chat"), true);
      await p.click('[data-station="engineers"] [data-job]');
      assert.ok((await p.textContent("#panel")).length > 0);
      await context.close();
    }));
});
