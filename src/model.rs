use std::collections::{BTreeMap, BTreeSet};

use jiff::{Timestamp, Zoned};
use serde::Serialize;

use crate::collect::{Source, Sources};
use crate::sources::{BoardIssue, BoardPr, MergedPr, NextTick, Record, Tick};
use crate::sprites;

const COLOURS: usize = 6;
const NOT_READY: [&str; 4] = ["epic", "claimed:eng", "question", "needs-human"];

/// The instant the model is built for and the host-local midnight that starts "today".
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    now: Timestamp,
    midnight: Timestamp,
    day: jiff::civil::Date,
}

impl Clock {
    /// `now` carries the host's time zone, so `build` never reads one itself.
    pub fn new(now: &Zoned) -> Result<Self, jiff::Error> {
        Ok(Self {
            now: now.timestamp(),
            midnight: now.start_of_day()?.timestamp(),
            day: now.date(),
        })
    }
}

#[derive(Debug, Serialize)]
pub struct Model {
    pub now: String,
    pub header: Header,
    pub sources: SourceStates,
    pub repos: Vec<RepoInfo>,
    pub stations: Stations,
    pub prs: OpenPrs,
    pub today: Today,
    pub needs_you_first: Option<NeedsFirst>,
    pub up_next: UpNext,
    pub sprites: sprites::Info,
}

impl Model {
    /// False when any source failed; warnings about single records do not count.
    pub fn sources_ok(&self) -> bool {
        let s = &self.sources;
        s.local.ok && s.github.ok && s.schedule.ok && s.scope.ok
    }

    /// One `name: error` line per failed source.
    pub fn failed_sources(&self) -> Vec<String> {
        let s = &self.sources;
        [
            ("local", &s.local),
            ("github", &s.github),
            ("schedule", &s.schedule),
            ("scope", &s.scope),
        ]
        .into_iter()
        .filter(|(_, source)| !source.ok)
        .map(|(name, source)| format!("{name}: {}", source.error.as_deref().unwrap_or("failed")))
        .collect()
    }
}

/// Why a value is unknown. The reason text itself is shown once, in the top banner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    Records,
    Config,
    Scope,
    Github,
    Truncated,
    Schedule,
}

#[derive(Debug, Serialize)]
pub struct Header {
    pub engineers: EngineerCount,
    pub next_tick: Option<String>,
    pub next_tick_reason: Option<String>,
    pub next_tick_cause: Option<Cause>,
    pub github_at: Option<String>,
    pub truncated: bool,
    pub stuck: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct EngineerCount {
    pub busy: Option<usize>,
    pub slots: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct SourceState {
    pub ok: bool,
    pub error: Option<String>,
    pub at: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub incomplete_owners: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct SourceStates {
    pub local: SourceState,
    pub github: SourceState,
    pub schedule: SourceState,
    pub scope: SourceState,
}

#[derive(Debug, Serialize)]
pub struct RepoInfo {
    pub name: String,
    pub short: String,
    pub colour: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Ok,
    Unknown,
}

#[derive(Debug, Serialize)]
pub struct Station {
    pub state: State,
    pub error: Option<String>,
    pub jobs: Vec<Job>,
}

#[derive(Debug, Serialize)]
pub struct Slot {
    pub slot: usize,
    pub job: Option<Job>,
    pub elapsed_s: Option<i64>,
    pub alive: Option<bool>,
    pub step: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct EngineerStation {
    pub state: State,
    pub error: Option<String>,
    pub slots: Vec<Slot>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub state: State,
    pub today: bool,
    pub error: Option<String>,
    pub last: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Stations {
    pub intake: Station,
    pub dispatch: Station,
    pub engineers: EngineerStation,
    pub review: Station,
    pub shipped: Station,
    pub handoff: Station,
    pub chief_answer: Station,
    pub needs_you: Station,
    pub librarian: Report,
    pub miner: Report,
}

/// Every open, non-draft PR of an in-scope repo, ready to merge first.
#[derive(Debug, Serialize)]
pub struct OpenPrs {
    pub state: State,
    pub error: Option<String>,
    /// In-scope draft PRs the live data left out of `jobs`.
    pub drafts: usize,
    pub jobs: Vec<OpenPr>,
}

#[derive(Debug, Serialize)]
pub struct OpenPr {
    pub repo: String,
    pub number: u64,
    pub title: String,
    pub url: String,
    pub created: Option<String>,
    #[serde(skip)]
    pub created_at: Option<Timestamp>,
    pub ci: &'static str,
    pub reviewed: Option<bool>,
    pub needs_human: bool,
    /// How the PR merges: `clean`, `conflict` or `unknown`.
    pub merge: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub failing: Vec<String>,
    /// What the PR waits on: `ready`, `review`, `human`, `unknown`, `red`, `conflict`, `running` or `none`.
    pub wait: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stale_since: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Today {
    pub shipped: Option<usize>,
    /// In-scope PRs merged today that no run record names; `None` while GitHub is unknown or a search hit its result limit.
    pub by_hand: Option<usize>,
    pub failed: Option<usize>,
    pub answered: Option<usize>,
}

/// What the next dispatcher tick will claim, in dispatch's own order, and when the other timers fire.
#[derive(Debug, Serialize)]
pub struct UpNext {
    pub free_slots: Option<usize>,
    pub claims: Option<Vec<Claim>>,
    pub claims_unknown_because: Vec<Cause>,
    pub skipped: Vec<Skip>,
    pub librarian: Next,
    pub miner: Next,
}

#[derive(Debug, Serialize)]
pub struct Claim {
    pub repo: String,
    pub issue: u64,
    pub title: String,
    pub how: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Skip {
    pub repo: String,
    pub issue: u64,
    pub title: String,
    pub reason: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Next {
    pub at: Option<String>,
    pub reason: Option<String>,
    pub cause: Option<Cause>,
}

#[derive(Debug, Serialize)]
pub struct NeedsFirst {
    #[serde(rename = "ref")]
    pub reference: String,
    pub reason: Option<String>,
    pub title: Option<String>,
}

/// Why a job counts as stuck, and since when the record says it has been.
#[derive(Debug, Serialize)]
pub struct Stuck {
    pub kind: &'static str,
    pub since: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_minutes: Option<u32>,
}

/// A run whose engineer process ended normally and is waiting for the next tick to close it.
#[derive(Debug, Serialize)]
pub struct Finished {
    pub since: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Job {
    pub repo: String,
    pub issue: u64,
    pub title: Option<String>,
    pub url: String,
    pub pr_url: Option<String>,
    pub labels: Option<Vec<String>>,
    pub status: Option<String>,
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    pub runs: Option<u64>,
    pub questions: Option<u64>,
    pub started: Option<String>,
    pub ended: Option<String>,
    pub ci: &'static str,
    pub reviewed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flag: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stuck: Option<Stuck>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finished: Option<Finished>,
    /// When the last good GitHub data that placed this job was fetched; absent for a job the live data places.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stale_since: Option<String>,
    /// True when the GitHub board lists the issue as closed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Where {
    Intake,
    Dispatch,
    Engineers,
    Review,
    Shipped,
    Handoff,
    ChiefAnswer,
    NeedsYou,
}

const PLACES: usize = 8;

type Key = (bool, Option<Timestamp>, String, u64);

struct Entry {
    key: Key,
    job: Job,
    elapsed: Option<i64>,
    alive: bool,
}

struct View<'a> {
    issues: BTreeMap<(String, u64), &'a BoardIssue>,
    open: BTreeMap<String, &'a BoardPr>,
    merged: BTreeMap<String, &'a MergedPr>,
    closed: BTreeSet<(String, u64)>,
    ok_owners: BTreeSet<String>,
    unusable: Vec<String>,
    truncated: bool,
    at: Option<Timestamp>,
}

fn owner_of(repo: &str) -> String {
    repo.split('/').next().unwrap_or(repo).to_lowercase()
}

fn stamp(text: Option<&str>, what: &str, warnings: &mut Vec<String>) -> Option<Timestamp> {
    let text = text.filter(|t| !t.is_empty())?;
    match text.parse() {
        Ok(at) => Some(at),
        Err(e) => {
            warnings.push(format!("{what}: bad time {text:?}: {e}"));
            None
        }
    }
}

fn iso(at: Timestamp) -> String {
    at.to_string()
}

fn state_of(source: &Source<impl Sized>, warnings: Vec<String>) -> SourceState {
    SourceState {
        ok: source.good().is_ok(),
        error: source.good().err(),
        at: source.at.map(iso),
        warnings,
        incomplete_owners: Vec::new(),
    }
}

fn read<T>(source: &Source<T>, last_good: bool) -> Result<&T, String> {
    match (last_good, &source.value) {
        (true, Some(value)) => Ok(value),
        _ => source.good(),
    }
}

fn github_view<'a>(
    src: &'a Sources,
    scope_repos: Option<&BTreeSet<String>>,
    owners: &BTreeSet<String>,
    last_good: bool,
) -> View<'a> {
    let by_owner: BTreeMap<String, &Source<_>> = src
        .boards
        .iter()
        .map(|(owner, board)| (owner.to_lowercase(), board))
        .collect();
    let mut view = View {
        issues: BTreeMap::new(),
        open: BTreeMap::new(),
        merged: BTreeMap::new(),
        closed: BTreeSet::new(),
        ok_owners: BTreeSet::new(),
        unusable: Vec::new(),
        truncated: false,
        at: None,
    };
    for owner in owners {
        let Some(source) = by_owner.get(owner) else {
            view.unusable.push(format!("{owner}: no GitHub data"));
            continue;
        };
        if source.value.is_some() {
            view.at = match (view.at, source.at) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
        }
        let board = match read(source, last_good) {
            Ok(board) => board,
            Err(e) => {
                view.unusable.push(format!("{owner}: {e}"));
                continue;
            }
        };
        view.ok_owners.insert(owner.clone());
        view.truncated |= board.truncated;
        let in_scope = |repo: &str| scope_repos.is_none_or(|s| s.contains(&repo.to_lowercase()));
        for issue in board.issues.iter().filter(|i| in_scope(&i.repo)) {
            view.issues
                .insert((issue.repo.to_lowercase(), issue.number), issue);
        }
        for pr in &board.open_prs {
            view.open.insert(pr.url.to_lowercase(), pr);
        }
        for pr in &board.merged {
            view.merged.insert(pr.url.to_lowercase(), pr);
        }
        for issue in board.closed.iter().filter(|i| in_scope(&i.repo)) {
            view.closed
                .insert((issue.repo.to_lowercase(), issue.number));
        }
    }
    view
}

impl View<'_> {
    fn is_closed(&self, repo: &str, number: u64) -> bool {
        self.closed.contains(&(repo.to_lowercase(), number))
    }
}

fn ci_state(pr: &BoardPr) -> &'static str {
    match pr.ci.as_deref() {
        None => "none",
        Some("SUCCESS") => "success",
        Some("FAILURE" | "ERROR") => "failure",
        Some("PENDING" | "EXPECTED") => "pending",
        Some(_) => "unknown",
    }
}

fn merge_of(pr: &BoardPr) -> &'static str {
    match pr.mergeable.as_deref() {
        Some("MERGEABLE") => "clean",
        Some("CONFLICTING") => "conflict",
        _ => "unknown",
    }
}

fn wait_of(ci: &str, reviewed: bool, merge: &str, needs_human: bool) -> &'static str {
    match (ci, reviewed, merge) {
        (_, _, "conflict") => "conflict",
        ("success", true, _) if needs_human => "human",
        ("success", true, "unknown") => "unknown",
        ("success", true, _) => "ready",
        ("success", false, _) => "review",
        ("failure", _, _) => "red",
        ("pending", _, _) => "running",
        _ => "none",
    }
}

type PrKey = (usize, bool, Option<Timestamp>, String, u64);

fn wait_rank(wait: &str) -> usize {
    match wait {
        "ready" => 0,
        "review" => 1,
        "human" => 2,
        "unknown" => 3,
        "red" => 4,
        "conflict" => 5,
        "running" => 6,
        _ => 7,
    }
}

fn pr_key(pr: &OpenPr) -> PrKey {
    (
        wait_rank(pr.wait),
        pr.created_at.is_none(),
        pr.created_at,
        pr.repo.to_lowercase(),
        pr.number,
    )
}

fn open_prs(
    view: &View,
    scope_repos: Option<&BTreeSet<String>>,
    gap: &Option<String>,
    warnings: &mut Vec<String>,
) -> OpenPrs {
    let mut drafts = 0;
    let mut jobs = Vec::new();
    let listed = scope_repos.into_iter().flat_map(|scope| {
        view.open
            .values()
            .filter(|pr| scope.contains(&pr.repo.to_lowercase()))
    });
    for pr in listed {
        if pr.is_draft {
            drafts += 1;
            continue;
        }
        let ci = ci_state(pr);
        let has = |label: &str| pr.labels.iter().any(|l| l == label);
        let reviewed = has("REVIEWED");
        let needs_human = has("needs-human");
        let merge = merge_of(pr);
        let created = stamp(
            Some(&pr.created_at),
            &format!("{}/pull/{} created", pr.repo, pr.number),
            warnings,
        );
        jobs.push(OpenPr {
            repo: pr.repo.clone(),
            number: pr.number,
            title: pr.title.clone(),
            url: pr.url.clone(),
            created: created.map(iso),
            created_at: created,
            ci,
            reviewed: Some(reviewed),
            needs_human,
            merge,
            failing: if ci == "failure" {
                pr.failing.clone()
            } else {
                Vec::new()
            },
            wait: wait_of(ci, reviewed, merge, needs_human),
            stale_since: None,
        });
    }
    jobs.sort_by_cached_key(pr_key);
    OpenPrs {
        state: if gap.is_some() {
            State::Unknown
        } else {
            State::Ok
        },
        error: gap.clone(),
        drafts,
        jobs,
    }
}

fn keep_stale_prs(
    prs: &mut OpenPrs,
    last: Vec<OpenPr>,
    fetched: &BTreeMap<String, Timestamp>,
    github_at: Option<&str>,
) {
    if prs.state == State::Ok {
        return;
    }
    let held: BTreeSet<String> = prs.jobs.iter().map(|p| p.url.to_lowercase()).collect();
    for mut pr in last {
        if held.contains(&pr.url.to_lowercase()) {
            continue;
        }
        pr.stale_since = fetched
            .get(&owner_of(&pr.repo))
            .map(|at| iso(*at))
            .or_else(|| github_at.map(String::from));
        pr.ci = "unknown";
        pr.reviewed = None;
        pr.merge = "unknown";
        pr.failing.clear();
        pr.wait = "none";
        prs.jobs.push(pr);
    }
    prs.jobs.sort_by_cached_key(pr_key);
}

fn ended_today(r: &Record, clock: &Clock, warnings: &mut Vec<String>) -> bool {
    let what = format!("{}#{} ended", r.repo, r.issue);
    if r.ended.as_deref().is_none_or(str::is_empty) {
        warnings.push(format!("{what}: {} record has no ended time", r.status));
        return false;
    }
    stamp(r.ended.as_deref(), &what, warnings).is_some_and(|at| at >= clock.midnight)
}

fn place(
    record: Option<&Record>,
    issue: Option<&BoardIssue>,
    view: Option<&View>,
    clock: &Clock,
    warnings: &mut Vec<String>,
) -> Option<(Where, Option<&'static str>)> {
    let status = record.map(|r| r.status.as_str());
    match status {
        Some("running") => return Some((Where::Engineers, None)),
        Some("answered") => return Some((Where::ChiefAnswer, None)),
        _ => {}
    }
    let Some(view) = view else {
        return match status {
            Some("question") => Some((Where::NeedsYou, None)),
            Some("handoff") => Some((Where::Handoff, None)),
            _ => None,
        };
    };
    let has = |label: &str| issue.is_some_and(|i| i.labels.iter().any(|l| l == label));
    if has("ready") && !NOT_READY.iter().any(|l| has(l)) {
        return Some((Where::Intake, None));
    }
    if status == Some("question") || has("question") || has("needs-human") {
        return Some((Where::NeedsYou, None));
    }
    if let Some(r) = record.filter(|r| matches!(r.status.as_str(), "failed" | "blocked")) {
        let still_waiting = r.status == "blocked" || ended_today(r, clock, warnings);
        if still_waiting && !view.is_closed(&r.repo, r.issue) {
            let cause = if r.status == "failed" {
                "failed"
            } else {
                "blocked"
            };
            return Some((Where::NeedsYou, Some(cause)));
        }
    }
    if status == Some("handoff") {
        return Some((Where::Handoff, None));
    }
    if let Some(pr) = record
        .filter(|r| r.status == "pr")
        .and_then(|r| r.pr.as_deref())
        .filter(|p| !p.is_empty())
        .map(str::to_lowercase)
    {
        if view.open.contains_key(&pr) {
            return Some((Where::Review, None));
        }
        let merged_today = view.merged.get(&pr).is_some_and(|m| {
            stamp(Some(&m.merged_at), &pr, warnings).is_some_and(|at| at >= clock.midnight)
        });
        if merged_today {
            return Some((Where::Shipped, None));
        }
    }
    (has("claimed:eng") && record.is_none()).then_some((Where::Dispatch, None))
}

fn job(
    repo: &str,
    number: u64,
    record: Option<&Record>,
    issue: Option<&BoardIssue>,
    view: Option<&View>,
    fallback: Option<&'static str>,
    flag: Option<&'static str>,
) -> Job {
    let pr_url = record.and_then(|r| r.pr.clone()).filter(|p| !p.is_empty());
    let open = pr_url
        .as_deref()
        .and_then(|p| view.and_then(|v| v.open.get(&p.to_lowercase())));
    let ci = match (&pr_url, open) {
        (None, _) => "none",
        (Some(_), Some(pr)) => ci_state(pr),
        _ => "unknown",
    };
    let reviewed = match (&pr_url, open) {
        (None, _) => Some(false),
        (Some(_), Some(pr)) => Some(pr.labels.iter().any(|l| l == "REVIEWED")),
        _ => None,
    };
    let reason = record
        .and_then(|r| r.reason.clone())
        .filter(|r| !r.is_empty())
        .or(fallback.map(String::from));
    Job {
        repo: repo.to_string(),
        issue: number,
        title: issue.map(|i| i.title.clone()),
        url: issue.map_or_else(
            || format!("https://github.com/{repo}/issues/{number}"),
            |i| i.url.clone(),
        ),
        pr_url,
        labels: issue.map(|i| i.labels.clone()),
        status: record.map(|r| r.status.clone()),
        reason,
        question: record
            .and_then(|r| r.question.clone())
            .filter(|q| !q.is_empty()),
        runs: record.map(|r| r.runs),
        questions: record.and_then(|r| r.questions),
        started: record.and_then(|r| r.started.clone()),
        ended: record.and_then(|r| r.ended.clone()),
        ci,
        reviewed,
        flag,
        stuck: None,
        finished: None,
        stale_since: None,
        closed: view.is_some_and(|v| v.is_closed(repo, number)),
    }
}

struct Timing {
    started: Option<Timestamp>,
    ended: Option<Timestamp>,
    elapsed: Option<i64>,
    alive: bool,
    exited_zero: bool,
    max_run_minutes: Option<u32>,
}

fn stuck_of(at: Where, job: &Job, timing: &Timing) -> Option<Stuck> {
    let stuck = |kind, since: Option<Timestamp>, limit_minutes| Stuck {
        kind,
        since: since.map(iso),
        limit_minutes,
    };
    match at {
        Where::Engineers if !timing.alive && timing.exited_zero => None,
        Where::Engineers if !timing.alive => Some(stuck("process_gone", timing.started, None)),
        Where::Engineers => {
            let limit = timing.max_run_minutes?;
            let over = timing
                .elapsed
                .is_some_and(|elapsed| elapsed > i64::from(limit) * 60);
            over.then(|| stuck("overrun", timing.started, Some(limit)))
        }
        Where::Review if job.ci == "failure" => {
            Some(stuck("ci_failed", timing.ended.or(timing.started), None))
        }
        _ => None,
    }
}

type Sorted<T> = Vec<((String, String, String), T)>;

#[derive(Default)]
struct Candidates {
    resumes: Sorted<Claim>,
    fresh: Sorted<Claim>,
    skipped: Sorted<Skip>,
}

const SKIP_REASONS: [(&str, &str); 4] = [
    ("epic", "an epic"),
    ("needs-human", "needs you"),
    ("question", "has a question"),
    ("claimed:eng", "already claimed"),
];

impl Candidates {
    /// Mirrors `team-dispatch`: handed-off and answered runs resume first, oldest end first; then
    /// `ready` issues, oldest creation first, ties by repo then issue number as text.
    fn note(&mut self, at: Option<Where>, record: Option<&Record>, issue: &BoardIssue) {
        let has = |label: &str| issue.labels.iter().any(|l| l == label);
        let claim = |how| Claim {
            repo: issue.repo.clone(),
            issue: issue.number,
            title: issue.title.clone(),
            how,
        };
        let key = |time: &str| {
            (
                time.to_string(),
                issue.repo.clone(),
                issue.number.to_string(),
            )
        };
        match at {
            Some(Where::Intake) => self.fresh.push((key(&issue.created_at), claim("new"))),
            Some(Where::Handoff | Where::ChiefAnswer)
                if has("claimed:eng") && !has("needs-human") =>
            {
                let ended = record.and_then(|r| r.ended.as_deref()).unwrap_or_default();
                self.resumes.push((key(ended), claim("resume")));
            }
            _ if has("ready") => {
                let why = SKIP_REASONS.iter().find(|(label, _)| has(label));
                if let Some((_, reason)) = why {
                    let skip = Skip {
                        repo: issue.repo.clone(),
                        issue: issue.number,
                        title: issue.title.clone(),
                        reason,
                    };
                    self.skipped.push((
                        (
                            String::new(),
                            issue.repo.clone(),
                            format!("{:020}", issue.number),
                        ),
                        skip,
                    ));
                }
            }
            _ => {}
        }
    }

    fn claims(mut self) -> (Vec<Claim>, Vec<Skip>) {
        self.resumes.sort_by(|a, b| a.0.cmp(&b.0));
        self.fresh.sort_by(|a, b| a.0.cmp(&b.0));
        self.skipped.sort_by(|a, b| a.0.cmp(&b.0));
        let claims = self.resumes.into_iter().chain(self.fresh).map(|(_, c)| c);
        (
            claims.collect(),
            self.skipped.into_iter().map(|(_, s)| s).collect(),
        )
    }
}

fn next_of(source: &Source<NextTick>, pick: impl Fn(&NextTick) -> &Tick) -> Next {
    match source.good().map(pick) {
        Ok(Tick::At(at)) => Next {
            at: Some(iso(*at)),
            reason: None,
            cause: None,
        },
        Ok(Tick::Unknown(reason)) => Next {
            at: None,
            reason: Some(reason.clone()),
            cause: None,
        },
        Err(_) => Next {
            at: None,
            reason: None,
            cause: Some(Cause::Schedule),
        },
    }
}

fn station(jobs: Vec<Entry>, gap: &Option<String>) -> Station {
    Station {
        state: if gap.is_some() {
            State::Unknown
        } else {
            State::Ok
        },
        error: gap.clone(),
        jobs: jobs.into_iter().map(|e| e.job).collect(),
    }
}

fn report(source: &Source<Option<String>>, clock: &Clock) -> Report {
    let last = source.good().ok().cloned().flatten();
    Report {
        today: last
            .as_deref()
            .is_some_and(|stem| stem.starts_with(&clock.day.to_string())),
        state: if source.good().is_ok() {
            State::Ok
        } else {
            State::Unknown
        },
        error: source.good().err(),
        last,
    }
}

fn colours(scope: Option<&crate::sources::Scope>) -> Vec<RepoInfo> {
    let mut names: Vec<&String> = scope.map_or_else(Vec::new, |s| s.repos.iter().collect());
    names.sort();
    names.dedup();
    names
        .into_iter()
        .enumerate()
        .map(|(n, name)| RepoInfo {
            name: name.clone(),
            short: name.rsplit('/').next().unwrap_or(name).to_string(),
            colour: n % COLOURS,
        })
        .collect()
}

/// Joins everything collected into the model. Pure: the clock, and with it the time zone, is an argument.
///
/// When GitHub or the scope failed after a good fetch, intake and needs you also hold the jobs the
/// last good data placed there, each marked with `stale_since`.
pub fn build(src: &Sources, clock: &Clock) -> Model {
    let mut model = build_pass(src, clock, false);
    let stale = model.stations.intake.state == State::Unknown
        || model.stations.needs_you.state == State::Unknown;
    if !stale {
        return model;
    }
    if model.header.github_at.is_none() {
        return model;
    }
    let last = build_pass(src, clock, true);
    let fetched: BTreeMap<String, Timestamp> = src
        .boards
        .iter()
        .filter_map(|(owner, board)| Some((owner.to_lowercase(), board.at?)))
        .collect();
    let held: BTreeSet<(String, u64)> = held_jobs(&model.stations);
    let github_at = model.header.github_at.clone();
    keep_stale_prs(
        &mut model.prs,
        last.prs.jobs,
        &fetched,
        github_at.as_deref(),
    );
    let Stations {
        intake, needs_you, ..
    } = last.stations;
    for (target, jobs) in [
        (&mut model.stations.intake, intake.jobs),
        (&mut model.stations.needs_you, needs_you.jobs),
    ] {
        if target.state == State::Ok {
            continue;
        }
        for mut job in jobs {
            if held.contains(&(job.repo.to_lowercase(), job.issue)) {
                continue;
            }
            job.stale_since = fetched
                .get(&owner_of(&job.repo))
                .map(|at| iso(*at))
                .or_else(|| model.header.github_at.clone());
            if job.pr_url.is_some() {
                job.ci = "unknown";
                job.reviewed = None;
            }
            target.jobs.push(job);
        }
    }
    model
}

fn held_jobs(stations: &Stations) -> BTreeSet<(String, u64)> {
    let slots = stations
        .engineers
        .slots
        .iter()
        .filter_map(|s| s.job.as_ref());
    [
        &stations.intake,
        &stations.dispatch,
        &stations.review,
        &stations.shipped,
        &stations.handoff,
        &stations.chief_answer,
        &stations.needs_you,
    ]
    .into_iter()
    .flat_map(|s| s.jobs.iter())
    .chain(slots)
    .map(|j| (j.repo.to_lowercase(), j.issue))
    .collect()
}

fn build_pass(src: &Sources, clock: &Clock, last_good: bool) -> Model {
    let mut warnings = Vec::new();
    let scope = read(&src.scope, last_good);
    let scope_repos: Option<BTreeSet<String>> = scope
        .as_ref()
        .ok()
        .map(|s| s.repos.iter().map(|r| r.to_lowercase()).collect());
    let in_scope = |repo: &str| {
        scope_repos
            .as_ref()
            .is_none_or(|s| s.contains(&repo.to_lowercase()))
    };

    let records = src.records.good();
    let mut latest: BTreeMap<(String, u64), &Record> = BTreeMap::new();
    if let Ok(found) = &records {
        for r in found.records.iter().filter(|r| in_scope(&r.repo)) {
            if latest.insert((r.repo.to_lowercase(), r.issue), r).is_some() {
                warnings.push(format!(
                    "{}#{}: more than one record, using the last",
                    r.repo, r.issue
                ));
            }
        }
    }

    let mut owners: BTreeSet<String> = latest.keys().map(|(repo, _)| owner_of(repo)).collect();
    if let Ok(s) = &scope {
        owners.extend(s.owners.iter().map(|o| o.to_lowercase()));
    }
    let config = src.config.good();
    if let Ok(c) = &config {
        owners.extend(c.owners.iter().map(|o| o.to_lowercase()));
    }
    let mut view = github_view(src, scope_repos.as_ref(), &owners, last_good);
    if owners.is_empty() && config.is_ok() {
        view.unusable
            .push("no owners known: nothing was queried".into());
    }

    let mut common: Vec<String> = Vec::new();
    if let Err(e) = &scope {
        common.push(format!("scope: {e}"));
    }
    if let Err(e) = &config {
        common.push(format!("config: {e}"));
    }
    let mut github_errors: Vec<String> = config
        .as_ref()
        .err()
        .map(|e| format!("config: {e}"))
        .into_iter()
        .collect();
    github_errors.extend(view.unusable.iter().cloned());
    let github_error = (!github_errors.is_empty()).then(|| github_errors.join("; "));
    let truncated_gap = scope
        .as_ref()
        .ok()
        .filter(|s| !s.truncated_owners.is_empty())
        .map(|s| {
            format!(
                "scope truncated for {}: its repos are not listed",
                s.truncated_owners.join(", ")
            )
        });
    let join = |parts: &[Option<String>]| {
        let parts: Vec<&str> = parts.iter().flatten().map(String::as_str).collect();
        (!parts.is_empty()).then(|| parts.join("; "))
    };
    let gap = join(&[
        (!common.is_empty()).then(|| common.join("; ")),
        (!view.unusable.is_empty()).then(|| view.unusable.join("; ")),
        truncated_gap.clone(),
    ]);
    let records_gap = records.as_ref().err().map(|e| format!("records: {e}"));
    let record_station_gap = join(&[records_gap.clone(), truncated_gap.clone()]);

    let mut keys: BTreeSet<(String, u64)> = latest.keys().cloned().collect();
    keys.extend(view.issues.keys().cloned());
    let max_run_minutes = config.as_ref().ok().map(|c| c.max_run_minutes);
    let mut buckets: [Vec<Entry>; PLACES] = Default::default();
    let mut candidates = Candidates::default();
    if records_gap.is_none() {
        for (key, number) in keys {
            let record = latest.get(&(key.clone(), number)).copied();
            let issue = view.issues.get(&(key.clone(), number)).copied();
            let repo = record
                .map(|r| r.repo.as_str())
                .or(issue.map(|i| i.repo.as_str()))
                .unwrap_or(&key);
            let usable = scope_repos.is_some() && view.ok_owners.contains(&owner_of(repo));
            let view_for = usable.then_some(&view);
            let placed = place(record, issue, view_for, clock, &mut warnings);
            if let (true, Some(i)) = (usable, issue) {
                candidates.note(placed.map(|(at, _)| at), record, i);
            }
            let Some((at, fallback)) = placed else {
                continue;
            };
            let flag = (at == Where::Dispatch).then_some("claimed, no run here");
            let fallback = if at == Where::NeedsYou {
                fallback
            } else {
                None
            };
            let mut job = job(repo, number, record, issue, view_for, fallback, flag);
            let started = record.and_then(|r| {
                stamp(
                    r.started.as_deref(),
                    &format!("{repo}#{number} started"),
                    &mut warnings,
                )
            });
            let created = issue.and_then(|i| {
                stamp(
                    Some(&i.created_at),
                    &format!("{repo}#{number} created"),
                    &mut warnings,
                )
            });
            let order = started.or(created);
            let elapsed = started.map(|s| clock.now.as_second() - s.as_second());
            let alive = record.is_some_and(|r| r.alive);
            let ended = record.filter(|_| at == Where::Review).and_then(|r| {
                stamp(
                    r.ended.as_deref(),
                    &format!("{repo}#{number} ended"),
                    &mut warnings,
                )
            });
            let exited_zero =
                at == Where::Engineers && !alive && record.is_some_and(|r| r.exit_code == Some(0));
            if exited_zero {
                job.finished = Some(Finished {
                    since: record.and_then(|r| r.exited.clone()),
                });
            }
            job.stuck = stuck_of(
                at,
                &job,
                &Timing {
                    started,
                    ended,
                    elapsed,
                    alive,
                    exited_zero,
                    max_run_minutes,
                },
            );
            buckets[at as usize].push(Entry {
                key: (order.is_none(), order, key.clone(), number),
                job,
                elapsed,
                alive,
            });
        }
    }
    for bucket in &mut buckets {
        bucket.sort_by(|a, b| a.key.cmp(&b.key));
    }
    let [intake, dispatch, engineers, review, shipped, handoff, chief_answer, needs_you] = buckets;

    let needs_you_first = needs_you.first().map(|e| NeedsFirst {
        reference: format!("{}#{}", e.job.repo, e.job.issue),
        reason: e.job.reason.clone(),
        title: e.job.title.clone(),
    });
    let stuck = record_station_gap.is_none().then(|| {
        engineers
            .iter()
            .chain(&review)
            .filter(|e| e.job.stuck.is_some())
            .count()
    });

    let busy = record_station_gap.is_none().then_some(engineers.len());
    let wanted = config.as_ref().ok().map(|c| c.concurrency as usize);
    let busy_now = engineers.len();
    let total = wanted.unwrap_or(0).max(busy_now);
    let mut slots: Vec<Slot> = Vec::new();
    let mut running = engineers.into_iter();
    for n in 1..=total {
        let slot = match running.next() {
            Some(e) => Slot {
                slot: n,
                job: Some(e.job),
                elapsed_s: e.elapsed,
                alive: Some(e.alive),
                step: None,
            },
            None => Slot {
                slot: n,
                job: None,
                elapsed_s: None,
                alive: None,
                step: None,
            },
        };
        slots.push(slot);
    }
    let engineers_gap = join(&[
        record_station_gap.clone(),
        config.as_ref().err().map(|e| format!("config: {e}")),
    ]);
    let github_gap = join(&[records_gap.clone(), gap.clone()]);

    let merged_today: BTreeSet<String> = latest
        .values()
        .filter_map(|r| r.pr.as_deref().filter(|p| !p.is_empty()))
        .map(str::to_lowercase)
        .filter(|pr| {
            view.merged.get(pr).is_some_and(|m| {
                stamp(Some(&m.merged_at), pr, &mut warnings).is_some_and(|at| at >= clock.midnight)
            })
        })
        .collect();
    let counted = record_station_gap.is_none();
    let recorded_prs: BTreeSet<String> = latest
        .values()
        .filter_map(|r| r.pr.as_deref().filter(|p| !p.is_empty()))
        .map(str::to_lowercase)
        .collect();
    let today = Today {
        shipped: (counted && gap.is_none()).then_some(merged_today.len()),
        by_hand: (counted && gap.is_none() && !view.truncated).then(|| {
            view.merged
                .iter()
                .filter(|(url, _)| !recorded_prs.contains(*url))
                .filter(|(url, m)| {
                    stamp(Some(&m.merged_at), url, &mut warnings)
                        .is_some_and(|at| at >= clock.midnight)
                })
                .count()
        }),
        failed: (counted && gap.is_none()).then(|| {
            latest
                .values()
                .filter(|r| matches!(r.status.as_str(), "failed" | "blocked"))
                .filter(|r| !view.is_closed(&r.repo, r.issue))
                .filter(|r| ended_today(r, clock, &mut warnings))
                .count()
        }),
        answered: counted.then(|| {
            latest
                .values()
                .flat_map(|r| &r.chief_log)
                .filter(|c| c.outcome.as_deref() == Some("answered"))
                .filter(|c| {
                    stamp(c.at.as_deref(), "chief_log at", &mut warnings)
                        .is_some_and(|at| at >= clock.midnight)
                })
                .count()
        }),
    };

    let prs = open_prs(&view, scope_repos.as_ref(), &gap, &mut warnings);

    let (next_tick, next_tick_reason, next_tick_cause) =
        match src.next_tick.good().map(|t| &t.dispatch) {
            Ok(Tick::At(at)) => (Some(iso(*at)), None, None),
            Ok(Tick::Unknown(reason)) => (None, Some(reason.clone()), None),
            Err(_) => (None, None, Some(Cause::Schedule)),
        };

    let (claims, skipped_ready) = candidates.claims();
    let up_next = UpNext {
        free_slots: wanted
            .filter(|_| record_station_gap.is_none())
            .map(|w| w.saturating_sub(busy_now)),
        claims: github_gap.is_none().then_some(claims),
        claims_unknown_because: [
            (records_gap.is_some(), Cause::Records),
            (config.is_err(), Cause::Config),
            (scope.is_err(), Cause::Scope),
            (!view.unusable.is_empty(), Cause::Github),
            (truncated_gap.is_some(), Cause::Truncated),
        ]
        .into_iter()
        .filter_map(|(on, cause)| on.then_some(cause))
        .collect(),
        skipped: if github_gap.is_none() {
            skipped_ready
        } else {
            Vec::new()
        },
        librarian: next_of(&src.next_tick, |t| &t.librarian),
        miner: next_of(&src.next_tick, |t| &t.miner),
    };

    let mut local_error: Vec<String> = Vec::new();
    for (name, error) in [
        ("records", src.records.good().err()),
        ("config", config.as_ref().err().cloned()),
        ("librarian", src.librarian.good().err()),
        ("miner", src.miner.good().err()),
    ] {
        local_error.extend(error.map(|e| format!("{name}: {e}")));
    }
    let skipped = records
        .as_ref()
        .map_or_else(|_| Vec::new(), |r| r.skipped.clone());
    warnings.sort();
    warnings.dedup();
    let mut local = state_of(&src.records, [skipped, warnings].concat());
    local.ok = local_error.is_empty();
    local.error = (!local_error.is_empty()).then(|| local_error.join("; "));
    let incomplete_owners = scope
        .as_ref()
        .map_or_else(|_| Vec::new(), |s| s.truncated_owners.clone());
    let mut scope_state = state_of(&src.scope, Vec::new());
    scope_state.incomplete_owners = incomplete_owners;

    Model {
        now: iso(clock.now),
        header: Header {
            engineers: EngineerCount {
                busy,
                slots: config.as_ref().ok().map(|c| c.concurrency),
            },
            next_tick,
            next_tick_reason,
            next_tick_cause,
            github_at: view.at.map(iso),
            truncated: view.truncated
                || truncated_gap.is_some()
                || scope.as_ref().is_ok_and(|s| s.truncated),
            stuck,
        },
        sources: SourceStates {
            local,
            github: SourceState {
                ok: github_error.is_none(),
                error: github_error,
                at: view.at.map(iso),
                warnings: Vec::new(),
                incomplete_owners: Vec::new(),
            },
            schedule: state_of(&src.next_tick, Vec::new()),
            scope: scope_state,
        },
        repos: colours(scope.ok()),
        stations: Stations {
            intake: station(intake, &github_gap),
            dispatch: station(dispatch, &github_gap),
            engineers: EngineerStation {
                state: if engineers_gap.is_some() {
                    State::Unknown
                } else {
                    State::Ok
                },
                error: engineers_gap,
                slots,
            },
            review: station(review, &github_gap),
            shipped: station(shipped, &github_gap),
            handoff: station(handoff, &record_station_gap),
            chief_answer: station(chief_answer, &record_station_gap),
            needs_you: station(needs_you, &github_gap),
            librarian: report(&src.librarian, clock),
            miner: report(&src.miner, clock),
        },
        prs,
        today,
        needs_you_first,
        up_next,
        sprites: src.sprites.info(),
    }
}
