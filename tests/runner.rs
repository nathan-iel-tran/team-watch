#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use team_watch::runner::{RunError, Runner};

fn fake(dir: &Path, name: &str, body: &str) {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/bash\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn runner(dir: &Path, limit: Duration) -> Runner {
    Runner::new()
        .with_path_prefix(dir)
        .unwrap()
        .with_timeouts(limit, limit)
}

fn gone(pid: i32) -> bool {
    (0..50).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        unsafe { libc::kill(pid, 0) != 0 }
    })
}

fn pid_in(path: &Path) -> i32 {
    fs::read_to_string(path).unwrap().trim().parse().unwrap()
}

#[test]
fn stdout_is_returned_and_stderr_ignored_on_success() {
    let dir = tempfile::tempdir().unwrap();
    fake(dir.path(), "tool", "echo noise >&2\necho out");
    let out = runner(dir.path(), Duration::from_secs(5)).local("tool", &[]);
    assert_eq!(out.unwrap(), "out\n");
}

#[test]
fn nonzero_exit_carries_code_and_stderr() {
    let dir = tempfile::tempdir().unwrap();
    fake(dir.path(), "tool", "echo why >&2\nexit 3");
    let err = runner(dir.path(), Duration::from_secs(5))
        .local("tool", &[])
        .unwrap_err();
    assert_eq!(err.to_string(), "tool exited 3: why");
}

#[test]
fn nonzero_exit_keeps_stdout() {
    let dir = tempfile::tempdir().unwrap();
    fake(dir.path(), "tool", "echo partial\necho why >&2\nexit 1");
    let err = runner(dir.path(), Duration::from_secs(5))
        .local("tool", &[])
        .unwrap_err();
    assert!(
        matches!(&err, RunError::Exit { stdout, stderr, .. } if stdout == "partial\n" && stderr == "why")
    );
}

#[test]
fn missing_command_is_a_spawn_error() {
    let err = Runner::new().local("team-watch-no-such-command", &[]);
    assert!(matches!(err, Err(RunError::Spawn { .. })));
}

#[test]
fn timeout_runs_traps_and_leaves_no_grandchild() {
    let dir = tempfile::tempdir().unwrap();
    let (trap, pids) = (dir.path().join("trapped"), dir.path().join("pid"));
    let body = format!(
        "trap 'touch {}; exit 0' TERM\nsleep 30 &\necho $! > {}\nwait",
        trap.display(),
        pids.display()
    );
    fake(dir.path(), "tool", &body);
    let err = runner(dir.path(), Duration::from_millis(500))
        .local("tool", &[])
        .unwrap_err();
    assert!(matches!(err, RunError::Timeout { .. }), "{err}");
    assert!(trap.exists(), "the TERM trap did not run");
    assert!(gone(pid_in(&pids)), "grandchild survived");
}

#[test]
fn a_stuck_command_is_killed_after_the_grace() {
    let dir = tempfile::tempdir().unwrap();
    fake(
        dir.path(),
        "tool",
        "trap '' TERM\nwhile true; do sleep 1; done",
    );
    let start = Instant::now();
    let err = runner(dir.path(), Duration::from_millis(300))
        .local("tool", &[])
        .unwrap_err();
    assert!(matches!(err, RunError::Timeout { .. }), "{err}");
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_grandchild_holding_the_pipe_hits_the_deadline() {
    let dir = tempfile::tempdir().unwrap();
    let pids = dir.path().join("pid");
    let body = format!("sleep 60 &\necho $! > {}\necho done", pids.display());
    fake(dir.path(), "tool", &body);
    let start = Instant::now();
    let err = runner(dir.path(), Duration::from_millis(500))
        .local("tool", &[])
        .unwrap_err();
    assert!(matches!(err, RunError::Timeout { .. }), "{err}");
    assert!(start.elapsed() < Duration::from_secs(10));
    assert!(gone(pid_in(&pids)), "grandchild survived");
}
