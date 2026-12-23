use std::collections::BTreeMap;
use std::fmt;

use jiff::Timestamp;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::runner::{RunError, Runner};

/// A source that failed, with the reason the page shows after `?`.
#[derive(Debug, PartialEq, Eq)]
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
    pub started: Option<String>,
    pub ended: Option<String>,
    pub pr: Option<String>,
    pub reason: Option<String>,
    #[serde(default)]
    pub alive: bool,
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
