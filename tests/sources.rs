#![cfg(unix)]

use crate::common;

use std::path::Path;
use std::time::Duration;

use common::fake;
use team_watch::runner::Runner;
use team_watch::sources::{self, Tick};

fn runner(dir: &Path) -> Runner {
    Runner::new().with_path_prefix(dir).unwrap()
}

fn short(dir: &Path) -> Runner {
    runner(dir).with_timeouts(Duration::from_millis(200), Duration::from_millis(200))
}

fn printing(dir: &Path, name: &str, stdout: &str) {
    fake(dir, name, &format!("cat <<'EOF'\n{stdout}\nEOF"));
}

fn failing(dir: &Path, name: &str, code: i32, stderr: &str) {
    fake(dir, name, &format!("echo '{stderr}' >&2\nexit {code}"));
}

const RECORDS: &str = r#"[{"repo":"example-owner/app","issue":7,"status":"running","runs":2,"started":"2026-12-23T01:00:00Z","ended":null,"pr":"","reason":"","alive":true,"_key":"k","_tail":"log line","chief_log":[{"at":"2026-12-23T02:00:00Z","outcome":"answered","comment":"x"}]},{"repo":"example-owner/web","issue":9,"status":"pr","started":"2026-12-22T01:00:00Z","ended":"2026-12-22T02:00:00Z","pr":"https://github.com/example-owner/web/pull/4","alive":false}]"#;

#[test]
fn records_parse_and_ignore_extras() {
    let dir = tempfile::tempdir().unwrap();
    printing(dir.path(), "team-status", RECORDS);
    let found = sources::records(&runner(dir.path())).unwrap();
    assert!(found.skipped.is_empty());
    let records = found.records;
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].repo, "example-owner/app");
    assert_eq!(records[0].issue, 7);
    assert!(records[0].alive);
    assert_eq!(records[0].chief_log[0].outcome.as_deref(), Some("answered"));
    assert_eq!(records[1].status, "pr");
    assert_eq!(records[1].ended.as_deref(), Some("2026-12-22T02:00:00Z"));
}

#[test]
fn a_record_keeps_the_exit_when_team_status_gives_it() {
    let dir = tempfile::tempdir().unwrap();
    printing(
        dir.path(),
        "team-status",
        r#"[{"repo":"example-owner/app","issue":1,"status":"running","alive":false,"exit_code":0,"exited":"2026-12-23T01:05:00Z"},{"repo":"example-owner/app","issue":2,"status":"running","alive":false,"exit_code":null,"exited":null},{"repo":"example-owner/app","issue":3,"status":"running","alive":false}]"#,
    );
    let records = sources::records(&runner(dir.path())).unwrap().records;
    assert_eq!(records[0].exit_code, Some(0));
    assert_eq!(records[0].exited.as_deref(), Some("2026-12-23T01:05:00Z"));
    assert_eq!(records[1].exit_code, None);
    assert_eq!(records[2].exit_code, None);
    assert_eq!(records[2].exited, None);
}

#[test]
fn a_record_keeps_the_engineers_question() {
    let dir = tempfile::tempdir().unwrap();
    printing(
        dir.path(),
        "team-status",
        r#"[{"repo":"example-owner/app","issue":3,"status":"question","question":"Which button style do you want?"},{"repo":"example-owner/app","issue":4,"status":"running"}]"#,
    );
    let records = sources::records(&runner(dir.path())).unwrap().records;
    assert_eq!(
        records[0].question.as_deref(),
        Some("Which button style do you want?")
    );
    assert_eq!(records[1].question, None);
}

fn exiting_with(dir: &Path, code: i32, stdout: &str, stderr: &str) {
    fake(
        dir,
        "team-status",
        &format!("echo '{stderr}' >&2\ncat <<'EOF'\n{stdout}\nEOF\nexit {code}"),
    );
}

#[test]
fn exit_1_with_valid_stdout_keeps_the_records_and_warns() {
    let dir = tempfile::tempdir().unwrap();
    exiting_with(
        dir.path(),
        1,
        RECORDS,
        "team-status: unreadable record x.json",
    );
    let found = sources::records(&runner(dir.path())).unwrap();
    assert_eq!(found.records.len(), 2);
    assert_eq!(found.skipped, ["team-status: unreadable record x.json"]);
}

#[test]
fn exit_1_with_empty_or_unparsable_stdout_is_an_error_with_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    for stdout in ["", "not json"] {
        exiting_with(dir.path(), 1, stdout, "team-status: no state dir");
        let err = sources::records(&runner(dir.path()))
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("exited 1") && err.contains("no state dir"),
            "{err}"
        );
    }
}

#[test]
fn other_exit_codes_are_errors_even_with_stdout() {
    let dir = tempfile::tempdir().unwrap();
    exiting_with(dir.path(), 2, RECORDS, "team-status: usage");
    let err = sources::records(&runner(dir.path()))
        .unwrap_err()
        .to_string();
    assert!(err.contains("exited 2") && err.contains("usage"), "{err}");
}

#[test]
fn records_malformed_output_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    printing(dir.path(), "team-status", "not json");
    let err = sources::records(&runner(dir.path()))
        .unwrap_err()
        .to_string();
    assert!(err.contains("team-status --json"), "{err}");
}

#[test]
fn timeout_becomes_a_source_error() {
    let dir = tempfile::tempdir().unwrap();
    fake(dir.path(), "team-status", "exec sleep 5");
    let r = runner(dir.path()).with_timeouts(Duration::from_millis(200), Duration::from_secs(30));
    let err = sources::records(&r).unwrap_err().to_string();
    assert!(err.contains("timed out"), "{err}");
}

#[test]
fn scope_parses_and_flags_truncation() {
    let dir = tempfile::tempdir().unwrap();
    printing(
        dir.path(),
        "team-status",
        r#"{"topic":"claude-team","owners":["example-owner","example-org"],"repos":["example-owner/app"],"truncated":true,"truncated_owners":["example-org"]}"#,
    );
    let scope = sources::scope(&runner(dir.path())).unwrap();
    assert_eq!(scope.repos, ["example-owner/app"]);
    assert!(scope.truncated);
    assert_eq!(scope.truncated_owners, ["example-org"]);
}

#[test]
fn scope_exit_codes_carry_stderr() {
    let dir = tempfile::tempdir().unwrap();
    for (code, reason) in [(1, "allow_topic is unset"), (2, "usage error")] {
        failing(dir.path(), "team-status", code, reason);
        let err = sources::scope(&runner(dir.path())).unwrap_err().to_string();
        assert!(
            err.contains(&format!("exited {code}")) && err.contains(reason),
            "{err}"
        );
    }
}

#[test]
fn next_tick_parses_times_and_reasons() {
    let dir = tempfile::tempdir().unwrap();
    fake(
        dir.path(),
        "team-schedule",
        r#"echo "team-schedule: scheduler systemd (auto)" >&2
echo '{"scheduler":"systemd","dispatch":"2026-12-23T04:33:17Z","librarian":"2026-12-23T15:30:00Z","miner":null,"unknown":{"miner":"team-schedule installs no miner timer"}}'"#,
    );
    let tick = sources::next_tick(&runner(dir.path())).unwrap();
    assert_eq!(tick.scheduler, "systemd");
    assert_eq!(
        tick.dispatch,
        Tick::At("2026-12-23T04:33:17Z".parse().unwrap())
    );
    assert_eq!(
        tick.librarian,
        Tick::At("2026-12-23T15:30:00Z".parse().unwrap())
    );
    assert_eq!(
        tick.miner,
        Tick::Unknown("team-schedule installs no miner timer".into())
    );
}

#[test]
fn next_tick_null_without_reason_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    printing(
        dir.path(),
        "team-schedule",
        r#"{"scheduler":"launchd","dispatch":null,"librarian":null,"miner":null,"unknown":{"miner":"none"}}"#,
    );
    let err = sources::next_tick(&runner(dir.path()))
        .unwrap_err()
        .to_string();
    assert!(err.contains("dispatch"), "{err}");
}

#[test]
fn next_tick_exit_1_carries_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    failing(
        dir.path(),
        "team-schedule",
        1,
        "team-schedule: no team timer is installed",
    );
    let err = sources::next_tick(&runner(dir.path()))
        .unwrap_err()
        .to_string();
    assert!(err.contains("no team timer is installed"), "{err}");
}

#[test]
fn partial_records_are_skipped_and_counted() {
    let dir = tempfile::tempdir().unwrap();
    printing(
        dir.path(),
        "team-status",
        r#"[{"repo":"example-owner/app","issue":1,"status":"pr","chief_log":[{"at":"x"},"junk"]},{"issue":2,"status":"pr"},{"repo":"example-owner/app","status":"pr"},{"repo":"example-owner/app","issue":4,"status":"failed","chief_log":"none"}]"#,
    );
    let found = sources::records(&runner(dir.path())).unwrap();
    let issues: Vec<u64> = found.records.iter().map(|r| r.issue).collect();
    assert_eq!(issues, [1, 4]);
    assert_eq!(found.records[0].chief_log.len(), 1);
    assert_eq!(found.records[0].chief_log[0].outcome, None);
    assert_eq!(found.skipped.len(), 2);
    assert!(found.skipped[0].starts_with("record 2:") && found.skipped[0].contains("repo"));
    assert!(found.skipped[1].starts_with("record 3:") && found.skipped[1].contains("issue"));
}

#[test]
fn scope_and_next_tick_time_out_with_a_reason() {
    let dir = tempfile::tempdir().unwrap();
    fake(dir.path(), "team-status", "exec sleep 5");
    fake(dir.path(), "team-schedule", "exec sleep 5");
    let scope = sources::scope(&short(dir.path())).unwrap_err().to_string();
    let tick = sources::next_tick(&short(dir.path()))
        .unwrap_err()
        .to_string();
    assert!(scope.contains("team-status timed out"), "{scope}");
    assert!(tick.contains("team-schedule timed out"), "{tick}");
}

#[test]
fn scope_gets_the_github_timeout_not_the_local_one() {
    let dir = tempfile::tempdir().unwrap();
    fake(
        dir.path(),
        "team-status",
        "sleep 0.6\necho '{\"topic\":\"t\",\"owners\":[],\"repos\":[],\"truncated\":false,\"truncated_owners\":[]}'",
    );
    let r = runner(dir.path()).with_timeouts(Duration::from_millis(200), Duration::from_secs(10));
    assert!(sources::scope(&r).is_ok());
    assert!(sources::records(&r).is_err());
}
