use std::collections::BTreeMap;

use jiff::Timestamp;

use crate::sources::{Board, Config, NextTick, Records, Scope};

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
