use std::collections::BTreeMap;
use std::time::Duration;

use jiff::Timestamp;

use crate::runner::Runner;
use crate::sources::{self, Board, Config, Dirs, NextTick, Records, Scope, SourceError};

/// The three collector threads of the design.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collector {
    Local,
    Github,
    Schedule,
}

const COLLECTORS: [Collector; 3] = [Collector::Local, Collector::Github, Collector::Schedule];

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

    pub fn from_result(result: Result<T, SourceError>, at: Timestamp) -> Self {
        match result {
            Ok(value) => Self::fetched(value, at),
            Err(e) => Self::failed(e.to_string()),
        }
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
    pub boards: BTreeMap<String, Source<Board>>,
}

/// Runs every collector once, in order, on the calling thread: one `gh api graphql` per configured owner.
pub fn collect_once(runner: &Runner, dirs: &Result<Dirs, SourceError>, now: Timestamp) -> Sources {
    let in_dirs = |read: &dyn Fn(&Dirs) -> Result<Option<String>, SourceError>| match dirs {
        Ok(dirs) => Source::from_result(read(dirs), now),
        Err(e) => Source::failed(e.to_string()),
    };
    let config = match dirs {
        Ok(dirs) => Source::from_result(sources::config(dirs), now),
        Err(e) => Source::failed(e.to_string()),
    };
    let owners = config
        .value
        .as_ref()
        .map_or_else(Vec::new, |c| c.owners.clone());
    let boards = owners
        .into_iter()
        .map(|owner| {
            let board = Source::from_result(sources::board(runner, &owner, now), now);
            (owner, board)
        })
        .collect();
    Sources {
        records: Source::from_result(sources::records(runner), now),
        scope: Source::from_result(sources::scope(runner), now),
        next_tick: Source::from_result(sources::next_tick(runner), now),
        config,
        librarian: in_dirs(&|d| sources::last_report(d, "librarian")),
        miner: in_dirs(&|d| sources::last_report(d, "miner")),
        boards,
    }
}
