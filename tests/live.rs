use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

use jiff::{Timestamp, Zoned};
use team_watch::collect::{Collector, Source, Sources};
use team_watch::live::{run_collector, Shared, Wake};
use team_watch::model::{self, Clock};
use team_watch::sources::{Board, SourceError};

const LONG: Duration = Duration::from_secs(30);

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn failure(reason: &str) -> Result<u32, SourceError> {
    Err(SourceError(reason.into()))
}

#[test]
fn a_failed_refresh_keeps_the_last_good_value_and_time_and_records_the_error() {
    let mut source = Source::empty();
    source.update(Ok(7), at("2026-12-16T20:58:00Z"));
    source.update(failure("gh exited 1"), at("2026-12-16T20:59:00Z"));
    assert_eq!(source.value, Some(7));
    assert_eq!(source.at, Some(at("2026-12-16T20:58:00Z")));
    assert_eq!(source.error.as_deref(), Some("gh exited 1"));
    assert_eq!(source.good(), Err("gh exited 1".into()));
}

#[test]
fn a_good_refresh_clears_the_error() {
    let mut source = Source::empty();
    source.update(failure("boom"), at("2026-12-16T20:58:00Z"));
    source.update(Ok(9), at("2026-12-16T20:59:00Z"));
    assert_eq!(source.good(), Ok(&9));
    assert_eq!(source.at, Some(at("2026-12-16T20:59:00Z")));
}

#[test]
fn an_empty_source_is_not_data() {
    let source: Source<u32> = Source::empty();
    assert_eq!(source.good(), Err("no data yet".into()));
}

#[test]
fn an_update_wakes_a_waiter_with_the_new_generation() {
    let shared = Shared::new();
    let seen = shared.generation();
    let waiter = {
        let shared = shared.clone();
        thread::spawn(move || shared.wait_change(seen, LONG))
    };
    shared.update(|_| {});
    assert_eq!(waiter.join().unwrap(), Wake::Changed(seen + 1));
}

#[test]
fn waiting_on_a_stale_generation_returns_at_once() {
    let shared = Shared::new();
    shared.update(|_| {});
    assert_eq!(shared.wait_change(0, LONG), Wake::Changed(1));
}

#[test]
fn a_wait_times_out_when_nothing_changes() {
    let shared = Shared::new();
    let seen = shared.generation();
    assert_eq!(
        shared.wait_change(seen, Duration::from_millis(20)),
        Wake::Timeout
    );
}

#[test]
fn stop_wakes_waiters_and_sleepers() {
    let shared = Shared::new();
    let seen = shared.generation();
    let waiter = {
        let shared = shared.clone();
        thread::spawn(move || shared.wait_change(seen, LONG))
    };
    let sleeper = {
        let shared = shared.clone();
        thread::spawn(move || shared.sleep(LONG))
    };
    shared.stop();
    assert_eq!(waiter.join().unwrap(), Wake::Stopped);
    assert!(sleeper.join().unwrap());
}

#[test]
fn a_sleep_ignores_updates_and_runs_to_its_end() {
    let shared = Shared::new();
    shared.update(|_| {});
    assert!(!shared.sleep(Duration::from_millis(20)));
}

#[test]
fn a_collector_runs_until_stopped() {
    let shared = Shared::new();
    let (ran, runs) = mpsc::channel();
    let handle = run_collector(&shared, Collector::Local, move || {
        ran.send(()).unwrap();
    });
    runs.recv_timeout(LONG).unwrap();
    shared.stop();
    handle.join().unwrap();
}

#[test]
fn a_collector_that_panics_marks_everything_it_feeds_as_failed() {
    for collector in [Collector::Local, Collector::Github, Collector::Schedule] {
        let shared = Shared::new();
        let before = shared.generation();
        let handle = run_collector(&shared, collector, || panic!("disk on fire"));
        assert!(handle.join().is_err());
        assert!(shared.generation() > before, "{collector}");
        let sources = shared.read();
        let errors: Vec<Option<String>> = match collector {
            Collector::Local => vec![
                sources.records.error.clone(),
                sources.config.error.clone(),
                sources.librarian.error.clone(),
                sources.miner.error.clone(),
            ],
            Collector::Github => vec![sources.scope.error.clone()],
            Collector::Schedule => vec![sources.next_tick.error.clone()],
        };
        for error in errors {
            let error = error.unwrap();
            assert!(error.contains(&format!("{collector} collector stopped")));
            assert!(error.contains("disk on fire"), "{error}");
        }
    }
}

#[test]
fn a_dead_collector_keeps_its_last_value_but_the_model_shows_the_error() {
    let shared = Shared::new();
    let fetched = at("2026-12-16T21:00:00Z");
    shared.update(|s: &mut Sources| s.next_tick.update(Ok(tick()), fetched));
    let handle = run_collector(&shared, Collector::Schedule, || panic!("gone"));
    assert!(handle.join().is_err());
    let sources = shared.read();
    assert!(sources.next_tick.value.is_some());
    assert_eq!(sources.next_tick.at, Some(fetched));
    let clock = Clock::new(&"2026-12-16T21:00:30Z[UTC]".parse::<Zoned>().unwrap()).unwrap();
    let model = model::build(&sources, &clock);
    assert!(!model.sources.schedule.ok);
    assert!(model
        .sources
        .schedule
        .error
        .unwrap()
        .contains("schedule collector stopped"));
    assert_eq!(model.header.next_tick, None);
}

#[test]
fn a_dead_github_collector_fails_every_board_but_keeps_its_data() {
    let shared = Shared::new();
    let fetched = at("2026-12-16T21:00:00Z");
    shared.update(|s: &mut Sources| {
        let config = serde_json::from_str(r#"{"owners": ["example-owner", "example-org"]}"#);
        s.config.update(Ok(config.unwrap()), fetched);
        for owner in ["example-owner", "example-org"] {
            let board = Board {
                issues: Vec::new(),
                open_prs: Vec::new(),
                merged: Vec::new(),
                closed: Vec::new(),
                truncated: false,
            };
            s.boards
                .insert(owner.into(), Source::fetched(board, fetched));
        }
    });
    let handle = run_collector(&shared, Collector::Github, || panic!("gh vanished"));
    assert!(handle.join().is_err());
    let sources = shared.read();
    assert_eq!(sources.boards.len(), 2);
    for (owner, board) in &sources.boards {
        let error = board.error.as_deref().unwrap();
        assert!(
            error.contains("github collector stopped"),
            "{owner}: {error}"
        );
        assert!(error.contains("gh vanished"), "{owner}: {error}");
        assert!(board.value.is_some(), "{owner}");
        assert_eq!(board.at, Some(fetched), "{owner}");
    }
    let clock = Clock::new(&"2026-12-16T21:00:30Z[UTC]".parse::<Zoned>().unwrap()).unwrap();
    let model = model::build(&sources, &clock);
    assert!(!model.sources.github.ok);
    assert_eq!(
        model.header.github_at.as_deref(),
        Some("2026-12-16T21:00:00Z")
    );
}

#[test]
fn an_update_changes_the_sources_before_the_generation_moves() {
    let shared = Shared::new();
    let before = shared.generation();
    let seen_inside = Arc::new(Mutex::new(None));
    let (inside, probe) = (shared.clone(), seen_inside.clone());
    shared.update(move |_| {
        *probe.lock().unwrap() = Some(inside.generation());
    });
    assert_eq!(*seen_inside.lock().unwrap(), Some(before));
    assert_eq!(shared.generation(), before + 1);
}

#[test]
fn a_stopped_collector_is_not_reported_dead() {
    let shared = Shared::new();
    let (ran, runs) = mpsc::channel();
    let handle = run_collector(&shared, Collector::Local, move || {
        ran.send(()).unwrap();
    });
    runs.recv_timeout(LONG).unwrap();
    shared.stop();
    handle.join().unwrap();
    let error = shared.read().records.error.clone();
    assert_eq!(error, None);
}

fn tick() -> team_watch::sources::NextTick {
    use team_watch::sources::{NextTick, Tick};
    NextTick {
        scheduler: "cron".into(),
        dispatch: Tick::At(at("2026-12-16T21:06:00Z")),
        librarian: Tick::Unknown("none".into()),
        miner: Tick::Unknown("none".into()),
    }
}
