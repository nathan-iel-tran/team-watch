#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use jiff::Timestamp;
use team_watch::collect::{fetch_github, fetch_local, read_owners, Sources};
use team_watch::live::{Collectors, Now, Shared, Wake};
use team_watch::runner::Runner;
use team_watch::sources::Dirs;

const NOW: &str = "2026-12-16T21:00:00Z";
const LONG: Duration = Duration::from_secs(30);

const BOARD: &str =
    r#"{"data": {"issues": {"nodes": []}, "open_prs": {"nodes": []}, "merged": {"nodes": []}}}"#;
const SCOPE: &str = r#"{"topic": "example-topic", "owners": ["example-owner"], "repos": ["example-owner/app"], "truncated": false, "truncated_owners": []}"#;
const TICK: &str = r#"{"scheduler": "cron", "dispatch": "2026-12-16T21:06:00Z", "librarian": null, "miner": null, "unknown": {"librarian": "none", "miner": "none"}}"#;

struct World {
    bin: tempfile::TempDir,
    dirs: Dirs,
    _config: tempfile::TempDir,
    _state: tempfile::TempDir,
}

fn script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/bash\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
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
    script(&bin.path().join("team-status"), team_status);
    script(&bin.path().join("team-schedule"), &format!("echo '{TICK}'"));
    let gh = format!(
        "echo x >> '{calls}'\nif [ -e '{fail}' ]; then echo 'rate limited' >&2; exit 1; fi\necho '{BOARD}'",
        calls = bin.path().join("gh-calls").display(),
        fail = bin.path().join("gh-fail").display(),
    );
    script(&bin.path().join("gh"), &gh);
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
    let collectors =
        Collectors::start(&shared, world.runner(), Ok(world.dirs.clone()), fixed_now());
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
    let collectors =
        Collectors::start(&shared, world.runner(), Ok(world.dirs.clone()), fixed_now());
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
