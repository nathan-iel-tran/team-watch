import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
export const NOW = "2026-12-16T21:00:00Z";

let built;

export function binary() {
  built ??= (() => {
    execFileSync("cargo", ["build", "--locked", "--quiet"], { cwd: root, stdio: "inherit" });
    return join(root, "target/debug/team-watch");
  })();
  return built;
}

const labels = (names) => ({ nodes: names.map((name) => ({ name })) });

export function issue(repo, number, names, created = "2026-12-10T00:00:00Z", title = `issue ${number}`) {
  return {
    number,
    title,
    createdAt: created,
    url: `https://github.com/${repo}/issues/${number}`,
    repository: { nameWithOwner: repo },
    labels: labels(names),
  };
}

export function record(repo, number, status, extra = {}) {
  return { repo, issue: number, status, runs: 1, ...extra };
}

const REPOS = ["example-owner/app", "example-owner/web", "example-owner/worker", "example-org/svc"];

export const TICK_REASON = "launchd job com.example.dispatch is not loaded";
export const SCHEDULE_ERROR = "no timer installed";

const nextTick = (over = {}) =>
  JSON.stringify({
    scheduler: "cron",
    dispatch: "2026-12-16T21:06:12Z",
    librarian: "2026-12-17T14:00:00Z",
    miner: null,
    unknown: { miner: "not scheduled" },
    ...over,
  });

function board(issues, openPrs = [], merged = []) {
  return JSON.stringify({
    data: { issues: { nodes: issues }, open_prs: { nodes: openPrs }, merged: { nodes: merged }, closed: { nodes: [] } },
  });
}

function healthyIssues() {
  return [
    issue("example-owner/app", 10, ["ready"], "2026-12-10T00:00:00Z", "Add open-source cards to the project deck"),
    issue("example-owner/app", 11, ["claimed:eng"], "2026-12-11T00:00:00Z"),
    issue("example-owner/web", 13, ["needs-human"], "2026-12-12T00:00:00Z", "Rotate the signing key"),
    issue("example-owner/worker", 14, ["ready", "epic"], "2026-12-13T00:00:00Z"),
    issue("example-owner/app", 7, ["question"], "2026-12-14T00:00:00Z", "Pick the hero image"),
  ];
}

export const QUESTION = "Which of the two button styles do you want?";

function healthyRecords() {
  return [
    record("example-owner/app", 1, "running", { started: "2026-12-16T20:56:00Z", alive: true }),
    record("example-owner/app", 2, "answered", {
      chief_log: [{ at: "2026-12-16T19:00:00Z", outcome: "answered" }],
    }),
    record("example-owner/app", 3, "handoff", { started: "2026-12-15T00:00:00Z", questions: 2 }),
    record("example-owner/web", 4, "pr", { pr: "https://github.com/example-owner/web/pull/40" }),
    record("example-owner/web", 5, "pr", { pr: "https://github.com/example-owner/web/pull/50" }),
    record("example-owner/web", 6, "failed", { ended: "2026-12-16T20:00:00Z", reason: "tests red" }),
    record("example-owner/app", 7, "question", { started: "2026-12-15T00:00:00Z", questions: 2, question: QUESTION }),
  ];
}

function openPr() {
  return {
    number: 40,
    title: "Retry the intake poll",
    createdAt: "2026-12-15T00:00:00Z",
    url: "https://github.com/example-owner/web/pull/40",
    isDraft: false,
    mergeable: "MERGEABLE",
    repository: { nameWithOwner: "example-owner/web" },
    labels: labels(["REVIEWED"]),
    commits: { nodes: [{ commit: { statusCheckRollup: { state: "PENDING" } } }] },
  };
}

function checkedPr(number, state, names) {
  return {
    ...openPr(),
    number,
    title: `pr ${number}`,
    url: `https://github.com/example-owner/web/pull/${number}`,
    labels: labels(names),
    commits: { nodes: [{ commit: { statusCheckRollup: { state } } }] },
  };
}

function mergedPr() {
  return {
    number: 50,
    url: "https://github.com/example-owner/web/pull/50",
    mergedAt: "2026-12-16T20:30:00Z",
    repository: { nameWithOwner: "example-owner/web" },
  };
}

function listedPr(repo, number, extra) {
  const { state, names = [], ...rest } = extra;
  return {
    number,
    title: `pr ${number}`,
    createdAt: "2026-12-10T00:00:00Z",
    url: `https://github.com/example-owner/${repo}/pull/${number}`,
    isDraft: false,
    mergeable: "MERGEABLE",
    repository: { nameWithOwner: `example-owner/${repo}` },
    labels: labels(names),
    commits: { nodes: state ? [{ commit: { statusCheckRollup: { state } } }] : [] },
    ...rest,
  };
}

function blockedPr(repo, number, state, { mergeable = "MERGEABLE", failed = [], names = [], createdAt }) {
  const contexts = failed.map((name) => ({ __typename: "CheckRun", name, conclusion: "FAILURE" }));
  return listedPr(repo, number, {
    names,
    mergeable,
    createdAt,
    commits: { nodes: [{ commit: { statusCheckRollup: { state, contexts: { nodes: contexts } } } }] },
  });
}

function blockerPrs() {
  return [
    blockedPr("app", 81, "SUCCESS", { names: ["REVIEWED"], createdAt: "2026-12-10T00:00:00Z" }),
    blockedPr("web", 82, "SUCCESS", { names: ["REVIEWED"], mergeable: "CONFLICTING", createdAt: "2026-12-11T00:00:00Z" }),
    blockedPr("app", 83, "FAILURE", { mergeable: "CONFLICTING", failed: ["pr-template"], createdAt: "2026-12-12T00:00:00Z" }),
    blockedPr("web", 84, "FAILURE", { failed: ["pr-template"], createdAt: "2026-12-13T00:00:00Z" }),
    blockedPr("worker", 85, "FAILURE", { failed: ["pr-template", "tests", "lint"], createdAt: "2026-12-14T00:00:00Z" }),
    blockedPr("app", 86, "SUCCESS", { names: ["REVIEWED"], mergeable: "UNKNOWN", createdAt: "2026-12-15T00:00:00Z" }),
    blockedPr("web", 87, "SUCCESS", { names: ["REVIEWED", "needs-human"], createdAt: "2026-12-09T00:00:00Z" }),
    blockedPr("app", 88, "FAILURE", { createdAt: "2026-12-15T12:00:00Z" }),
  ];
}

export const HOSTILE_PR_TITLE = "<b>bold</b> <img src=x onerror=alert(1)> and a title long enough to overflow the row at any width of the page";

function listedPrs() {
  return [
    listedPr("app", 61, { state: "SUCCESS", names: ["REVIEWED"], createdAt: "2026-12-15T00:00:00Z", title: "Add retry to the intake poller" }),
    listedPr("web", 62, { state: "SUCCESS", createdAt: "2026-12-14T00:00:00Z" }),
    listedPr("app", 63, { state: "FAILURE", createdAt: "2026-12-13T00:00:00Z" }),
    listedPr("web", 64, { state: "PENDING", createdAt: "2026-12-16T20:00:00Z" }),
    listedPr("worker", 65, { createdAt: "2026-12-09T00:00:00Z" }),
    listedPr("app", 66, { state: "SUCCESS", isDraft: true }),
    listedPr("web", 67, { state: "SUCCESS", names: ["REVIEWED"], createdAt: "2026-12-12T00:00:00Z", title: HOSTILE_PR_TITLE }),
    listedPr("app", 68, { createdAt: "2026-12-10T00:00:00Z", url: "https://github.com.evil.example/x/y/pull/68" }),
  ];
}

function crowded(kind, count, base) {
  const label = kind === "ready" ? "ready" : "needs-human";
  const issues = Array.from({ length: count }, (_, i) =>
    issue("example-owner/app", 300 + i, [label], `2026-12-${String(1 + i).padStart(2, "0")}T00:00:00Z`),
  );
  return { ...base, records: [], issues, openPrs: [], merged: [] };
}

function scenario(name) {
  const base = {
    records: healthyRecords(),
    issues: healthyIssues(),
    openPrs: [openPr()],
    merged: [mergedPr()],
    concurrency: 2,
    scope: { topic: "example-topic", owners: ["example-owner", "example-org"], repos: REPOS, truncated: false, truncated_owners: [] },
    ghFails: false,
  };
  const counted = /^(ready|needs)-(\d+)$/.exec(name);
  if (counted) return crowded(counted[1], Number(counted[2]), base);
  switch (name) {
    case "healthy":
      return base;
    case "busy":
      return {
        ...base,
        concurrency: 4,
        records: [
          record("example-owner/app", 21, "running", { started: "2026-12-16T20:48:00Z", alive: true }),
          record("example-owner/web", 22, "running", { started: "2026-12-16T20:40:00Z", alive: true }),
          record("example-owner/worker", 23, "running", { started: "2026-12-16T20:30:00Z", alive: false }),
          record("example-org/svc", 24, "running", { started: "2026-12-16T20:55:00Z", alive: true }),
        ],
        issues: Array.from({ length: 9 }, (_, i) =>
          issue("example-owner/app", 100 + i, ["ready"], `2026-12-0${i + 1}T00:00:00Z`),
        ),
        openPrs: [],
        merged: [],
      };
    case "stuck":
      return {
        ...base,
        concurrency: 4,
        records: [
          record("example-owner/app", 51, "running", { started: "2026-12-16T20:32:00Z", alive: false }),
          record("example-owner/web", 52, "running", { started: "2026-12-16T18:02:00Z", alive: true }),
          record("example-owner/worker", 53, "running", { started: "2026-12-16T20:41:00Z", alive: true }),
          record("example-owner/web", 54, "pr", {
            pr: "https://github.com/example-owner/web/pull/54",
            ended: "2026-12-16T18:00:00Z",
          }),
          record("example-owner/web", 55, "pr", {
            pr: "https://github.com/example-owner/web/pull/55",
            ended: "2026-12-16T20:00:00Z",
          }),
        ],
        issues: [],
        openPrs: [checkedPr(54, "FAILURE", []), checkedPr(55, "SUCCESS", ["REVIEWED"])],
        merged: [],
      };
    case "finished":
      return {
        ...base,
        concurrency: 4,
        records: [
          record("example-owner/app", 71, "running", {
            started: "2026-12-16T20:40:00Z",
            alive: false,
            exit_code: 0,
            exited: "2026-12-16T20:50:00Z",
          }),
          record("example-owner/web", 72, "running", {
            started: "2026-12-16T20:41:00Z",
            alive: false,
            exit_code: 137,
            exited: "2026-12-16T20:49:00Z",
          }),
          record("example-owner/worker", 73, "running", { started: "2026-12-16T20:42:00Z", alive: false }),
          record("example-org/svc", 74, "running", { started: "2026-12-16T20:55:00Z", alive: true }),
        ],
        issues: [],
        openPrs: [],
        merged: [],
      };
    case "durations":
      return {
        ...base,
        concurrency: 3,
        librarianDay: "2026-01-03",
        records: [
          record("example-owner/app", 41, "running", { started: "2026-12-16T20:59:15Z", alive: true }),
          record("example-owner/web", 42, "running", { started: "2026-12-16T20:56:00Z", alive: true }),
          record("example-owner/worker", 43, "running", { started: "2026-12-16T17:53:00Z", alive: true }),
        ],
        issues: [],
        openPrs: [],
        merged: [],
      };
    case "blocked-days-ago":
      return {
        ...base,
        records: [
          record("example-owner/web", 31, "blocked", { ended: "2026-12-10T20:00:00Z", reason: "needs a signing key" }),
        ],
        issues: [issue("example-owner/web", 31, [], "2026-12-09T00:00:00Z", "Rotate the signing key")],
        openPrs: [],
        merged: [],
      };
    case "open-prs":
      return { ...base, openPrs: listedPrs() };
    case "pr-blockers":
      return { ...base, openPrs: blockerPrs() };
    case "github-down":
      return { ...base, ghFails: true };
    case "github-down-quiet":
      return { ...base, ghFails: true, records: base.records.filter((r) => r.status !== "question") };
    case "records-down":
      return { ...base, recordsFail: true };
    case "truncated":
      return {
        ...base,
        scope: { ...base.scope, truncated: true, truncated_owners: ["example-owner"] },
      };
    case "schedule-down":
      return { ...base, scheduleFails: true };
    case "tick-unknown":
      return { ...base, next: nextTick({ dispatch: null, unknown: { dispatch: TICK_REASON, miner: "not scheduled" } }) };
    case "shipped-only":
      return {
        ...base,
        records: [record("example-owner/web", 5, "pr", { pr: "https://github.com/example-owner/web/pull/50" })],
        issues: [],
        openPrs: [],
      };
    case "reported-today":
      return { ...base, librarianDay: "2026-12-17" };
    case "designer":
      return {
        ...base,
        records: [record("example-owner/app", 61, "running", { started: "2026-12-16T20:50:00Z", alive: true })],
        issues: [issue("example-owner/app", 61, ["claimed:eng", "role:design"], "2026-12-10T00:00:00Z")],
        openPrs: [],
        merged: [],
      };
    case "empty":
      return { ...base, records: [], issues: [], openPrs: [], merged: [] };
    case "hostile":
      return {
        ...base,
        records: [
          record("example-owner/app", 31, "running", {
            started: "2026-12-16T20:56:00Z",
            alive: true,
            pr: "javascript:alert(1)",
          }),
          record("example-owner/app", 33, "running", {
            started: "2026-12-16T20:57:00Z",
            alive: true,
            pr: "https://github.com.evil.example/x/y/pull/1",
          }),
        ],
        issues: [
          issue("example-owner/app", 31, ["claimed:eng"], "2026-12-10T00:00:00Z", "<img src=x onerror=alert(1)>"),
          issue("example-owner/app", 33, ["claimed:eng"], "2026-12-10T00:00:00Z", "lookalike host"),
          issue("example-owner/app", 32, ["ready"], "2026-12-11T00:00:00Z", "</script><script>alert(1)</script>"),
        ],
        openPrs: [],
        merged: [],
      };
    default:
      throw new Error(`unknown scenario ${name}`);
  }
}

function executable(path, body) {
  writeFileSync(path, `#!/bin/bash\n${body}\n`);
  chmodSync(path, 0o755);
}

export function sources(name, { sprites } = {}) {
  const s = scenario(name);
  const dir = mkdtempSync(join(tmpdir(), "team-watch-page-"));
  const bin = join(dir, "bin");
  const config = join(dir, "config");
  const state = join(dir, "state");
  for (const d of [bin, config, state, join(state, "librarian")]) mkdirSync(d);
  const data = (file, text) => writeFileSync(join(bin, file), text);
  data("records.json", JSON.stringify(s.records));
  data("scope.json", JSON.stringify(s.scope));
  data("next.json", s.next ?? nextTick());
  data("owner.json", board(s.issues, s.openPrs, s.merged));
  executable(
    join(bin, "team-status"),
    `case "$1" in --json) ${
      s.recordsFail ? "echo 'cannot read run records' >&2; exit 2" : `cat ${bin}/records.json`
    };; --scope-json) cat ${bin}/scope.json;; esac`,
  );
  executable(
    join(bin, "team-schedule"),
    s.scheduleFails ? `echo '${SCHEDULE_ERROR}' >&2\nexit 1` : `cat ${bin}/next.json`,
  );
  data("org.json", board([]));
  executable(
    join(bin, "gh"),
    s.ghFails
      ? "echo 'HTTP 502: bad gateway' >&2\nexit 1"
      : `case "$*" in *repo:example-org/*) cat ${bin}/org.json;; *) cat ${bin}/owner.json;; esac`,
  );
  writeFileSync(
    join(config, "config.json"),
    JSON.stringify({
      owners: ["example-owner", "example-org"],
      concurrency: s.concurrency,
      dispatch_every_minutes: 10,
      ...(sprites ? { sprites } : {}),
    }),
  );
  writeFileSync(join(state, `librarian/${s.librarianDay ?? "2026-12-16"}.json`), "{}");
  return {
    dir,
    expectedStatus: s.ghFails || s.recordsFail || s.scheduleFails ? 1 : 0,
    env: {
      ...process.env,
      PATH: [bin, process.env.PATH].join(delimiter),
      TEAM_CONFIG_DIR: config,
      TEAM_STATE_DIR: state,
      TEAM_WATCH_NOW: NOW,
      TZ: "Australia/Sydney",
    },
  };
}

export function snapshot(name, options) {
  const { dir, env, expectedStatus } = sources(name, options);
  const file = join(dir, `${name}.snapshot.html`);
  const run = spawnSync(binary(), ["--snapshot", file], { env, encoding: "utf8" });
  if (run.status !== expectedStatus) {
    throw new Error(`--snapshot of ${name} exited ${run.status}, expected ${expectedStatus}: ${run.stderr}`);
  }
  return { file, url: `file://${file}`, status: run.status, stderr: run.stderr };
}

export function once(name) {
  const { env } = sources(name);
  const run = spawnSync(binary(), ["--once"], { env, encoding: "utf8" });
  return JSON.parse(run.stdout);
}
