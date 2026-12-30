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

describe("chat panel: turns and sessions", () => {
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
});
