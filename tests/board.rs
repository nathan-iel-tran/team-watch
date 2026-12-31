#![cfg(unix)]

use crate::common;

use std::fs;
use std::path::Path;
use std::time::Duration;

use common::fake;
use serde_json::json;
use team_watch::runner::Runner;
use team_watch::sources;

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
        "open_prs": {"nodes": [{"number": 4, "title": "Add retry", "createdAt": "2026-12-21T00:00:00Z", "url": "https://github.com/example-owner/web/pull/4", "isDraft": false, "repository": {"nameWithOwner": "example-owner/web"}, "labels": {"nodes": [{"name": "REVIEWED"}]}, "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "SUCCESS"}}}]}}]},
        "merged": {"nodes": [{"number": 3, "url": "https://github.com/example-owner/web/pull/3", "mergedAt": "2026-12-22T20:30:00Z", "repository": {"nameWithOwner": "example-owner/web"}}]},
        "closed": {"nodes": [{"number": 9, "repository": {"nameWithOwner": "example-owner/app"}}]},
    }})
    .to_string()
}

fn repos() -> Vec<String> {
    vec!["example-owner/app".into(), "example-owner/web".into()]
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
    let board = sources::board(&runner(dir.path()), "example-owner", &repos(), now).unwrap();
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
        log.contains("repo:example-owner/app repo:example-owner/web is:issue is:open label:ready,claimed:eng,question,needs-human"),
        "{log}"
    );
    assert!(
        log.contains("repo:example-owner/app repo:example-owner/web is:pr is:open"),
        "{log}"
    );
    assert!(
        log.contains(
            "repo:example-owner/app repo:example-owner/web is:pr is:merged merged:>=2026-12-22"
        ),
        "{log}"
    );
    assert!(
        log.contains(
            "repo:example-owner/app repo:example-owner/web is:issue is:closed closed:>=2026-12-22"
        ),
        "{log}"
    );
    assert!(!log.contains("user:"), "{log}");
    assert_eq!(board.closed.len(), 1);
    assert_eq!(board.closed[0].number, 9);
    assert_eq!(board.closed[0].repo, "example-owner/app");
}

#[test]
fn board_searches_only_the_repos_of_its_owner() {
    let dir = tempfile::tempdir().unwrap();
    logging_gh(dir.path(), &gh_answer(1));
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    let repos = vec![
        "example-org/svc".to_string(),
        "example-owner/App".to_string(),
        "example-owner/web".to_string(),
    ];
    sources::board(&runner(dir.path()), "example-owner", &repos, now).unwrap();
    let log = fs::read_to_string(dir.path().join("gh.log")).unwrap();
    assert!(
        log.contains("repo:example-owner/App repo:example-owner/web is:pr is:open"),
        "{log}"
    );
    assert!(!log.contains("example-org"), "{log}");
}

#[test]
fn board_with_no_repos_in_scope_asks_nothing() {
    let dir = tempfile::tempdir().unwrap();
    logging_gh(dir.path(), &gh_answer(1));
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    let board = sources::board(&runner(dir.path()), "example-owner", &[], now).unwrap();
    assert!(board.issues.is_empty() && board.open_prs.is_empty() && board.merged.is_empty());
    assert!(board.closed.is_empty() && !board.truncated);
    assert!(!dir.path().join("gh.log").exists());
}

#[test]
fn board_answer_without_closed_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let answer = json!({"data": {"issues": {"nodes": []}, "open_prs": {"nodes": []}, "merged": {"nodes": []}}}).to_string();
    logging_gh(dir.path(), &answer);
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    assert!(sources::board(&runner(dir.path()), "example-owner", &repos(), now).is_err());
}

fn answer_with_pr(pr: serde_json::Value) -> String {
    json!({"data": {"issues": {"nodes": []}, "open_prs": {"nodes": [pr]}, "merged": {"nodes": []},
        "closed": {"nodes": []}}})
    .to_string()
}

fn pr_node() -> serde_json::Value {
    json!({"number": 4, "title": "Add retry", "createdAt": "2026-12-21T00:00:00Z",
        "url": "https://github.com/example-owner/web/pull/4", "isDraft": false,
        "repository": {"nameWithOwner": "example-owner/web"}, "labels": {"nodes": []},
        "commits": {"nodes": []}})
}

#[test]
fn board_reads_the_title_and_creation_time_of_an_open_pr() {
    let dir = tempfile::tempdir().unwrap();
    logging_gh(dir.path(), &answer_with_pr(pr_node()));
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    let board = sources::board(&runner(dir.path()), "example-owner", &repos(), now).unwrap();
    assert_eq!(board.open_prs[0].title, "Add retry");
    assert_eq!(board.open_prs[0].created_at, "2026-12-21T00:00:00Z");
}

#[test]
fn board_asks_for_the_title_and_creation_time_in_the_one_call() {
    let dir = tempfile::tempdir().unwrap();
    logging_gh(dir.path(), &answer_with_pr(pr_node()));
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    sources::board(&runner(dir.path()), "example-owner", &repos(), now).unwrap();
    let log = fs::read_to_string(dir.path().join("gh.log")).unwrap();
    assert_eq!(log.lines().count(), 1, "{log}");
    let alias = log.split("open_prs:search").nth(1).unwrap();
    let alias = alias.split("merged:search").next().unwrap();
    assert!(
        alias.contains("title") && alias.contains("createdAt"),
        "{alias}"
    );
}

#[test]
fn board_answer_with_an_open_pr_missing_title_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut pr = pr_node();
    pr.as_object_mut().unwrap().remove("title");
    logging_gh(dir.path(), &answer_with_pr(pr));
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    assert!(sources::board(&runner(dir.path()), "example-owner", &repos(), now).is_err());
}

#[test]
fn board_answer_with_an_open_pr_missing_created_at_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut pr = pr_node();
    pr.as_object_mut().unwrap().remove("createdAt");
    logging_gh(dir.path(), &answer_with_pr(pr));
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    assert!(sources::board(&runner(dir.path()), "example-owner", &repos(), now).is_err());
}

#[test]
fn board_flags_a_full_closed_search() {
    let dir = tempfile::tempdir().unwrap();
    let node = json!({"number": 1, "repository": {"nameWithOwner": "example-owner/app"}});
    let answer = json!({"data": {"issues": {"nodes": []}, "open_prs": {"nodes": []}, "merged": {"nodes": []},
        "closed": {"nodes": vec![node; 100]}}})
    .to_string();
    logging_gh(dir.path(), &answer);
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    assert!(
        sources::board(&runner(dir.path()), "example-owner", &repos(), now)
            .unwrap()
            .truncated
    );
}

#[test]
fn board_flags_a_full_search() {
    let dir = tempfile::tempdir().unwrap();
    logging_gh(dir.path(), &gh_answer(100));
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    assert!(
        sources::board(&runner(dir.path()), "example-owner", &repos(), now)
            .unwrap()
            .truncated
    );
}

#[test]
fn board_failure_carries_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    failing(dir.path(), "gh", 1, "gh: HTTP 502");
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    let err = sources::board(&runner(dir.path()), "example-owner", &repos(), now)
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
    let err = sources::board(&runner(dir.path()), "example-owner", &repos(), now)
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
    let err = sources::board(&r, "example-owner", &repos(), now)
        .unwrap_err()
        .to_string();
    assert!(err.contains("gh timed out"), "{err}");
}

#[test]
fn board_reads_the_merge_state_and_the_failed_checks_of_an_open_pr() {
    let dir = tempfile::tempdir().unwrap();
    let mut node = pr_node();
    node["mergeable"] = json!("CONFLICTING");
    node["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"state": "FAILURE", "contexts": {"nodes": [
        {"__typename": "CheckRun", "name": "lint", "conclusion": "SUCCESS"},
        {"__typename": "CheckRun", "name": "pr-template", "conclusion": "FAILURE"},
        {"__typename": "StatusContext", "context": "legacy/ci", "state": "ERROR"},
        {"__typename": "StatusContext", "context": "legacy/ok", "state": "SUCCESS"},
        {"__typename": "CheckRun", "name": "slow", "conclusion": null},
    ]}}}}]});
    logging_gh(dir.path(), &answer_with_pr(node));
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    let board = sources::board(&runner(dir.path()), "example-owner", &repos(), now).unwrap();
    let pr = &board.open_prs[0];
    assert_eq!(pr.mergeable.as_deref(), Some("CONFLICTING"));
    assert_eq!(pr.ci.as_deref(), Some("FAILURE"));
    assert_eq!(pr.failing, ["pr-template", "legacy/ci"]);
}

#[test]
fn board_reads_a_pr_with_no_merge_state_and_no_contexts() {
    let dir = tempfile::tempdir().unwrap();
    let mut node = pr_node();
    node["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"state": "SUCCESS"}}}]});
    logging_gh(dir.path(), &answer_with_pr(node));
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    let board = sources::board(&runner(dir.path()), "example-owner", &repos(), now).unwrap();
    let pr = &board.open_prs[0];
    assert_eq!(pr.mergeable, None);
    assert!(pr.failing.is_empty());
    assert_eq!(pr.ci.as_deref(), Some("SUCCESS"));
}

#[test]
fn the_query_asks_for_the_merge_state_and_the_check_contexts_in_the_same_call() {
    let dir = tempfile::tempdir().unwrap();
    logging_gh(dir.path(), &answer_with_pr(pr_node()));
    let now = "2026-12-23T09:00:00Z".parse().unwrap();
    sources::board(&runner(dir.path()), "example-owner", &repos(), now).unwrap();
    let log = fs::read_to_string(dir.path().join("gh.log")).unwrap();
    assert_eq!(log.lines().count(), 1);
    assert!(log.contains(" mergeable "), "{log}");
    assert!(log.contains("contexts(first:100)"), "{log}");
    assert!(log.contains("... on CheckRun{name conclusion}"), "{log}");
    assert!(log.contains("... on StatusContext{context state}"), "{log}");
}
