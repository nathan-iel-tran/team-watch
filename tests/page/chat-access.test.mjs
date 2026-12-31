import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { launch, open } from "./browser.mjs";
import { exits, openChat, openPage, say, texts, withServer } from "./chat.helpers.mjs";

let browser;
before(async () => {
  browser = await launch();
});
after(async () => {
  await browser.close();
});

const page = (server, size) => openPage(browser, server, size);

describe("chat panel: access, panes and layout", () => {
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
      await p.waitForFunction(() => document.querySelectorAll(".chat-line.error").length >= 2);
      const messages = await texts(p, ".chat-line.error");
      assert.ok(messages.some((m) => /^Could not list directories: 401 .*open the link team-watch printed/.test(m)), messages.join());
      assert.ok(messages.some((m) => /^Could not list running turns: 401 /.test(m)), messages.join());
      assert.equal(await p.$$eval(".chat-line.claude, .chat-tool", (n) => n.length), 0);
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
