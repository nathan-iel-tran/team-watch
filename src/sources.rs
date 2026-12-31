use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::PathBuf;

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::runner::{RunError, Runner};

/// A source that failed, with the reason the page shows after `?`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceError(pub String);

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SourceError {}

impl From<crate::runner::RunError> for SourceError {
    fn from(e: crate::runner::RunError) -> Self {
        Self(e.to_string())
    }
}

type Fetch<T> = Result<T, SourceError>;

fn parse<T: for<'a> Deserialize<'a>>(what: &str, text: &str) -> Fetch<T> {
    serde_json::from_str(text).map_err(|e| SourceError(format!("{what}: invalid output: {e}")))
}

#[derive(Debug, Deserialize)]
pub struct ChiefEntry {
    pub at: Option<String>,
    pub outcome: Option<String>,
}

fn chief_log<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<ChiefEntry>, D::Error> {
    let text = |entry: &Value, key: &str| entry.get(key).and_then(Value::as_str).map(String::from);
    Ok(match Value::deserialize(d)? {
        Value::Array(items) => items
            .iter()
            .filter(|entry| entry.is_object())
            .map(|entry| ChiefEntry {
                at: text(entry, "at"),
                outcome: text(entry, "outcome"),
            })
            .collect(),
        _ => Vec::new(),
    })
}

/// One run record from `team-status --json`.
#[derive(Debug, Deserialize)]
pub struct Record {
    pub repo: String,
    pub issue: u64,
    pub status: String,
    #[serde(default)]
    pub runs: u64,
    pub questions: Option<u64>,
    pub started: Option<String>,
    pub ended: Option<String>,
    pub pr: Option<String>,
    pub reason: Option<String>,
    pub question: Option<String>,
    #[serde(default)]
    pub alive: bool,
    #[serde(default)]
    pub exit_code: Option<i64>,
    #[serde(default)]
    pub exited: Option<String>,
    #[serde(default, deserialize_with = "chief_log")]
    pub chief_log: Vec<ChiefEntry>,
}

/// The usable run records, and one reason for each record that had to be skipped.
#[derive(Debug)]
pub struct Records {
    pub records: Vec<Record>,
    pub skipped: Vec<String>,
}

/// `team-status --json` exits 1 when a record is unreadable and still prints the rest:
/// its stderr lines become warnings in `skipped`. Any other failure is an error.
pub fn records(runner: &Runner) -> Fetch<Records> {
    let what = "team-status --json";
    let (rows, mut skipped): (Vec<Value>, Vec<String>) =
        match runner.local("team-status", &["--json"]) {
            Ok(text) => (parse(what, &text)?, Vec::new()),
            Err(RunError::Exit {
                code: Some(1),
                stdout,
                stderr,
                program,
            }) => {
                let rows = parse(what, &stdout)
                    .map_err(|e| SourceError(format!("{program} exited 1: {stderr} ({e})")))?;
                (rows, stderr.lines().map(str::to_string).collect())
            }
            Err(e) => return Err(e.into()),
        };
    let mut records = Vec::new();
    for (n, row) in rows.into_iter().enumerate() {
        match serde_json::from_value(row) {
            Ok(record) => records.push(record),
            Err(e) => skipped.push(format!("record {}: {e}", n + 1)),
        }
    }
    Ok(Records { records, skipped })
}

/// Output of `team-status --scope-json`.
#[derive(Debug, Deserialize)]
pub struct Scope {
    pub topic: String,
    pub owners: Vec<String>,
    pub repos: Vec<String>,
    pub truncated: bool,
    pub truncated_owners: Vec<String>,
}

pub fn scope(runner: &Runner) -> Fetch<Scope> {
    parse(
        "team-status --scope-json",
        &runner.github("team-status", &["--scope-json"])?,
    )
}

/// A scheduled time, or the reason it is not known.
#[derive(Debug, PartialEq, Eq)]
pub enum Tick {
    At(Timestamp),
    Unknown(String),
}

/// Output of `team-schedule next`.
#[derive(Debug)]
pub struct NextTick {
    pub scheduler: String,
    pub dispatch: Tick,
    pub librarian: Tick,
    pub miner: Tick,
}

#[derive(Deserialize)]
struct RawTick {
    scheduler: String,
    dispatch: Option<String>,
    librarian: Option<String>,
    miner: Option<String>,
    #[serde(default)]
    unknown: BTreeMap<String, String>,
}

fn tick(key: &str, time: Option<&str>, unknown: &BTreeMap<String, String>) -> Fetch<Tick> {
    let bad = |why: String| SourceError(format!("team-schedule next: {key}: {why}"));
    match time {
        Some(text) => text
            .parse()
            .map(Tick::At)
            .map_err(|e| bad(format!("bad time {text:?}: {e}"))),
        None => unknown
            .get(key)
            .map(|reason| Tick::Unknown(reason.clone()))
            .ok_or_else(|| bad("null with no reason under unknown".into())),
    }
}

pub fn next_tick(runner: &Runner) -> Fetch<NextTick> {
    let raw: RawTick = parse(
        "team-schedule next",
        &runner.local("team-schedule", &["next"])?,
    )?;
    Ok(NextTick {
        dispatch: tick("dispatch", raw.dispatch.as_deref(), &raw.unknown)?,
        librarian: tick("librarian", raw.librarian.as_deref(), &raw.unknown)?,
        miner: tick("miner", raw.miner.as_deref(), &raw.unknown)?,
        scheduler: raw.scheduler,
    })
}

/// Where `config.json` and the librarian and miner records live.
#[derive(Clone, Debug)]
pub struct Dirs {
    pub config: PathBuf,
    pub state: PathBuf,
}

const TAIL: &str = "do-no-work/team";

impl Dirs {
    pub fn from_env() -> Fetch<Self> {
        Self::resolve(|name| std::env::var_os(name))
    }

    /// Resolves both directories from `get`: the `TEAM_*_DIR` variable, else the XDG one, else under `HOME`.
    /// Empty variables count as unset.
    pub fn resolve(get: impl Fn(&str) -> Option<OsString>) -> Fetch<Self> {
        let var = |name: &str| get(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let pick = |own: &str, xdg: &str, under_home: &str| -> Fetch<PathBuf> {
            if let Some(dir) = var(own) {
                return Ok(dir);
            }
            if let Some(dir) = var(xdg) {
                return Ok(dir.join(TAIL));
            }
            let home = var("HOME").ok_or_else(|| {
                SourceError(format!("{own} and {xdg} are unset and HOME is not set"))
            })?;
            Ok(home.join(under_home).join(TAIL))
        };
        Ok(Self {
            config: pick("TEAM_CONFIG_DIR", "XDG_CONFIG_HOME", ".config")?,
            state: pick("TEAM_STATE_DIR", "XDG_STATE_HOME", ".local/state")?,
        })
    }
}

const MAX_CONCURRENCY: u32 = 64;

fn default_concurrency() -> u32 {
    1
}

fn default_every() -> u32 {
    10
}

fn default_max_run() -> u32 {
    90
}

/// The `config.json` keys team-watch reads.
#[derive(Debug, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub sprites: Option<serde_json::Value>,
    #[serde(default)]
    pub owners: Vec<String>,
    #[serde(default = "default_concurrency")]
    pub concurrency: u32,
    #[serde(default = "default_every")]
    pub dispatch_every_minutes: u32,
    #[serde(default = "default_max_run")]
    pub max_run_minutes: u32,
}

pub fn config(dirs: &Dirs) -> Fetch<Config> {
    let path = dirs.config.join("config.json");
    let fail = |e: &dyn fmt::Display| SourceError(format!("{}: {e}", path.display()));
    let file = File::open(&path).map_err(|e| fail(&e))?;
    let config: Config = serde_json::from_reader(BufReader::new(file)).map_err(|e| fail(&e))?;
    if config.concurrency > MAX_CONCURRENCY {
        return Err(fail(&format!(
            "concurrency {} is above the supported {MAX_CONCURRENCY}",
            config.concurrency
        )));
    }
    if config.max_run_minutes == 0 {
        return Err(fail(&"max_run_minutes must be at least 1"));
    }
    Ok(config)
}

fn is_run_day(stem: &str) -> bool {
    let b = stem.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}

/// The newest `<state>/<kind>/<YYYY-MM-DD>.json` run record, as its date.
pub fn last_report(dirs: &Dirs, kind: &str) -> Fetch<Option<String>> {
    let dir = dirs.state.join(kind);
    let fail = |e: io::Error| SourceError(format!("{}: {e}", dir.display()));
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(fail(e)),
    };
    let mut newest: Option<String> = None;
    for entry in entries {
        let name = entry
            .map_err(fail)?
            .file_name()
            .to_string_lossy()
            .into_owned();
        let Some(stem) = name.strip_suffix(".json").filter(|s| is_run_day(s)) else {
            continue;
        };
        if newest.as_deref() < Some(stem) {
            newest = Some(stem.to_string());
        }
    }
    Ok(newest)
}

const SEARCH_LIMIT: usize = 100;

const QUERY: &str = "query($issues:String!,$open_prs:String!,$merged:String!,$closed:String!){\
issues:search(query:$issues,type:ISSUE,first:100){nodes{... on Issue{number title url createdAt repository{nameWithOwner} labels(first:20){nodes{name}}}}}\
open_prs:search(query:$open_prs,type:ISSUE,first:100){nodes{... on PullRequest{number title createdAt url isDraft repository{nameWithOwner} labels(first:20){nodes{name}} mergeable commits(last:1){nodes{commit{statusCheckRollup{state contexts(first:100){nodes{__typename ... on CheckRun{name conclusion} ... on StatusContext{context state}}}}}}}}}}\
merged:search(query:$merged,type:ISSUE,first:100){nodes{... on PullRequest{number url mergedAt repository{nameWithOwner}}}}\
closed:search(query:$closed,type:ISSUE,first:100){nodes{... on Issue{number repository{nameWithOwner}}}}}";

fn labels<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    struct Name {
        name: String,
    }
    #[derive(Deserialize)]
    struct Nodes {
        nodes: Vec<Name>,
    }
    Ok(Nodes::deserialize(d)?
        .nodes
        .into_iter()
        .map(|n| n.name)
        .collect())
}

fn repository<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Repo {
        name_with_owner: String,
    }
    Ok(Repo::deserialize(d)?.name_with_owner)
}

#[derive(Default)]
struct Rollup {
    state: Option<String>,
    failing: Vec<String>,
}

fn rollup<'de, D: Deserializer<'de>>(d: D) -> Result<Rollup, D::Error> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Commit {
        status_check_rollup: Option<Checks>,
    }
    #[derive(Deserialize)]
    struct Checks {
        state: String,
        contexts: Option<Contexts>,
    }
    #[derive(Deserialize)]
    struct Contexts {
        nodes: Vec<Context>,
    }
    #[derive(Deserialize)]
    struct Context {
        name: Option<String>,
        conclusion: Option<String>,
        context: Option<String>,
        state: Option<String>,
    }
    #[derive(Deserialize)]
    struct Node {
        commit: Commit,
    }
    #[derive(Deserialize)]
    struct Nodes {
        nodes: Vec<Node>,
    }
    let last = Nodes::deserialize(d)?.nodes.into_iter().next_back();
    let Some(checks) = last.and_then(|n| n.commit.status_check_rollup) else {
        return Ok(Rollup::default());
    };
    let failing = checks
        .contexts
        .into_iter()
        .flat_map(|c| c.nodes)
        .filter_map(|c| match (c.name, c.conclusion, c.context, c.state) {
            (Some(name), Some(conclusion), _, _) if FAILED_RUNS.contains(&conclusion.as_str()) => {
                Some(name)
            }
            (_, _, Some(context), Some(state)) if FAILED_STATUSES.contains(&state.as_str()) => {
                Some(context)
            }
            _ => None,
        })
        .collect();
    Ok(Rollup {
        state: Some(checks.state),
        failing,
    })
}

const FAILED_RUNS: [&str; 5] = [
    "FAILURE",
    "TIMED_OUT",
    "STARTUP_FAILURE",
    "CANCELLED",
    "ACTION_REQUIRED",
];
const FAILED_STATUSES: [&str; 2] = ["FAILURE", "ERROR"];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardIssue {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub created_at: String,
    #[serde(rename = "repository", deserialize_with = "repository")]
    pub repo: String,
    #[serde(deserialize_with = "labels")]
    pub labels: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPr {
    number: u64,
    title: String,
    created_at: String,
    url: String,
    is_draft: bool,
    mergeable: Option<String>,
    #[serde(rename = "repository", deserialize_with = "repository")]
    repo: String,
    #[serde(deserialize_with = "labels")]
    labels: Vec<String>,
    #[serde(rename = "commits", deserialize_with = "rollup")]
    checks: Rollup,
}

#[derive(Debug, Deserialize)]
#[serde(from = "RawPr")]
pub struct BoardPr {
    pub number: u64,
    pub title: String,
    pub created_at: String,
    pub url: String,
    pub is_draft: bool,
    pub repo: String,
    pub labels: Vec<String>,
    pub ci: Option<String>,
    /// GitHub's `mergeable` for the PR: `MERGEABLE`, `CONFLICTING` or `UNKNOWN`; `None` when the answer has none.
    pub mergeable: Option<String>,
    /// Names of the failed checks of the last commit.
    pub failing: Vec<String>,
}

impl From<RawPr> for BoardPr {
    fn from(raw: RawPr) -> Self {
        BoardPr {
            number: raw.number,
            title: raw.title,
            created_at: raw.created_at,
            url: raw.url,
            is_draft: raw.is_draft,
            repo: raw.repo,
            labels: raw.labels,
            ci: raw.checks.state,
            mergeable: raw.mergeable,
            failing: raw.checks.failing,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergedPr {
    pub number: u64,
    pub url: String,
    pub merged_at: String,
    #[serde(rename = "repository", deserialize_with = "repository")]
    pub repo: String,
}

#[derive(Debug, Deserialize)]
pub struct ClosedIssue {
    pub number: u64,
    #[serde(rename = "repository", deserialize_with = "repository")]
    pub repo: String,
}

/// One owner's answer from the GitHub board query.
#[derive(Debug)]
pub struct Board {
    pub issues: Vec<BoardIssue>,
    pub open_prs: Vec<BoardPr>,
    pub merged: Vec<MergedPr>,
    pub closed: Vec<ClosedIssue>,
    pub truncated: bool,
}

#[derive(Deserialize)]
struct Nodes<T> {
    nodes: Vec<T>,
}

#[derive(Deserialize)]
struct Data {
    issues: Nodes<BoardIssue>,
    open_prs: Nodes<BoardPr>,
    merged: Nodes<MergedPr>,
    closed: Nodes<ClosedIssue>,
}

#[derive(Deserialize)]
struct Answer {
    data: Option<Data>,
    #[serde(default)]
    errors: Vec<GraphqlError>,
}

#[derive(Deserialize)]
struct GraphqlError {
    message: String,
}

fn yesterday_utc(now: Timestamp) -> Fetch<String> {
    let day = now
        .checked_sub(SignedDuration::from_hours(24))
        .map_err(|e| SourceError(format!("date arithmetic: {e}")))?;
    Ok(day.strftime("%Y-%m-%d").to_string())
}

fn repo_owner(repo: &str) -> &str {
    repo.split('/').next().unwrap_or(repo)
}

/// One `gh api graphql` call for `owner`, searching only `repos` (the in-scope repos; those of other
/// owners are ignored): ready, claimed, question and needs-human issues, open PRs, PRs merged since
/// yesterday (UTC) and issues closed since yesterday. With no repo of the owner in scope nothing is asked.
pub fn board(runner: &Runner, owner: &str, repos: &[String], now: Timestamp) -> Fetch<Board> {
    let scoped: Vec<String> = repos
        .iter()
        .filter(|r| repo_owner(r).eq_ignore_ascii_case(owner))
        .map(|r| format!("repo:{r}"))
        .collect();
    if scoped.is_empty() {
        return Ok(Board {
            issues: Vec::new(),
            open_prs: Vec::new(),
            merged: Vec::new(),
            closed: Vec::new(),
            truncated: false,
        });
    }
    let scoped = scoped.join(" ");
    let since = yesterday_utc(now)?;
    let issues = format!("{scoped} is:issue is:open label:ready,claimed:eng,question,needs-human");
    let open_prs = format!("{scoped} is:pr is:open");
    let merged = format!("{scoped} is:pr is:merged merged:>={since}");
    let closed = format!("{scoped} is:issue is:closed closed:>={since}");
    let args = [
        "api",
        "graphql",
        "-f",
        &format!("query={QUERY}"),
        "-f",
        &format!("issues={issues}"),
        "-f",
        &format!("open_prs={open_prs}"),
        "-f",
        &format!("merged={merged}"),
        "-f",
        &format!("closed={closed}"),
    ];
    let answer: Answer = parse("gh api graphql", &runner.github("gh", &args)?)?;
    let data = match (answer.data, answer.errors.first()) {
        (_, Some(e)) => return Err(SourceError(format!("gh api graphql: {}", e.message))),
        (Some(data), None) => data,
        (None, None) => return Err(SourceError("gh api graphql: no data".into())),
    };
    let truncated = [
        data.issues.nodes.len(),
        data.open_prs.nodes.len(),
        data.merged.nodes.len(),
        data.closed.nodes.len(),
    ]
    .iter()
    .any(|&n| n >= SEARCH_LIMIT);
    Ok(Board {
        issues: data.issues.nodes,
        open_prs: data.open_prs.nodes,
        merged: data.merged.nodes,
        closed: data.closed.nodes,
        truncated,
    })
}
