import { spawn } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { binary, sources } from "./fixtures.mjs";

const stream = readFileSync(
  resolve(dirname(fileURLToPath(import.meta.url)), "../fixtures/claude-stream.jsonl"),
  "utf8",
);

const init = (id) => JSON.stringify({ type: "system", subtype: "init", session_id: id });
const say = (text) => JSON.stringify({ type: "assistant", message: { content: [{ type: "text", text }] } });
const MARKUP = `<img src=x onerror="window.__pwned=1"><script>window.__pwned=1</script>`;

const hostile = [
  init("sess-hostile"),
  JSON.stringify({
    type: "assistant",
    message: {
      content: [
        { type: "text", text: MARKUP },
        { type: "tool_use", id: "toolu_h", name: "<b>Bash</b>", input: { command: MARKUP } },
      ],
    },
  }),
  JSON.stringify({
    type: "user",
    message: { content: [{ type: "tool_result", tool_use_id: "toolu_h", content: MARKUP, is_error: false }] },
  }),
  JSON.stringify({ type: "result", subtype: "error", is_error: true, result: MARKUP }),
].join("\n");

const long = [
  init("sess-long"),
  JSON.stringify({
    type: "assistant",
    message: { content: [{ type: "tool_use", id: "toolu_l", name: "Read", input: { file_path: "big.txt" } }] },
  }),
  JSON.stringify({
    type: "user",
    message: {
      content: [{ type: "tool_result", tool_use_id: "toolu_l", content: "x".repeat(3000), is_error: true }],
    },
  }),
].join("\n");

const failed = [init("sess-failed"), JSON.stringify({ type: "result", subtype: "error", is_error: true })].join("\n");

const orphan = [
  init("sess-orphan"),
  JSON.stringify({
    type: "user",
    message: { content: [{ type: "tool_result", tool_use_id: "toolu_none", content: "", is_error: false }] },
  }),
].join("\n");

const slow = [init("sess-slow"), ...Array.from({ length: 40 }, (_, i) => say(`line ${i + 1}`))];

const SCRIPT = `dir="$(dirname "$0")"
prompt="$(cat)"
echo "$*" >> "$dir/argv.log"
case "$prompt" in
  hang*) cat "$dir/hang.jsonl"; sleep 300 & wait;;
  hostile*) cat "$dir/hostile.jsonl"; echo '${MARKUP}' >&2; exit 3;;
  long*) cat "$dir/long.jsonl";;
  failed*) cat "$dir/failed.jsonl";;
  orphan*) cat "$dir/orphan.jsonl";;
  broken*) echo 'this is not json'; echo '{"type":"assistant"}'; cat "$dir/stream.jsonl";;
  slow*) head -1 "$dir/slow.jsonl"; tail -n +2 "$dir/slow.jsonl" | while read -r row; do echo "$row"; sleep 0.05; done;;
  *) cat "$dir/stream.jsonl";;
esac
`;

function freePort() {
  return new Promise((done, fail) => {
    const probe = createServer();
    probe.once("error", fail);
    probe.listen(0, "127.0.0.1", () => {
      const { port } = probe.address();
      probe.close(() => done(port));
    });
  });
}

export async function serve({ chat = true, scenario = "healthy" } = {}) {
  const port = await freePort();
  const { dir, env } = sources(scenario);
  const bin = join(dir, "bin");
  const root = realpathSync(mkdtempSync(join(tmpdir(), "team-watch-chat-root-")));
  for (const name of ["app", "web", ".cache"]) mkdirSync(join(root, name));
  writeFileSync(join(root, "notes.txt"), "x");
  writeFileSync(join(bin, "stream.jsonl"), stream);
  writeFileSync(join(bin, "hostile.jsonl"), `${hostile}\n`);
  writeFileSync(join(bin, "long.jsonl"), `${long}\n`);
  writeFileSync(join(bin, "failed.jsonl"), `${failed}\n`);
  writeFileSync(join(bin, "orphan.jsonl"), `${orphan}\n`);
  writeFileSync(join(bin, "hang.jsonl"), `${init("sess-hang")}\n`);
  writeFileSync(join(bin, "slow.jsonl"), `${slow.join("\n")}\n`);
  writeFileSync(join(bin, "claude"), `#!/bin/bash\n${SCRIPT}`);
  chmodSync(join(bin, "claude"), 0o755);
  const args = ["--no-open", "--port", String(port), ...(chat ? ["--chat"] : [])];
  const child = spawn(binary(), args, {
    env: { ...env, TEAM_WATCH_CHAT_ROOT: root },
    stdio: ["ignore", "pipe", "inherit"],
  });
  await new Promise((done, fail) => {
    child.once("exit", (code) => fail(new Error(`server exited ${code}`)));
    child.stdout.on("data", (chunk) => String(chunk).includes("team-watch on") && done());
  });
  const running = () => child.exitCode === null && child.signalCode === null;
  const stop = () => (running() ? new Promise((done) => (child.once("exit", done), child.kill())) : null);
  const argv = () => {
    try {
      return readFileSync(join(bin, "argv.log"), "utf8").trim().split("\n");
    } catch {
      return [];
    }
  };
  return { url: `http://127.0.0.1:${port}/`, root, argv, stop, MARKUP };
}
