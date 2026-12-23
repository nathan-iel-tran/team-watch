#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use serde_json::json;
use team_watch::runner::Runner;
use team_watch::sources;

fn fake(dir: &Path, name: &str, body: &str) {
    let path = dir.join(name);
    fs::write(
        &path,
        format!(
            "#!/bin/bash
{body}
"
        ),
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn runner(dir: &Path) -> Runner {
    Runner::new().with_path_prefix(dir).unwrap()
}

fn printing(dir: &Path, name: &str, stdout: &str) {
    fake(
        dir,
        name,
        &format!(
            "cat <<'EOF'
{stdout}
EOF"
        ),
    );
}

fn failing(dir: &Path, name: &str, code: i32, stderr: &str) {
    fake(
        dir,
        name,
        &format!(
            "echo '{stderr}' >&2
exit {code}"
        ),
    );
}

fn gh_answer(issues: usize) -> String {
    let node = |n: usize| json!({"number": n, "title": "t", "url": format!("https://github.com/example-owner/app/issues/{n}"), "createdAt": "2026-12-20T00:00:00Z", "repository": {"nameWithOwner": "example-owner/app"}, "labels": {"nodes": [{"name": "ready"}]}});
    json!({"data": {
        "issues": {"nodes": (1..=issues).map(node).collect::<Vec<_>>()},
        "open_prs": {"nodes": [{"number": 4, "url": "https://github.com/example-owner/web/pull/4", "isDraft": false, "repository": {"nameWithOwner": "example-owner/web"}, "labels": {"nodes": [{"name": "REVIEWED"}]}, "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "SUCCESS"}}}]}}]},
        "merged": {"nodes": [{"number": 3, "url": "https://github.com/example-owner/web/pull/3", "mergedAt": "2026-12-22T20:30:00Z", "repository": {"nameWithOwner": "example-owner/web"}}]},
    }})
    .to_string()
}

fn logging_gh(dir: &Path, answer: &str) {
    let log = dir.join("gh.log");
    fake(
        dir,
        "gh",
        &format!(
            "echo \"$*\" >> {}\ncat <<'EOF'\n{answer}\nEOF",
            log.display()
        ),
    );
}

#[test]
fn board_parses_one_owner_with_one_call() {
    let dir = tempfile::tempdir().unwrap();
    logging_gh(dir.path(), &gh_answer(2));
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    let board = sources::board(&runner(dir.path()), "example-owner", now).unwrap();
    assert_eq!(board.issues.len(), 2);
    assert_eq!(board.issues[0].labels, ["ready"]);
    assert_eq!(board.issues[0].repo, "example-owner/app");
    assert_eq!(board.open_prs[0].ci.as_deref(), Some("SUCCESS"));
    assert!(board.open_prs[0].labels.contains(&"REVIEWED".to_string()));
    assert_eq!(
        board.merged[0].url,
        "https://github.com/example-owner/web/pull/3"
    );
    assert!(!board.truncated);
    let log = fs::read_to_string(dir.path().join("gh.log")).unwrap();
    assert_eq!(log.lines().count(), 1);
    assert!(log.starts_with("api graphql "), "{log}");
    assert!(log.contains("merged:>=2026-12-22"), "{log}");
    assert!(
        log.contains(
            "user:example-owner is:issue is:open label:ready,claimed:eng,question,needs-human"
        ),
        "{log}"
    );
}

#[test]
fn board_flags_a_full_search() {
    let dir = tempfile::tempdir().unwrap();
    logging_gh(dir.path(), &gh_answer(100));
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    assert!(
        sources::board(&runner(dir.path()), "example-owner", now)
            .unwrap()
            .truncated
    );
}

#[test]
fn board_failure_carries_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    failing(dir.path(), "gh", 1, "gh: HTTP 502");
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    let err = sources::board(&runner(dir.path()), "example-owner", now)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("gh exited 1") && err.contains("HTTP 502"),
        "{err}"
    );
}

#[test]
fn board_graphql_errors_are_source_errors() {
    let dir = tempfile::tempdir().unwrap();
    printing(
        dir.path(),
        "gh",
        r#"{"errors":[{"message":"rate limited"}]}"#,
    );
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    let err = sources::board(&runner(dir.path()), "example-owner", now)
        .unwrap_err()
        .to_string();
    assert!(err.contains("rate limited"), "{err}");
}

#[test]
fn board_timeout_is_a_source_error() {
    let dir = tempfile::tempdir().unwrap();
    fake(dir.path(), "gh", "exec sleep 5");
    let r = runner(dir.path()).with_timeouts(Duration::from_secs(30), Duration::from_millis(200));
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    let err = sources::board(&r, "example-owner", now)
        .unwrap_err()
        .to_string();
    assert!(err.contains("gh timed out"), "{err}");
}
