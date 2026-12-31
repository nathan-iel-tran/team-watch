#![cfg(unix)]

mod common;

use std::fs;
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use common::fake;
use jiff::Timestamp;
use team_watch::collect::{
    collect_once, fetch_github, fetch_local, read_owners, Collector, Sources,
};
use team_watch::live::{finish_run, Collectors, Now, Shared, Wake};
use team_watch::runner::Runner;
use team_watch::sources::Dirs;

const NOW: &str = "2026-12-16T21:00:00Z";
const LONG: Duration = Duration::from_secs(30);

const BOARD: &str = r#"{"data": {"issues": {"nodes": []}, "open_prs": {"nodes": []}, "merged": {"nodes": []}, "closed": {"nodes": []}}}"#;
const SCOPE: &str = r#"{"topic": "example-topic", "owners": ["example-owner"], "repos": ["example-owner/app"], "truncated": false, "truncated_owners": []}"#;
const SCOPE_TWO: &str = r#"{"topic": "example-topic", "owners": ["example-owner", "example-org"], "repos": ["example-owner/app", "example-org/svc"], "truncated": false, "truncated_owners": []}"#;
const TICK: &str = r#"{"scheduler": "cron", "dispatch": "2026-12-16T21:06:00Z", "librarian": null, "miner": null, "unknown": {"librarian": "none", "miner": "none"}}"#;

struct World {
    bin: tempfile::TempDir,
    dirs: Dirs,
    _config: tempfile::TempDir,
    _state: tempfile::TempDir,
}

fn world(team_status: &str) -> World {
    let (bin, config, state) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    fs::write(
        config.path().join("config.json"),
        r#"{"owners": ["example-owner"], "concurrency": 2}"#,
    )
    .unwrap();
    fake(bin.path(), "team-status", team_status);
    fake(bin.path(), "team-schedule", &format!("echo '{TICK}'"));
    let gh = format!(
        "echo x >> '{calls}'\nif [ -e '{fail}' ]; then echo 'rate limited' >&2; exit 1; fi\necho '{BOARD}'",
        calls = bin.path().join("gh-calls").display(),
        fail = bin.path().join("gh-fail").display(),
    );
    fake(bin.path(), "gh", &gh);
    let dirs = Dirs {
        config: config.path().to_path_buf(),
        state: state.path().to_path_buf(),
    };
    World {
        bin,
        dirs,
        _config: config,
        _state: state,
    }
}

fn status_script() -> String {
    format!("case \"$1\" in --json) echo '[]';; --scope-json) echo '{SCOPE}';; esac")
}

impl World {
    fn runner(&self) -> Runner {
        Runner::new().with_path_prefix(self.bin.path()).unwrap()
    }
}

fn fixed_now() -> Now {
    Arc::new(|| NOW.parse::<Timestamp>().unwrap())
}

fn wait_until(shared: &Shared, ready: impl Fn(&Sources) -> bool) {
    let mut seen = 0;
    loop {
        if ready(&shared.read()) {
            return;
        }
        match shared.wait_change(seen, LONG) {
            Wake::Changed(generation) => seen = generation,
            other => panic!("gave up waiting: {other:?}"),
        }
    }
}

#[test]
fn the_three_collectors_fill_the_shared_sources_once_each() {
    let world = world(&status_script());
    let shared = Shared::new();
    let collectors = Collectors::start(
        &shared,
        world.runner(),
        Ok(world.dirs.clone()),
        fixed_now(),
        Collector::Local.every(),
    );
    wait_until(&shared, |s| {
        s.records.good().is_ok()
            && s.config.good().is_ok()
            && s.scope.good().is_ok()
            && s.next_tick.good().is_ok()
            && s.boards
                .get("example-owner")
                .is_some_and(|b| b.good().is_ok())
    });
    shared.stop();
    collectors.join().unwrap();
    let calls = fs::read_to_string(world.bin.path().join("gh-calls")).unwrap();
    assert_eq!(calls.lines().count(), 1);
    assert_eq!(
        shared.read().records.at,
        Some(NOW.parse::<Timestamp>().unwrap())
    );
}

#[test]
fn every_team_source_says_the_team_is_not_installed_without_team_commands() {
    let world = world(&status_script());
    let empty = tempfile::tempdir().unwrap();
    let runner = Runner::new().with_only_path(empty.path()).unwrap();
    let now = NOW.parse::<Timestamp>().unwrap();
    let sources = collect_once(&runner, &Ok(world.dirs.clone()), now);
    let reason = |program: &str| {
        format!("{program} is not on PATH, so the do-no-work team is not installed on this machine")
    };
    assert_eq!(sources.records.good().err(), Some(reason("team-status")));
    assert_eq!(sources.scope.good().err(), Some(reason("team-status")));
    assert_eq!(
        sources.next_tick.good().err(),
        Some(reason("team-schedule"))
    );
}

#[test]
fn no_lock_is_held_while_a_command_runs() {
    let release = tempfile::tempdir().unwrap();
    let gate = release.path().join("go");
    let started = release.path().join("started");
    assert!(std::process::Command::new("mkfifo")
        .arg(&started)
        .status()
        .unwrap()
        .success());
    let blocked = format!(
        "case \"$1\" in --json) echo up > '{started}'; while [ ! -e '{gate}' ]; do sleep 0.02; done; echo '[]';; --scope-json) echo '{SCOPE}';; esac",
        started = started.display(),
        gate = gate.display(),
    );
    let world = world(&blocked);
    let shared = Shared::new();
    let collectors = Collectors::start(
        &shared,
        world.runner(),
        Ok(world.dirs.clone()),
        fixed_now(),
        Collector::Local.every(),
    );
    assert_eq!(fs::read_to_string(&started).unwrap(), "up\n");
    let (done, finished) = mpsc::channel();
    let probe = {
        let shared = shared.clone();
        thread::spawn(move || {
            let before = shared.read().records.good().is_err();
            shared.update(|_| {});
            done.send(before).unwrap();
        })
    };
    assert!(finished.recv_timeout(LONG).unwrap());
    probe.join().unwrap();
    fs::write(&gate, "").unwrap();
    wait_until(&shared, |s| s.records.good().is_ok());
    shared.stop();
    collectors.join().unwrap();
}

#[test]
fn a_failed_github_refresh_keeps_the_last_good_board_and_its_time() {
    let world = world(&status_script());
    let runner = world.runner();
    let owners = || read_owners(&Ok(world.dirs.clone()));
    let first = "2026-12-16T20:58:00Z".parse::<Timestamp>().unwrap();
    let second = "2026-12-16T20:59:00Z".parse::<Timestamp>().unwrap();
    let mut sources = Sources::empty();
    sources.apply_github(fetch_github(&runner, owners(), first), first);
    fs::write(world.bin.path().join("gh-fail"), "").unwrap();
    sources.apply_github(fetch_github(&runner, owners(), second), second);
    let board = &sources.boards["example-owner"];
    assert!(board.value.is_some());
    assert_eq!(board.at, Some(first));
    assert!(board.error.as_deref().unwrap().contains("rate limited"));
    assert_eq!(sources.scope.at, Some(second));
    assert!(sources.scope.good().is_ok());
}

#[test]
fn a_github_refresh_that_cannot_read_the_config_fails_the_boards_and_leaves_config_alone() {
    let world = world(&status_script());
    let runner = world.runner();
    let dirs = Ok(world.dirs.clone());
    let first = "2026-12-16T20:58:00Z".parse::<Timestamp>().unwrap();
    let second = "2026-12-16T20:59:00Z".parse::<Timestamp>().unwrap();
    let mut sources = Sources::empty();
    sources.apply_local(fetch_local(&runner, &dirs), first);
    sources.apply_github(fetch_github(&runner, read_owners(&dirs), first), first);
    let config = world.dirs.config.join("config.json");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, "{").unwrap();
    sources.apply_github(fetch_github(&runner, read_owners(&dirs), second), second);
    fs::write(&config, text).unwrap();
    assert!(sources.config.good().is_ok());
    let board = &sources.boards["example-owner"];
    assert!(board.value.is_some());
    assert_eq!(board.at, Some(first));
    assert!(board
        .error
        .as_deref()
        .unwrap()
        .contains("owner list unreadable"));
}

#[test]
fn an_unreadable_config_queries_no_owner_and_is_recorded() {
    let world = world(&status_script());
    fs::remove_file(world.dirs.config.join("config.json")).unwrap();
    let runner = world.runner();
    let at = NOW.parse::<Timestamp>().unwrap();
    let mut sources = Sources::empty();
    sources.apply_local(fetch_local(&runner, &Ok(world.dirs.clone())), at);
    sources.apply_github(
        fetch_github(&runner, read_owners(&Ok(world.dirs.clone())), at),
        at,
    );
    assert!(sources.boards.is_empty());
    assert!(sources.config.good().unwrap_err().contains("config.json"));
    assert!(!world.bin.path().join("gh-calls").exists());
}

#[test]
fn a_listener_failure_is_reported_before_the_collectors_finish_their_running_fetch() {
    let release = tempfile::tempdir().unwrap();
    let gate = release.path().join("go");
    let started = release.path().join("started");
    let blocked = format!(
        "case \"$1\" in --json) touch '{started}'; while [ ! -e '{gate}' ]; do sleep 0.02; done; echo '[]';; --scope-json) echo '{SCOPE}';; esac",
        started = started.display(),
        gate = gate.display(),
    );
    let world = world(&blocked);
    let shared = Shared::new();
    let collectors = Collectors::start(
        &shared,
        world.runner(),
        Ok(world.dirs.clone()),
        fixed_now(),
        Collector::Local.every(),
    );
    while !started.exists() {
        thread::sleep(Duration::from_millis(20));
    }
    shared.stop();
    let (reports, reported) = mpsc::channel();
    let finishing = thread::spawn(move || {
        finish_run(Err("listener is gone".into()), collectors, |line| {
            reports.send(line.to_string()).unwrap();
        })
    });
    assert_eq!(reported.recv_timeout(LONG).unwrap(), "listener is gone");
    assert!(!finishing.is_finished());
    fs::write(&gate, "").unwrap();
    assert!(!finishing.join().unwrap());
    assert!(reported.try_recv().is_err());
}

#[test]
fn a_clean_run_reports_nothing_and_succeeds() {
    let world = world(&status_script());
    let shared = Shared::new();
    let collectors = Collectors::start(
        &shared,
        world.runner(),
        Ok(world.dirs.clone()),
        fixed_now(),
        Collector::Local.every(),
    );
    shared.stop();
    let mut lines = Vec::new();
    assert!(finish_run(Ok(()), collectors, |line| lines.push(line.to_string())));
    assert!(lines.is_empty(), "{lines:?}");
}

fn gated(gate: &std::path::Path, parties: usize, then: &str) -> String {
    format!(
        "touch '{gate}/'$$\nfor _ in $(seq 100); do\n  if [ \"$(ls '{gate}' | wc -l)\" -ge {parties} ]; then\n{then}\n  fi\n  sleep 0.05\ndone\necho \"ran alone: $*\" >&2\nexit 1",
        gate = gate.display(),
    )
}

fn two_owner_world(parties: usize, gh: &str) -> (World, tempfile::TempDir) {
    let world = world(&status_script());
    let gate = tempfile::tempdir().unwrap();
    fs::write(
        world.dirs.config.join("config.json"),
        r#"{"owners": ["example-owner", "example-org"], "concurrency": 2}"#,
    )
    .unwrap();
    let status =
        format!("case \"$1\" in --json) echo '[]';; --scope-json) echo '{SCOPE_TWO}';; esac");
    fake(world.bin.path(), "team-status", &status);
    fake(world.bin.path(), "gh", &gated(gate.path(), parties, gh));
    (world, gate)
}

#[test]
fn a_github_refresh_queries_every_owner_at_once_after_the_scope() {
    let (world, _gate) = two_owner_world(2, &format!("echo '{BOARD}'; exit 0"));
    let at = NOW.parse::<Timestamp>().unwrap();
    let mut sources = Sources::empty();
    let dirs = Ok(world.dirs.clone());
    sources.apply_github(fetch_github(&world.runner(), read_owners(&dirs), at), at);
    assert!(sources.scope.good().is_ok(), "{:?}", sources.scope.error);
    for owner in ["example-owner", "example-org"] {
        let board = &sources.boards[owner];
        assert!(board.good().is_ok(), "{owner}: {:?}", board.error);
    }
}

#[test]
fn a_scope_failure_fails_every_board_with_a_pointer_to_the_scope_and_asks_github_nothing() {
    let world = world(
        "case \"$1\" in --json) echo '[]';; --scope-json) echo 'search failed' >&2; exit 1;; esac",
    );
    let at = NOW.parse::<Timestamp>().unwrap();
    let mut sources = Sources::empty();
    let dirs = Ok(world.dirs.clone());
    sources.apply_github(fetch_github(&world.runner(), read_owners(&dirs), at), at);
    assert!(sources.scope.good().is_err());
    let error = sources.boards["example-owner"].good().unwrap_err();
    assert!(error.contains("scope unavailable"), "{error}");
    assert!(!error.contains("search failed"), "{error}");
    let scope_error = sources.scope.good().unwrap_err();
    assert!(scope_error.contains("search failed"), "{scope_error}");
    assert!(!world.bin.path().join("gh-calls").exists());
}

#[test]
fn an_owner_that_fails_while_the_others_run_fails_only_its_board() {
    let gh = format!(
        "case \"$*\" in *repo:example-org/*) echo 'rate limited' >&2; exit 1;; esac; echo '{BOARD}'; exit 0"
    );
    let (world, _gate) = two_owner_world(2, &gh);
    let at = NOW.parse::<Timestamp>().unwrap();
    let mut sources = Sources::empty();
    let dirs = Ok(world.dirs.clone());
    sources.apply_github(fetch_github(&world.runner(), read_owners(&dirs), at), at);
    assert!(sources.scope.good().is_ok(), "{:?}", sources.scope.error);
    assert!(sources.boards["example-owner"].good().is_ok());
    assert!(sources.boards["example-org"]
        .good()
        .unwrap_err()
        .contains("rate limited"));
}

#[test]
fn once_runs_the_three_collectors_at_once() {
    let (world, gate) = two_owner_world(2, &format!("echo '{BOARD}'; exit 0"));
    let local = gated(gate.path(), 3, "echo '[]'; exit 0");
    let scope = gated(gate.path(), 3, &format!("echo '{SCOPE_TWO}'; exit 0"));
    let status = format!("case \"$1\" in --json) {local};; --scope-json) {scope};; esac");
    fake(world.bin.path(), "team-status", &status);
    fake(
        world.bin.path(),
        "team-schedule",
        &gated(gate.path(), 3, &format!("echo '{TICK}'; exit 0")),
    );
    let boards_gate = tempfile::tempdir().unwrap();
    fake(
        world.bin.path(),
        "gh",
        &gated(boards_gate.path(), 2, &format!("echo '{BOARD}'; exit 0")),
    );
    let at = NOW.parse::<Timestamp>().unwrap();
    let sources = collect_once(&world.runner(), &Ok(world.dirs.clone()), at);
    assert!(
        sources.records.good().is_ok(),
        "{:?}",
        sources.records.error
    );
    assert!(
        sources.next_tick.good().is_ok(),
        "{:?}",
        sources.next_tick.error
    );
    assert!(sources.scope.good().is_ok(), "{:?}", sources.scope.error);
    for owner in ["example-owner", "example-org"] {
        assert!(sources.boards[owner].good().is_ok(), "{owner}");
    }
}
