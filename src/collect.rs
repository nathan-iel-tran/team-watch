use std::collections::BTreeMap;
use std::time::Duration;

use jiff::Timestamp;

use crate::runner::Runner;
use crate::sources::{self, Board, Config, Dirs, NextTick, Records, Scope, SourceError};
use crate::sprites::Sheet;

/// The three collector threads of the design.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collector {
    Local,
    Github,
    Schedule,
}

const COLLECTORS: [Collector; 3] = [Collector::Local, Collector::Github, Collector::Schedule];

impl std::fmt::Display for Collector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Local => "local",
            Self::Github => "github",
            Self::Schedule => "schedule",
        })
    }
}

impl Collector {
    pub fn every(self) -> Duration {
        match self {
            Self::Local => Duration::from_secs(5),
            Self::Github | Self::Schedule => Duration::from_secs(60),
        }
    }
}

/// When each collector is next due, on a clock the caller supplies (time since start).
#[derive(Debug)]
pub struct Cadence {
    next: [Duration; 3],
}

impl Default for Cadence {
    fn default() -> Self {
        Self::new()
    }
}

impl Cadence {
    /// Every collector is due at time zero.
    pub fn new() -> Self {
        Self {
            next: [Duration::ZERO; 3],
        }
    }

    /// The collectors due at `at`; each runs once and is next due one period after `at`.
    pub fn due(&mut self, at: Duration) -> Vec<Collector> {
        let mut due = Vec::new();
        for (collector, next) in COLLECTORS.into_iter().zip(&mut self.next) {
            if *next <= at {
                *next = at + collector.every();
                due.push(collector);
            }
        }
        due
    }

    /// How long until the nearest collector is due.
    pub fn wait(&self, at: Duration) -> Duration {
        let nearest = self.next.iter().min().copied().unwrap_or_default();
        nearest.saturating_sub(at)
    }
}

/// One source's latest outcome: the good value it last produced, when, and the error of the newest attempt.
#[derive(Debug)]
pub struct Source<T> {
    pub value: Option<T>,
    pub at: Option<Timestamp>,
    pub error: Option<String>,
}

impl<T> Source<T> {
    pub fn fetched(value: T, at: Timestamp) -> Self {
        Self {
            value: Some(value),
            at: Some(at),
            error: None,
        }
    }

    pub fn failed(error: impl Into<String>) -> Self {
        Self {
            value: None,
            at: None,
            error: Some(error.into()),
        }
    }

    pub fn empty() -> Self {
        Self {
            value: None,
            at: None,
            error: None,
        }
    }

    /// A good result replaces the value and clears the error; a failure keeps the last good value and its time.
    pub fn update(&mut self, result: Result<T, SourceError>, at: Timestamp) {
        match result {
            Ok(value) => *self = Self::fetched(value, at),
            Err(e) => self.fail(e.to_string()),
        }
    }

    pub fn fail(&mut self, error: impl Into<String>) {
        self.error = Some(error.into());
    }

    /// The value when the newest attempt succeeded.
    pub fn good(&self) -> Result<&T, String> {
        match (&self.value, &self.error) {
            (_, Some(error)) => Err(error.clone()),
            (Some(value), None) => Ok(value),
            (None, None) => Err("no data yet".into()),
        }
    }
}

/// Everything the collectors have read; `model::build` turns it into the model.
#[derive(Debug)]
pub struct Sources {
    pub records: Source<Records>,
    pub scope: Source<Scope>,
    pub next_tick: Source<NextTick>,
    pub config: Source<Config>,
    pub librarian: Source<Option<String>>,
    pub miner: Source<Option<String>>,
    pub sprites: Sheet,
    pub boards: BTreeMap<String, Source<Board>>,
}

impl Sources {
    /// Nothing fetched yet: every source reads "no data yet".
    pub fn empty() -> Self {
        Self {
            records: Source::empty(),
            scope: Source::empty(),
            next_tick: Source::empty(),
            config: Source::empty(),
            librarian: Source::empty(),
            miner: Source::empty(),
            sprites: Sheet::default_sheet(),
            boards: BTreeMap::new(),
        }
    }

    pub fn apply_local(&mut self, fetch: LocalFetch, at: Timestamp) {
        self.records.update(fetch.records, at);
        self.config.update(fetch.config, at);
        self.librarian.update(fetch.librarian, at);
        self.miner.update(fetch.miner, at);
        self.sprites = fetch.sprites;
    }

    pub fn apply_github(&mut self, fetch: GithubFetch, at: Timestamp) {
        self.scope.update(fetch.scope, at);
        if let Some(e) = fetch.config_error {
            for board in self.boards.values_mut() {
                board.fail(format!("owner list unreadable: {e}"));
            }
        }
        for (owner, board) in fetch.boards {
            self.boards
                .entry(owner)
                .or_insert_with(Source::empty)
                .update(board, at);
        }
    }

    pub fn apply_schedule(&mut self, fetch: ScheduleFetch, at: Timestamp) {
        self.next_tick.update(fetch.next_tick, at);
    }

    /// Marks every source `collector` feeds as failed, keeping the last good values.
    pub fn mark_dead(&mut self, collector: Collector, reason: &str) {
        let reason = format!("{collector} collector stopped: {reason}");
        match collector {
            Collector::Local => {
                self.records.fail(&reason);
                self.config.fail(&reason);
                self.librarian.fail(&reason);
                self.miner.fail(&reason);
            }
            Collector::Github => {
                self.scope.fail(&reason);
                for board in self.boards.values_mut() {
                    board.fail(&reason);
                }
            }
            Collector::Schedule => self.next_tick.fail(&reason),
        }
    }
}

type Fetch<T> = Result<T, SourceError>;

/// What one run of the local collector read.
pub struct LocalFetch {
    records: Fetch<Records>,
    config: Fetch<Config>,
    librarian: Fetch<Option<String>>,
    miner: Fetch<Option<String>>,
    sprites: Sheet,
}

/// What one run of the GitHub collector read: the scope and one board per owner.
pub struct GithubFetch {
    scope: Fetch<Scope>,
    config_error: Option<SourceError>,
    boards: Vec<(String, Fetch<Board>)>,
}

/// What one run of the schedule collector read.
pub struct ScheduleFetch {
    next_tick: Fetch<NextTick>,
}

fn in_dirs<T>(dirs: &Fetch<Dirs>, read: impl FnOnce(&Dirs) -> Fetch<T>) -> Fetch<T> {
    match dirs {
        Ok(dirs) => read(dirs),
        Err(e) => Err(e.clone()),
    }
}

pub fn fetch_local(runner: &Runner, dirs: &Fetch<Dirs>) -> LocalFetch {
    let config = in_dirs(dirs, sources::config);
    let sprites = match (&config, dirs) {
        (Ok(config), Ok(dirs)) => Sheet::from_config(config.sprites.as_ref(), &dirs.config),
        _ => Sheet::default_sheet(),
    };
    LocalFetch {
        records: sources::records(runner),
        config,
        sprites,
        librarian: in_dirs(dirs, |d| sources::last_report(d, "librarian")),
        miner: in_dirs(dirs, |d| sources::last_report(d, "miner")),
    }
}

/// The owners `config.json` lists.
pub fn read_owners(dirs: &Fetch<Dirs>) -> Fetch<Vec<String>> {
    in_dirs(dirs, sources::config).map(|config| config.owners)
}

fn joined<T>(handle: std::thread::ScopedJoinHandle<'_, T>) -> T {
    handle
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// Runs `team-status --scope-json`, then one `gh api graphql` per owner at the same time, each
/// searching only that owner's in-scope repos. Without owners (the config failed) no board is
/// queried and the config error is carried to `apply_github`; without a scope every board fails
/// pointing at the Scope source, which alone carries the scope error.
pub fn fetch_github(runner: &Runner, owners: Fetch<Vec<String>>, now: Timestamp) -> GithubFetch {
    let scope = sources::scope(runner);
    let (config_error, boards) = match owners {
        Ok(owners) => {
            let repos = scope.as_ref().map(|s| s.repos.as_slice());
            let boards = std::thread::scope(|s| {
                let queries: Vec<_> = owners
                    .into_iter()
                    .map(|owner| {
                        s.spawn(move || {
                            let board = match repos {
                                Ok(repos) => sources::board(runner, &owner, repos, now),
                                Err(_) => Err(SourceError("scope unavailable (see Scope)".into())),
                            };
                            (owner, board)
                        })
                    })
                    .collect();
                queries.into_iter().map(joined).collect()
            });
            (None, boards)
        }
        Err(e) => (Some(e), Vec::new()),
    };
    GithubFetch {
        boards,
        scope,
        config_error,
    }
}

pub fn fetch_schedule(runner: &Runner) -> ScheduleFetch {
    ScheduleFetch {
        next_tick: sources::next_tick(runner),
    }
}

/// Runs every collector once, all at the same time, and waits for them: one `gh api graphql`
/// per configured owner.
pub fn collect_once(runner: &Runner, dirs: &Fetch<Dirs>, now: Timestamp) -> Sources {
    let (local, github, schedule) = std::thread::scope(|s| {
        let local = s.spawn(|| fetch_local(runner, dirs));
        let schedule = s.spawn(|| fetch_schedule(runner));
        let github = fetch_github(runner, read_owners(dirs), now);
        (joined(local), github, joined(schedule))
    });
    let mut sources = Sources::empty();
    sources.apply_local(local, now);
    sources.apply_github(github, now);
    sources.apply_schedule(schedule, now);
    sources
}
