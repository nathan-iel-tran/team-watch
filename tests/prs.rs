use std::collections::BTreeMap;

use jiff::{Timestamp, Zoned};
use serde_json::{json, Value};
use team_watch::collect::{Source, Sources};
use team_watch::model::{self, Clock, Model, State};
use team_watch::sources::{Board, BoardPr, Config, NextTick, Records, Scope, Tick};

const OWNER: &str = "example-owner";
const NOW: &str = "2026-12-16T21:00:00Z";
const FETCHED: &str = "2026-12-16T20:58:00Z";

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

struct Spec<'a> {
    project: &'a str,
    number: u64,
    created: &'a str,
    labels: &'a [&'a str],
    ci: Option<&'a str>,
    draft: bool,
    mergeable: Option<&'a str>,
    contexts: Vec<Value>,
}

fn spec(number: u64, created: &str) -> Spec<'_> {
    Spec {
        project: "app",
        number,
        created,
        labels: &[],
        ci: None,
        draft: false,
        mergeable: Some("MERGEABLE"),
        contexts: Vec::new(),
    }
}

fn pr(s: &Spec) -> BoardPr {
    let commits = s.ci.map_or(
        json!([]),
        |state| json!([{"commit": {"statusCheckRollup": {"state": state, "contexts": {"nodes": s.contexts}}}}]),
    );
    serde_json::from_value(json!({
        "number": s.number, "title": format!("title {}", s.number), "createdAt": s.created,
        "url": format!("https://github.com/{OWNER}/{}/pull/{}", s.project, s.number),
        "isDraft": s.draft, "mergeable": s.mergeable,
        "repository": {"nameWithOwner": format!("{OWNER}/{}", s.project)},
        "labels": {"nodes": s.labels.iter().map(|n| json!({"name": n})).collect::<Vec<_>>()},
        "commits": {"nodes": commits},
    }))
    .unwrap()
}

fn board(open_prs: Vec<BoardPr>) -> Board {
    Board {
        issues: Vec::new(),
        open_prs,
        merged: Vec::new(),
        closed: Vec::new(),
        truncated: false,
    }
}

fn scope() -> Scope {
    let repos: Vec<String> = ["app", "web"]
        .iter()
        .map(|r| format!("{OWNER}/{r}"))
        .collect();
    serde_json::from_value(json!({
        "topic": "example-topic", "owners": [OWNER],
        "repos": repos,
        "truncated": false, "truncated_owners": [],
    }))
    .unwrap()
}

fn config() -> Config {
    serde_json::from_value(json!({"owners": [OWNER], "concurrency": 2})).unwrap()
}

fn world(board: Board) -> Sources {
    let now = at(NOW);
    Sources {
        records: Source::fetched(
            Records {
                records: Vec::new(),
                skipped: Vec::new(),
            },
            now,
        ),
        scope: Source::fetched(scope(), now),
        next_tick: Source::fetched(
            NextTick {
                scheduler: "cron".into(),
                dispatch: Tick::At(at("2026-12-16T21:06:00Z")),
                librarian: Tick::At(at("2026-12-17T14:00:00Z")),
                miner: Tick::Unknown("not scheduled".into()),
            },
            now,
        ),
        config: Source::fetched(config(), now),
        librarian: Source::fetched(None, now),
        miner: Source::fetched(None, now),
        sprites: team_watch::sprites::Sheet::default_sheet(),
        boards: BTreeMap::from([(OWNER.to_string(), Source::fetched(board, now))]),
    }
}

fn build(sources: &Sources) -> Model {
    let zoned: Zoned = "2026-12-17T08:00:00+11:00[Australia/Sydney]"
        .parse()
        .unwrap();
    model::build(sources, &Clock::new(&zoned).unwrap())
}

fn numbers(m: &Model) -> Vec<u64> {
    m.prs.jobs.iter().map(|j| j.number).collect()
}

fn waits(m: &Model) -> Vec<&'static str> {
    m.prs.jobs.iter().map(|j| j.wait).collect()
}

fn json_of(m: &Model) -> Value {
    serde_json::to_value(m).unwrap()
}

fn five_groups() -> Vec<BoardPr> {
    let green = |number, labels| Spec {
        ci: Some("SUCCESS"),
        labels,
        ..spec(number, "2026-12-10T00:00:00Z")
    };
    vec![
        pr(&Spec {
            ci: None,
            ..spec(5, "2026-12-10T00:00:00Z")
        }),
        pr(&Spec {
            ci: Some("PENDING"),
            ..spec(4, "2026-12-10T00:00:00Z")
        }),
        pr(&Spec {
            ci: Some("FAILURE"),
            ..spec(3, "2026-12-10T00:00:00Z")
        }),
        pr(&green(2, &[])),
        pr(&green(1, &["REVIEWED"])),
    ]
}

#[test]
fn every_wait_group_is_listed_in_order() {
    let m = build(&world(board(five_groups())));
    assert_eq!(m.prs.state, State::Ok);
    assert_eq!(waits(&m), ["ready", "review", "red", "running", "none"]);
    assert_eq!(numbers(&m), [1, 2, 3, 4, 5]);
}

#[test]
fn a_green_reviewed_pr_is_ready_with_its_labels_and_ci() {
    let m = build(&world(board(five_groups())));
    let first = &json_of(&m)["prs"]["jobs"][0];
    assert_eq!(first["repo"], "example-owner/app");
    assert_eq!(first["number"], 1);
    assert_eq!(first["title"], "title 1");
    assert_eq!(first["url"], "https://github.com/example-owner/app/pull/1");
    assert_eq!(first["created"], "2026-12-10T00:00:00Z");
    assert_eq!(first["ci"], "success");
    assert_eq!(first["reviewed"], true);
    assert_eq!(first["needs_human"], false);
    assert_eq!(first["wait"], "ready");
    assert!(first.get("stale_since").is_none());
}

#[test]
fn error_and_expected_checks_map_to_red_and_running() {
    let m = build(&world(board(vec![
        pr(&Spec {
            ci: Some("ERROR"),
            ..spec(1, "2026-12-10T00:00:00Z")
        }),
        pr(&Spec {
            ci: Some("EXPECTED"),
            ..spec(2, "2026-12-10T00:00:00Z")
        }),
        pr(&Spec {
            ci: Some("SOMETHING_NEW"),
            ..spec(3, "2026-12-10T00:00:00Z")
        }),
    ])));
    assert_eq!(waits(&m), ["red", "running", "none"]);
}

#[test]
fn the_needs_human_label_is_reported() {
    let m = build(&world(board(vec![pr(&Spec {
        labels: &["needs-human"],
        ci: Some("SUCCESS"),
        ..spec(1, "2026-12-10T00:00:00Z")
    })])));
    assert!(m.prs.jobs[0].needs_human);
    assert_eq!(m.prs.jobs[0].wait, "review");
}

#[test]
fn the_oldest_comes_first_within_a_group() {
    let red = |number, created| {
        pr(&Spec {
            ci: Some("FAILURE"),
            ..spec(number, created)
        })
    };
    let m = build(&world(board(vec![
        red(1, "2026-12-12T00:00:00Z"),
        red(2, "2026-12-10T00:00:00Z"),
        red(3, "2026-12-11T00:00:00Z"),
    ])));
    assert_eq!(numbers(&m), [2, 3, 1]);
}

#[test]
fn a_draft_is_left_out_and_counted() {
    let m = build(&world(board(vec![
        pr(&spec(1, "2026-12-10T00:00:00Z")),
        pr(&Spec {
            draft: true,
            ..spec(2, "2026-12-10T00:00:00Z")
        }),
        pr(&Spec {
            draft: true,
            ..spec(3, "2026-12-10T00:00:00Z")
        }),
    ])));
    assert_eq!(numbers(&m), [1]);
    assert_eq!(m.prs.drafts, 2);
}

#[test]
fn a_repo_outside_the_scope_is_left_out_and_not_counted() {
    let m = build(&world(board(vec![
        pr(&spec(1, "2026-12-10T00:00:00Z")),
        pr(&Spec {
            project: "elsewhere",
            ..spec(2, "2026-12-10T00:00:00Z")
        }),
        pr(&Spec {
            project: "elsewhere",
            draft: true,
            ..spec(3, "2026-12-10T00:00:00Z")
        }),
    ])));
    assert_eq!(numbers(&m), [1]);
    assert_eq!(m.prs.drafts, 0);
}

#[test]
fn no_open_pr_is_an_ok_empty_list() {
    let m = build(&world(board(Vec::new())));
    assert_eq!(m.prs.state, State::Ok);
    assert_eq!(m.prs.error, None);
    assert!(m.prs.jobs.is_empty());
}

#[test]
fn a_bad_creation_time_is_a_warning_and_no_created() {
    let m = build(&world(board(vec![pr(&spec(1, "yesterday"))])));
    assert_eq!(m.prs.jobs[0].created, None);
    assert!(m
        .sources
        .local
        .warnings
        .iter()
        .any(|w| w.contains("pull/1") && w.contains("yesterday")));
}

#[test]
fn a_failed_github_with_no_earlier_fetch_is_unknown_with_no_prs() {
    let mut sources = world(board(Vec::new()));
    sources
        .boards
        .insert(OWNER.into(), Source::failed("gh exited 1: HTTP 502"));
    let m = build(&sources);
    assert_eq!(m.prs.state, State::Unknown);
    assert!(m.prs.error.as_deref().unwrap().contains("HTTP 502"));
    assert!(m.prs.jobs.is_empty());
}

fn stale(good: Board) -> Source<Board> {
    Source {
        value: Some(good),
        at: Some(at(FETCHED)),
        error: Some("gh exited 1".into()),
    }
}

#[test]
fn a_failed_refresh_keeps_the_last_good_prs_stale_with_nothing_guessed() {
    let mut sources = world(board(Vec::new()));
    sources
        .boards
        .insert(OWNER.into(), stale(board(five_groups())));
    let m = build(&sources);
    assert_eq!(m.prs.state, State::Unknown);
    assert!(m.prs.error.as_deref().unwrap().contains("gh exited 1"));
    assert_eq!(m.prs.jobs.len(), 5);
    for job in &m.prs.jobs {
        assert_eq!(job.stale_since.as_deref(), Some(FETCHED));
        assert_eq!(job.ci, "unknown");
        assert_eq!(job.reviewed, None);
        assert_eq!(job.wait, "none");
    }
}

#[test]
fn a_failed_scope_keeps_the_last_good_prs_too() {
    let mut sources = world(board(five_groups()));
    sources.scope.fail("scope exited 1");
    let m = build(&sources);
    assert_eq!(m.prs.state, State::Unknown);
    assert!(m.prs.error.as_deref().unwrap().contains("scope exited 1"));
    assert_eq!(m.prs.jobs.len(), 5);
    assert!(m.prs.jobs.iter().all(|j| j.stale_since.is_some()));
}

#[test]
fn a_stale_pr_of_a_repo_outside_the_last_good_scope_stays_out() {
    let mut sources = world(board(vec![pr(&Spec {
        project: "elsewhere",
        ..spec(1, "2026-12-10T00:00:00Z")
    })]));
    sources.scope.fail("scope exited 1");
    let m = build(&sources);
    assert!(m.prs.jobs.is_empty());
}

fn org_scope() -> Scope {
    serde_json::from_value(json!({
        "topic": "t", "owners": [OWNER, "example-org"],
        "repos": [format!("{OWNER}/app"), "example-org/svc"],
        "truncated": false, "truncated_owners": [],
    }))
    .unwrap()
}

fn org_pr(number: u64) -> BoardPr {
    serde_json::from_value(json!({
        "number": number, "title": "svc work", "createdAt": "2026-12-11T00:00:00Z",
        "url": format!("https://github.com/example-org/svc/pull/{number}"), "isDraft": false,
        "repository": {"nameWithOwner": "example-org/svc"},
        "labels": {"nodes": []}, "commits": {"nodes": []},
    }))
    .unwrap()
}

#[test]
fn with_one_owner_down_the_other_owners_prs_stay_live() {
    let mut sources = world(board(vec![pr(&spec(1, "2026-12-10T00:00:00Z"))]));
    sources.scope = Source::fetched(org_scope(), at(NOW));
    sources
        .boards
        .insert("example-org".into(), stale(board(vec![org_pr(9)])));
    let m = build(&sources);
    assert_eq!(m.prs.state, State::Unknown);
    let stale_flags: Vec<(u64, bool)> = m
        .prs
        .jobs
        .iter()
        .map(|j| (j.number, j.stale_since.is_some()))
        .collect();
    assert_eq!(stale_flags, [(1, false), (9, true)]);
}

#[test]
fn a_truncated_search_adds_no_gap_to_the_prs() {
    let mut b = board(vec![pr(&spec(1, "2026-12-10T00:00:00Z"))]);
    b.truncated = true;
    let m = build(&world(b));
    assert_eq!(m.prs.state, State::Ok);
    assert!(m.header.truncated);
    assert_eq!(numbers(&m), [1]);
}

#[test]
fn the_model_json_carries_prs_next_to_the_stations() {
    let v = json_of(&build(&world(board(five_groups()))));
    assert_eq!(v["prs"]["state"], "ok");
    assert_eq!(v["prs"]["drafts"], 0);
    assert_eq!(v["prs"]["jobs"].as_array().unwrap().len(), 5);
}

#[test]
fn a_failed_records_source_leaves_the_prs_ok_and_listed_once() {
    let mut sources = world(board(five_groups()));
    sources.records.fail("team-status exited 2");
    let m = build(&sources);
    assert_eq!(m.stations.intake.state, State::Unknown);
    assert_eq!(m.prs.state, State::Ok);
    assert_eq!(numbers(&m), [1, 2, 3, 4, 5]);
    assert!(m.prs.jobs.iter().all(|j| j.stale_since.is_none()));
}

#[test]
fn a_pr_with_no_creation_time_comes_last_in_its_group() {
    let m = build(&world(board(vec![
        pr(&spec(1, "yesterday")),
        pr(&spec(2, "2026-12-12T00:00:00Z")),
    ])));
    assert_eq!(numbers(&m), [2, 1]);
}

fn failed_run(name: &str) -> Value {
    json!({"__typename": "CheckRun", "name": name, "conclusion": "FAILURE"})
}

fn blocked(ci: &'static str, extra: Spec<'static>) -> BoardPr {
    pr(&Spec {
        ci: Some(ci),
        labels: &["REVIEWED"],
        ..extra
    })
}

#[test]
fn a_conflicting_pr_is_conflict_whatever_its_checks_say() {
    let at = "2026-12-10T00:00:00Z";
    let m = build(&world(board(vec![
        blocked(
            "SUCCESS",
            Spec {
                mergeable: Some("CONFLICTING"),
                ..spec(1, at)
            },
        ),
        blocked(
            "FAILURE",
            Spec {
                mergeable: Some("CONFLICTING"),
                contexts: vec![failed_run("pr-template")],
                ..spec(2, at)
            },
        ),
        blocked(
            "PENDING",
            Spec {
                mergeable: Some("CONFLICTING"),
                ..spec(3, at)
            },
        ),
    ])));
    assert_eq!(waits(&m), ["conflict", "conflict", "conflict"]);
    assert!(m.prs.jobs.iter().all(|j| j.merge == "conflict"));
    assert_eq!(m.prs.jobs[1].failing, ["pr-template"]);
}

#[test]
fn a_failed_pr_names_its_failed_checks_in_order() {
    let at = "2026-12-10T00:00:00Z";
    let contexts = vec![
        json!({"__typename": "CheckRun", "name": "lint", "conclusion": "SUCCESS"}),
        failed_run("pr-template"),
        json!({"__typename": "StatusContext", "context": "legacy/ci", "state": "ERROR"}),
        json!({"__typename": "StatusContext", "context": "legacy/ok", "state": "SUCCESS"}),
        json!({"__typename": "CheckRun", "name": "tests", "conclusion": "TIMED_OUT"}),
        json!({"__typename": "CheckRun", "name": "slow", "conclusion": null}),
    ];
    let m = build(&world(board(vec![
        blocked(
            "FAILURE",
            Spec {
                contexts,
                ..spec(1, at)
            },
        ),
        blocked("FAILURE", spec(2, at)),
    ])));
    assert_eq!(waits(&m), ["red", "red"]);
    assert_eq!(m.prs.jobs[0].failing, ["pr-template", "legacy/ci", "tests"]);
    assert!(m.prs.jobs[1].failing.is_empty());
    let first = &json_of(&m)["prs"]["jobs"][0];
    assert_eq!(
        first["failing"],
        json!(["pr-template", "legacy/ci", "tests"])
    );
    assert!(json_of(&m)["prs"]["jobs"][1].get("failing").is_none());
}

#[test]
fn failed_checks_are_not_named_while_the_rollup_is_green() {
    let at = "2026-12-10T00:00:00Z";
    let m = build(&world(board(vec![blocked(
        "SUCCESS",
        Spec {
            contexts: vec![failed_run("flaky")],
            ..spec(1, at)
        },
    )])));
    assert!(m.prs.jobs[0].failing.is_empty());
}

#[test]
fn an_unknown_or_missing_merge_state_is_not_ready() {
    let at = "2026-12-10T00:00:00Z";
    let m = build(&world(board(vec![
        blocked(
            "SUCCESS",
            Spec {
                mergeable: Some("UNKNOWN"),
                ..spec(1, at)
            },
        ),
        blocked(
            "SUCCESS",
            Spec {
                mergeable: None,
                ..spec(2, at)
            },
        ),
        blocked(
            "SUCCESS",
            Spec {
                mergeable: Some("MERGEABLE"),
                ..spec(3, at)
            },
        ),
    ])));
    assert_eq!(waits(&m), ["ready", "unknown", "unknown"]);
    assert_eq!(numbers(&m), [3, 1, 2]);
    assert_eq!(m.prs.jobs[1].merge, "unknown");
    assert_eq!(m.prs.jobs[0].merge, "clean");
}

#[test]
fn a_green_reviewed_needs_human_pr_is_human_not_ready() {
    let at = "2026-12-10T00:00:00Z";
    let m = build(&world(board(vec![
        pr(&Spec {
            ci: Some("SUCCESS"),
            labels: &["REVIEWED", "needs-human"],
            ..spec(1, at)
        }),
        pr(&Spec {
            ci: Some("SUCCESS"),
            labels: &["REVIEWED"],
            ..spec(2, at)
        }),
        pr(&Spec {
            ci: Some("FAILURE"),
            labels: &["needs-human"],
            ..spec(3, at)
        }),
    ])));
    assert_eq!(waits(&m), ["ready", "human", "red"]);
    assert_eq!(numbers(&m), [2, 1, 3]);
}

#[test]
fn waits_sort_ready_review_human_unknown_red_conflict_running_none() {
    let at = "2026-12-10T00:00:00Z";
    let m = build(&world(board(vec![
        pr(&Spec {
            ci: None,
            ..spec(8, at)
        }),
        pr(&Spec {
            ci: Some("PENDING"),
            ..spec(7, at)
        }),
        pr(&Spec {
            ci: Some("SUCCESS"),
            mergeable: Some("CONFLICTING"),
            ..spec(6, at)
        }),
        pr(&Spec {
            ci: Some("FAILURE"),
            ..spec(5, at)
        }),
        pr(&Spec {
            ci: Some("SUCCESS"),
            labels: &["REVIEWED"],
            mergeable: Some("UNKNOWN"),
            ..spec(4, at)
        }),
        pr(&Spec {
            ci: Some("SUCCESS"),
            labels: &["REVIEWED", "needs-human"],
            ..spec(3, at)
        }),
        pr(&Spec {
            ci: Some("SUCCESS"),
            ..spec(2, at)
        }),
        pr(&Spec {
            ci: Some("SUCCESS"),
            labels: &["REVIEWED"],
            ..spec(1, at)
        }),
    ])));
    assert_eq!(
        waits(&m),
        ["ready", "review", "human", "unknown", "red", "conflict", "running", "none"]
    );
}

#[test]
fn a_stale_pr_keeps_no_merge_state_and_no_failed_checks() {
    let at = "2026-12-10T00:00:00Z";
    let mut sources = world(board(Vec::new()));
    sources.boards.insert(
        OWNER.into(),
        stale(board(vec![pr(&Spec {
            ci: Some("FAILURE"),
            mergeable: Some("CONFLICTING"),
            contexts: vec![failed_run("pr-template")],
            ..spec(1, at)
        })])),
    );
    let m = build(&sources);
    assert_eq!(m.prs.jobs[0].merge, "unknown");
    assert!(m.prs.jobs[0].failing.is_empty());
}
