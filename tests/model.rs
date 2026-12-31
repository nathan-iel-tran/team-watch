use std::collections::BTreeMap;

use jiff::{Timestamp, Zoned};
use serde_json::{json, Value};
use team_watch::collect::{Source, Sources};
use team_watch::model::{self, Cause, Clock, Model, State, Station};
use team_watch::sources::{
    Board, BoardIssue, BoardPr, ClosedIssue, Config, MergedPr, NextTick, Record, Tick,
};
use team_watch::sources::{Records, Scope};

const SYDNEY_MORNING: &str = "2026-12-17T08:00:00+11:00[Australia/Sydney]";
const OWNER: &str = "example-owner";

fn clock(at: &str) -> Clock {
    Clock::new(&at.parse::<Zoned>().unwrap()).unwrap()
}

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn record(repo: &str, issue: u64, status: &str, extra: Value) -> Record {
    let mut row = json!({"repo": format!("{OWNER}/{repo}"), "issue": issue, "status": status});
    row.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    serde_json::from_value(row).unwrap()
}

fn issue(repo: &str, number: u64, labels: &[&str], created: &str) -> BoardIssue {
    serde_json::from_value(json!({
        "number": number, "title": format!("title {number}"),
        "url": format!("https://github.com/{OWNER}/{repo}/issues/{number}"),
        "createdAt": created, "repository": {"nameWithOwner": format!("{OWNER}/{repo}")},
        "labels": {"nodes": labels.iter().map(|n| json!({"name": n})).collect::<Vec<_>>()},
    }))
    .unwrap()
}

fn pr_url(repo: &str, number: u64) -> String {
    format!("https://github.com/{OWNER}/{repo}/pull/{number}")
}

fn open_pr(repo: &str, number: u64, labels: &[&str], ci: Option<&str>) -> BoardPr {
    let commits = ci.map_or(
        json!([]),
        |s| json!([{"commit": {"statusCheckRollup": {"state": s}}}]),
    );
    serde_json::from_value(json!({
        "number": number, "title": format!("pr {number}"), "createdAt": "2026-12-10T00:00:00Z",
        "url": pr_url(repo, number), "isDraft": false,
        "repository": {"nameWithOwner": format!("{OWNER}/{repo}")},
        "labels": {"nodes": labels.iter().map(|n| json!({"name": n})).collect::<Vec<_>>()},
        "commits": {"nodes": commits},
    }))
    .unwrap()
}

fn merged(repo: &str, number: u64, merged_at: &str) -> MergedPr {
    serde_json::from_value(json!({
        "number": number, "url": pr_url(repo, number), "mergedAt": merged_at,
        "repository": {"nameWithOwner": format!("{OWNER}/{repo}")},
    }))
    .unwrap()
}

fn board(issues: Vec<BoardIssue>, open_prs: Vec<BoardPr>, merged: Vec<MergedPr>) -> Board {
    Board {
        issues,
        open_prs,
        merged,
        closed: Vec::new(),
        truncated: false,
    }
}

fn closed(repo: &str, number: u64) -> ClosedIssue {
    serde_json::from_value(json!({
        "number": number, "repository": {"nameWithOwner": format!("{OWNER}/{repo}")},
    }))
    .unwrap()
}

#[test]
fn a_failed_record_whose_issue_is_closed_is_not_in_needs_you() {
    let mut open_board = board(vec![], vec![], vec![]);
    let sources = world(
        vec![
            record("app", 1, "failed", json!({"ended": "2026-12-16T20:00:00Z"})),
            record(
                "app",
                2,
                "blocked",
                json!({"ended": "2026-12-16T20:10:00Z"}),
            ),
            record("app", 3, "failed", json!({"ended": "2026-12-16T20:20:00Z"})),
        ],
        board(vec![], vec![], vec![]),
    );
    let before = build(&sources);
    assert_eq!(
        refs(&before.stations.needs_you),
        ["app#1", "app#2", "app#3"]
    );
    assert_eq!(before.today.failed, Some(3));

    open_board.closed = vec![closed("app", 1), closed("app", 2)];
    let after = build(&world(
        vec![
            record("app", 1, "failed", json!({"ended": "2026-12-16T20:00:00Z"})),
            record(
                "app",
                2,
                "blocked",
                json!({"ended": "2026-12-16T20:10:00Z"}),
            ),
            record("app", 3, "failed", json!({"ended": "2026-12-16T20:20:00Z"})),
        ],
        open_board,
    ));
    assert_eq!(refs(&after.stations.needs_you), ["app#3"]);
    assert_eq!(
        after.needs_you_first.unwrap().reference,
        "example-owner/app#3"
    );
    assert_eq!(after.today.failed, Some(1));
}

#[test]
fn failed_today_is_unknown_when_the_board_that_would_close_issues_is_down() {
    let mut sources = world(
        vec![
            record("app", 1, "failed", json!({"ended": "2026-12-16T20:00:00Z"})),
            record("app", 2, "failed", json!({"ended": "2026-12-16T20:10:00Z"})),
            record("app", 3, "failed", json!({"ended": "2026-12-16T20:20:00Z"})),
        ],
        {
            let mut b = board(vec![], vec![], vec![]);
            b.closed = vec![closed("app", 1), closed("app", 2)];
            b
        },
    );
    assert_eq!(build(&sources).today.failed, Some(1));
    failed_github(&mut sources, "scope unavailable");
    assert_eq!(build(&sources).today.failed, None);
}

#[test]
fn a_long_run_whose_process_just_exited_is_stuck_process_gone() {
    let m = build(&world(
        vec![record(
            "app",
            1,
            "running",
            json!({"started": "2026-12-16T20:00:00Z", "alive": false}),
        )],
        board(vec![], vec![], vec![]),
    ));
    assert_eq!(stuck_kinds(&m)[0].1, "process_gone");
    let job = m.stations.engineers.slots[0].job.as_ref().unwrap();
    assert_eq!(job.flag, None);
}

fn gone(extra: Value) -> Model {
    let mut fields = json!({"started": "2026-12-16T20:00:00Z", "alive": false});
    fields
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    build(&world(
        vec![record("app", 1, "running", fields)],
        board(vec![], vec![], vec![]),
    ))
}

#[test]
fn a_gone_process_that_exited_zero_is_finished_not_stuck() {
    let m = gone(json!({"exit_code": 0, "exited": "2026-12-16T20:30:00Z"}));
    assert!(stuck_kinds(&m).is_empty());
    assert_eq!(m.header.stuck, Some(0));
    let slot = &m.stations.engineers.slots[0];
    let job = slot.job.as_ref().unwrap();
    assert_eq!(slot.alive, Some(false));
    assert_eq!(
        job.finished.as_ref().unwrap().since.as_deref(),
        Some("2026-12-16T20:30:00Z")
    );
}

#[test]
fn a_gone_process_that_exited_nonzero_is_stuck() {
    let m = gone(json!({"exit_code": 137, "exited": "2026-12-16T20:30:00Z"}));
    assert_eq!(stuck_kinds(&m)[0].1, "process_gone");
    assert_eq!(m.header.stuck, Some(1));
    assert!(m.stations.engineers.slots[0]
        .job
        .as_ref()
        .unwrap()
        .finished
        .is_none());
}

#[test]
fn a_gone_process_with_no_exit_is_stuck() {
    let m = gone(json!({"exit_code": null, "exited": null}));
    assert_eq!(stuck_kinds(&m)[0].1, "process_gone");
    assert!(m.stations.engineers.slots[0]
        .job
        .as_ref()
        .unwrap()
        .finished
        .is_none());
}

#[test]
fn a_live_process_is_never_finished() {
    let m = gone(json!({"alive": true, "exit_code": 0, "exited": "2026-12-16T20:30:00Z"}));
    assert!(m.stations.engineers.slots[0]
        .job
        .as_ref()
        .unwrap()
        .finished
        .is_none());
}

#[test]
fn a_finished_job_with_no_exit_time_is_still_finished() {
    let m = gone(json!({"exit_code": 0}));
    let finished = m.stations.engineers.slots[0]
        .job
        .as_ref()
        .unwrap()
        .finished
        .as_ref()
        .unwrap();
    assert_eq!(finished.since, None);
}

fn scope(repos: &[&str]) -> Scope {
    serde_json::from_value(json!({
        "topic": "example-topic", "owners": [OWNER],
        "repos": repos.iter().map(|r| format!("{OWNER}/{r}")).collect::<Vec<_>>(),
        "truncated": false, "truncated_owners": [],
    }))
    .unwrap()
}

fn config(concurrency: u32) -> Config {
    serde_json::from_value(json!({"owners": [OWNER], "concurrency": concurrency})).unwrap()
}

fn world(records: Vec<Record>, board: Board) -> Sources {
    let now = at("2026-12-16T21:00:00Z");
    Sources {
        records: Source::fetched(
            Records {
                records,
                skipped: Vec::new(),
            },
            now,
        ),
        scope: Source::fetched(scope(&["app", "web", "worker"]), now),
        next_tick: Source::fetched(
            NextTick {
                scheduler: "cron".into(),
                dispatch: Tick::At(at("2026-12-16T21:06:00Z")),
                librarian: Tick::At(at("2026-12-17T14:00:00Z")),
                miner: Tick::Unknown("not scheduled".into()),
            },
            now,
        ),
        config: Source::fetched(config(2), now),
        librarian: Source::fetched(Some("2026-12-16".into()), now),
        miner: Source::fetched(None, now),
        sprites: team_watch::sprites::Sheet::default_sheet(),
        boards: BTreeMap::from([(OWNER.to_string(), Source::fetched(board, now))]),
    }
}

fn build(sources: &Sources) -> Model {
    model::build(sources, &clock(SYDNEY_MORNING))
}

fn refs(station: &Station) -> Vec<String> {
    station
        .jobs
        .iter()
        .map(|j| format!("{}#{}", j.repo.rsplit('/').next().unwrap(), j.issue))
        .collect()
}

fn engineer_refs(model: &Model) -> Vec<String> {
    model
        .stations
        .engineers
        .slots
        .iter()
        .filter_map(|s| s.job.as_ref())
        .map(|j| format!("{}#{}", j.repo.rsplit('/').next().unwrap(), j.issue))
        .collect()
}

fn failed_github(sources: &mut Sources, reason: &str) {
    sources
        .boards
        .insert(OWNER.to_string(), Source::failed(reason));
}

#[test]
fn a_job_lands_at_each_station() {
    let sources = world(
        vec![
            record(
                "app",
                1,
                "running",
                json!({"started": "2026-12-16T20:00:00Z", "alive": true}),
            ),
            record("app", 2, "answered", json!({})),
            record("app", 3, "handoff", json!({})),
            record("web", 4, "pr", json!({"pr": pr_url("web", 40)})),
            record("web", 5, "pr", json!({"pr": pr_url("web", 50)})),
        ],
        board(
            vec![
                issue("app", 10, &["ready"], "2026-12-10T00:00:00Z"),
                issue("app", 11, &["claimed:eng"], "2026-12-10T00:00:00Z"),
                issue("web", 12, &["question"], "2026-12-10T00:00:00Z"),
                issue("web", 13, &["needs-human"], "2026-12-10T00:00:00Z"),
            ],
            vec![open_pr("web", 40, &[], Some("PENDING"))],
            vec![merged("web", 50, "2026-12-16T20:30:00Z")],
        ),
    );
    let m = build(&sources);
    assert_eq!(refs(&m.stations.intake), ["app#10"]);
    assert_eq!(refs(&m.stations.dispatch), ["app#11"]);
    assert_eq!(engineer_refs(&m), ["app#1"]);
    assert_eq!(refs(&m.stations.chief_answer), ["app#2"]);
    assert_eq!(refs(&m.stations.handoff), ["app#3"]);
    assert_eq!(refs(&m.stations.review), ["web#4"]);
    assert_eq!(refs(&m.stations.shipped), ["web#5"]);
    assert_eq!(refs(&m.stations.needs_you), ["web#12", "web#13"]);
    assert_eq!(
        m.stations.dispatch.jobs[0].flag,
        Some("claimed, no run here")
    );
}

#[test]
fn a_fresh_ready_label_beats_old_records() {
    let old = ["question", "failed", "blocked", "handoff", "pr", "pr"];
    let mut records = Vec::new();
    let mut issues = Vec::new();
    for (n, status) in old.iter().enumerate() {
        let n = n as u64 + 1;
        let extra = json!({"ended": "2026-12-16T20:00:00Z", "pr": pr_url("app", n)});
        records.push(record("app", n, status, extra));
        issues.push(issue("app", n, &["ready"], "2026-12-10T00:00:00Z"));
    }
    let sources = world(
        records,
        board(
            issues,
            vec![open_pr("app", 5, &[], None)],
            vec![merged("app", 6, "2026-12-16T20:30:00Z")],
        ),
    );
    let m = build(&sources);
    assert_eq!(refs(&m.stations.intake).len(), 6);
    assert!(m.stations.needs_you.jobs.is_empty());
    assert!(m.stations.handoff.jobs.is_empty());
    assert!(m.stations.review.jobs.is_empty());
    assert!(m.stations.shipped.jobs.is_empty());
}

#[test]
fn ready_does_not_beat_a_live_run_or_a_pending_chief_resume() {
    let sources = world(
        vec![
            record("app", 1, "running", json!({})),
            record("app", 2, "answered", json!({})),
        ],
        board(
            vec![
                issue("app", 1, &["ready"], "2026-12-10T00:00:00Z"),
                issue("app", 2, &["ready"], "2026-12-10T00:00:00Z"),
            ],
            vec![],
            vec![],
        ),
    );
    let m = build(&sources);
    assert_eq!(engineer_refs(&m), ["app#1"]);
    assert_eq!(refs(&m.stations.chief_answer), ["app#2"]);
    assert!(m.stations.intake.jobs.is_empty());
}

#[test]
fn ready_with_a_blocking_label_is_not_intake() {
    for blocker in ["epic", "claimed:eng", "question", "needs-human"] {
        let sources = world(
            vec![],
            board(
                vec![issue("app", 1, &["ready", blocker], "2026-12-10T00:00:00Z")],
                vec![],
                vec![],
            ),
        );
        let m = build(&sources);
        assert!(m.stations.intake.jobs.is_empty(), "{blocker}");
    }
}

#[test]
fn failed_or_blocked_needs_you_only_when_ended_today() {
    let sources = world(
        vec![
            record(
                "app",
                1,
                "failed",
                json!({"ended": "2026-12-16T19:00:00Z", "reason": "tests red"}),
            ),
            record(
                "app",
                2,
                "blocked",
                json!({"ended": "2026-12-16T20:00:00Z"}),
            ),
            record("app", 3, "failed", json!({"ended": "2026-12-16T12:59:59Z"})),
        ],
        board(vec![], vec![], vec![]),
    );
    let m = build(&sources);
    assert_eq!(refs(&m.stations.needs_you), ["app#1", "app#2"]);
    assert_eq!(
        m.stations.needs_you.jobs[0].reason.as_deref(),
        Some("tests red")
    );
    assert_eq!(
        m.stations.needs_you.jobs[1].reason.as_deref(),
        Some("blocked")
    );
    assert_eq!(m.today.failed, Some(2));
}

#[test]
fn a_blocked_job_stays_in_needs_you_after_midnight() {
    let sources = world(
        vec![
            record(
                "app",
                1,
                "blocked",
                json!({"ended": "2026-12-15T20:00:00Z", "reason": "needs a key"}),
            ),
            record(
                "app",
                2,
                "blocked",
                json!({"ended": "2026-12-01T00:00:00Z"}),
            ),
            record("app", 3, "failed", json!({"ended": "2026-12-15T20:00:00Z"})),
        ],
        board(vec![], vec![], vec![]),
    );
    let m = build(&sources);
    assert_eq!(refs(&m.stations.needs_you), ["app#1", "app#2"]);
    assert_eq!(
        m.stations.needs_you.jobs[0].reason.as_deref(),
        Some("needs a key")
    );
    assert_eq!(
        m.stations.needs_you.jobs[1].status.as_deref(),
        Some("blocked")
    );
    assert_eq!(m.today.failed, Some(0));
}

#[test]
fn a_blocked_job_leaves_needs_you_when_its_issue_closes_or_is_relabelled_ready() {
    let mut closed_board = board(
        vec![issue("app", 3, &["ready"], "2026-12-10T00:00:00Z")],
        vec![],
        vec![],
    );
    closed_board.closed = vec![closed("app", 2)];
    let m = build(&world(
        vec![
            record(
                "app",
                1,
                "blocked",
                json!({"ended": "2026-12-10T20:00:00Z"}),
            ),
            record(
                "app",
                2,
                "blocked",
                json!({"ended": "2026-12-10T20:00:00Z"}),
            ),
            record(
                "app",
                3,
                "blocked",
                json!({"ended": "2026-12-10T20:00:00Z"}),
            ),
        ],
        closed_board,
    ));
    assert_eq!(refs(&m.stations.needs_you), ["app#1"]);
    assert_eq!(refs(&m.stations.intake), ["app#3"]);
}

#[test]
fn a_blocked_job_with_github_down_is_not_placed_and_one_closed_out_of_sight_stays() {
    let mut down = world(
        vec![record(
            "app",
            1,
            "blocked",
            json!({"ended": "2026-12-01T00:00:00Z"}),
        )],
        board(vec![], vec![], vec![]),
    );
    failed_github(&mut down, "scope unavailable");
    assert!(build(&down).stations.needs_you.jobs.is_empty());

    let up = world(
        vec![record(
            "app",
            1,
            "blocked",
            json!({"ended": "2026-12-01T00:00:00Z"}),
        )],
        board(vec![], vec![], vec![]),
    );
    assert_eq!(refs(&build(&up).stations.needs_you), ["app#1"]);
}

#[test]
fn a_blocked_record_with_no_ended_time_still_needs_you() {
    let m = build(&world(
        vec![record("app", 1, "blocked", json!({"reason": "no key"}))],
        board(vec![], vec![], vec![]),
    ));
    assert_eq!(refs(&m.stations.needs_you), ["app#1"]);
}

#[test]
fn needs_human_takes_its_reason_from_the_record() {
    let sources = world(
        vec![record(
            "app",
            1,
            "failed",
            json!({"ended": "2026-12-01T00:00:00Z", "reason": "needs a key"}),
        )],
        board(
            vec![
                issue("app", 1, &["needs-human"], "2026-12-10T00:00:00Z"),
                issue("app", 2, &["needs-human"], "2026-12-11T00:00:00Z"),
            ],
            vec![],
            vec![],
        ),
    );
    let m = build(&sources);
    let reasons: Vec<_> = m
        .stations
        .needs_you
        .jobs
        .iter()
        .map(|j| j.reason.as_deref())
        .collect();
    assert_eq!(reasons, [Some("needs a key"), None]);
}

#[test]
fn a_question_record_carries_the_question_and_the_footer_gets_the_title() {
    let sources = world(
        vec![record(
            "app",
            3,
            "question",
            json!({"question": "Which button style do you want?"}),
        )],
        board(
            vec![issue("app", 3, &["question"], "2026-12-10T00:00:00Z")],
            vec![],
            vec![],
        ),
    );
    let m = build(&sources);
    let job = &m.stations.needs_you.jobs[0];
    assert_eq!(
        job.question.as_deref(),
        Some("Which button style do you want?")
    );
    assert_eq!(job.reason, None);
    let first = m.needs_you_first.unwrap();
    assert_eq!(first.title.as_deref(), Some("title 3"));
}

fn stuck_kinds(model: &Model) -> Vec<(String, &'static str, Option<String>)> {
    let engineers = model
        .stations
        .engineers
        .slots
        .iter()
        .filter_map(|s| s.job.as_ref());
    engineers
        .chain(&model.stations.review.jobs)
        .filter_map(|j| {
            j.stuck.as_ref().map(|s| {
                (
                    format!("{}#{}", j.repo.rsplit('/').next().unwrap(), j.issue),
                    s.kind,
                    s.since.clone(),
                )
            })
        })
        .collect()
}

#[test]
fn a_dead_or_overlong_run_is_stuck_and_a_young_one_is_not() {
    let sources = world(
        vec![
            record(
                "app",
                1,
                "running",
                json!({"started": "2026-12-16T20:32:00Z", "alive": false}),
            ),
            record(
                "app",
                2,
                "running",
                json!({"started": "2026-12-16T18:02:00Z", "alive": true}),
            ),
            record(
                "app",
                3,
                "running",
                json!({"started": "2026-12-16T20:41:00Z", "alive": true}),
            ),
            record("app", 4, "running", json!({"alive": false})),
        ],
        board(vec![], vec![], vec![]),
    );
    let m = build(&sources);
    assert_eq!(
        stuck_kinds(&m),
        [
            (
                "app#2".to_string(),
                "overrun",
                Some("2026-12-16T18:02:00Z".to_string())
            ),
            (
                "app#1".to_string(),
                "process_gone",
                Some("2026-12-16T20:32:00Z".to_string())
            ),
            ("app#4".to_string(), "process_gone", None),
        ]
    );
    assert_eq!(m.header.stuck, Some(3));
}

#[test]
fn the_run_limit_comes_from_the_config() {
    let mut sources = world(
        vec![record(
            "app",
            3,
            "running",
            json!({"started": "2026-12-16T20:41:00Z", "alive": true}),
        )],
        board(vec![], vec![], vec![]),
    );
    sources.config = Source::fetched(
        serde_json::from_value(json!({"owners": [OWNER], "max_run_minutes": 10})).unwrap(),
        at("2026-12-16T21:00:00Z"),
    );
    let m = build(&sources);
    assert_eq!(stuck_kinds(&m)[0].1, "overrun");
    let job = m.stations.engineers.slots[0].job.as_ref().unwrap();
    assert_eq!(job.stuck.as_ref().unwrap().limit_minutes, Some(10));
}

#[test]
fn a_failed_ci_at_review_is_stuck_since_the_record_ended() {
    let sources = world(
        vec![
            record(
                "web",
                4,
                "pr",
                json!({"pr": pr_url("web", 40), "ended": "2026-12-16T18:00:00Z"}),
            ),
            record(
                "web",
                5,
                "pr",
                json!({"pr": pr_url("web", 50), "ended": "2026-12-16T18:00:00Z"}),
            ),
        ],
        board(
            vec![],
            vec![
                open_pr("web", 40, &[], Some("FAILURE")),
                open_pr("web", 50, &["REVIEWED"], Some("SUCCESS")),
            ],
            vec![],
        ),
    );
    let m = build(&sources);
    assert_eq!(
        stuck_kinds(&m),
        [(
            "web#4".to_string(),
            "ci_failed",
            Some("2026-12-16T18:00:00Z".to_string())
        )]
    );
    assert_eq!(m.header.stuck, Some(1));
}

#[test]
fn nothing_stuck_counts_zero_and_unknown_records_count_null() {
    let healthy = world(
        vec![record(
            "app",
            3,
            "running",
            json!({"started": "2026-12-16T20:41:00Z", "alive": true}),
        )],
        board(vec![], vec![], vec![]),
    );
    assert_eq!(build(&healthy).header.stuck, Some(0));
    let mut down = world(vec![], board(vec![], vec![], vec![]));
    down.records = Source::failed("cannot read run records");
    assert_eq!(build(&down).header.stuck, None);
}

#[test]
fn merged_this_morning_east_of_utc_is_shipped_today() {
    let sources = world(
        vec![
            record("web", 1, "pr", json!({"pr": pr_url("web", 10)})),
            record("web", 2, "pr", json!({"pr": pr_url("web", 20)})),
        ],
        board(
            vec![],
            vec![],
            vec![
                merged("web", 10, "2026-12-16T20:30:00Z"),
                merged("web", 20, "2026-12-16T12:59:59Z"),
            ],
        ),
    );
    let m = build(&sources);
    assert_eq!(refs(&m.stations.shipped), ["web#1"]);
    assert_eq!(m.today.shipped, Some(1));
}

#[test]
fn local_midnight_follows_a_day_with_25_hours() {
    let sources = world(
        vec![
            record("web", 1, "pr", json!({"pr": pr_url("web", 10)})),
            record("web", 2, "pr", json!({"pr": pr_url("web", 20)})),
        ],
        board(
            vec![],
            vec![],
            vec![
                merged("web", 10, "2027-04-03T13:00:00Z"),
                merged("web", 20, "2027-04-03T12:59:59Z"),
            ],
        ),
    );
    let m = model::build(
        &sources,
        &clock("2027-04-04T12:00:00+10:00[Australia/Sydney]"),
    );
    assert_eq!(refs(&m.stations.shipped), ["web#1"]);
}

#[test]
fn local_midnight_when_the_clocks_skip_midnight() {
    let sources = world(
        vec![
            record("web", 1, "pr", json!({"pr": pr_url("web", 10)})),
            record("web", 2, "pr", json!({"pr": pr_url("web", 20)})),
        ],
        board(
            vec![],
            vec![],
            vec![
                merged("web", 10, "2026-03-08T05:00:00Z"),
                merged("web", 20, "2026-03-08T04:59:59Z"),
            ],
        ),
    );
    let m = model::build(
        &sources,
        &clock("2026-03-08T12:00:00-04:00[America/Havana]"),
    );
    assert_eq!(refs(&m.stations.shipped), ["web#1"]);
}

#[test]
fn today_counts_come_from_records_since_local_midnight() {
    let sources = world(
        vec![
            record(
                "web",
                1,
                "pr",
                json!({"pr": pr_url("web", 10), "chief_log": [
                    {"at": "2026-12-16T20:00:00Z", "outcome": "answered"},
                    {"at": "2026-12-16T12:00:00Z", "outcome": "answered"},
                    {"at": "2026-12-16T20:00:00Z", "outcome": "escalated"},
                ]}),
            ),
            record("web", 2, "failed", json!({"ended": "2026-12-16T20:00:00Z"})),
            record("web", 3, "failed", json!({"ended": "2026-12-15T20:00:00Z"})),
        ],
        board(
            vec![],
            vec![],
            vec![
                merged("web", 10, "2026-12-16T20:30:00Z"),
                merged("web", 99, "2026-12-16T21:00:00Z"),
            ],
        ),
    );
    let t = build(&sources).today;
    assert_eq!(
        (t.shipped, t.failed, t.answered),
        (Some(1), Some(1), Some(1))
    );
}

#[test]
fn jobs_are_ordered_oldest_first_then_repo_and_issue() {
    let sources = world(
        vec![
            record(
                "web",
                4,
                "failed",
                json!({"started": "2026-12-16T10:00:00Z", "ended": "2026-12-16T20:00:00Z"}),
            ),
            record(
                "app",
                9,
                "failed",
                json!({"started": "2026-12-16T09:00:00Z", "ended": "2026-12-16T20:00:00Z"}),
            ),
        ],
        board(
            vec![
                issue("web", 3, &["needs-human"], "2026-12-16T10:00:00Z"),
                issue("app", 8, &["question"], "2026-12-16T09:00:00Z"),
                issue("app", 7, &["question"], "2026-12-16T09:00:00Z"),
                issue("worker", 1, &["question"], "2026-12-01T09:00:00Z"),
            ],
            vec![],
            vec![],
        ),
    );
    let m = build(&sources);
    assert_eq!(
        refs(&m.stations.needs_you),
        ["worker#1", "app#7", "app#8", "app#9", "web#3", "web#4"]
    );
    let first = m.needs_you_first.unwrap();
    assert_eq!(first.reference, "example-owner/worker#1");
    assert_eq!(first.reason, None);
    assert_eq!(first.title.as_deref(), Some("title 1"));
}

#[test]
fn a_record_start_beats_the_issue_creation_time() {
    let sources = world(
        vec![record(
            "app",
            2,
            "question",
            json!({"started": "2026-12-01T00:00:00Z"}),
        )],
        board(
            vec![
                issue("app", 1, &["question"], "2026-12-10T00:00:00Z"),
                issue("app", 2, &["question"], "2026-12-15T00:00:00Z"),
            ],
            vec![],
            vec![],
        ),
    );
    assert_eq!(
        refs(&build(&sources).stations.needs_you),
        ["app#2", "app#1"]
    );
}

#[test]
fn out_of_scope_repos_are_not_in_the_model() {
    let mut sources = world(
        vec![record("other", 1, "running", json!({}))],
        board(
            vec![
                issue("other", 2, &["ready"], "2026-12-10T00:00:00Z"),
                issue("app", 3, &["ready"], "2026-12-10T00:00:00Z"),
            ],
            vec![],
            vec![],
        ),
    );
    let m = build(&sources);
    assert_eq!(refs(&m.stations.intake), ["app#3"]);
    assert!(engineer_refs(&m).is_empty());
    assert_eq!(m.header.engineers.busy, Some(0));
    sources.scope = Source::failed("exited 1");
    let m = build(&sources);
    assert_eq!(engineer_refs(&m), ["other#1"]);
}

#[test]
fn engineer_slots_hold_concurrency_and_the_overflow() {
    let running = |repo: &str, n| {
        record(
            repo,
            n,
            "running",
            json!({"started": "2026-12-16T20:56:00Z", "alive": true}),
        )
    };
    let mut sources = world(
        vec![
            running("app", 1),
            running("web", 2),
            running("worker", 3),
            running("app", 4),
        ],
        board(vec![], vec![], vec![]),
    );
    sources.config = Source::fetched(config(4), at("2026-12-16T21:00:00Z"));
    let m = build(&sources);
    assert_eq!(engineer_refs(&m), ["app#1", "app#4", "web#2", "worker#3"]);
    assert_eq!(m.header.engineers.busy, Some(4));
    assert_eq!(m.header.engineers.slots, Some(4));
    assert_eq!(m.stations.engineers.slots[0].elapsed_s, Some(240));

    sources.config = Source::fetched(config(2), at("2026-12-16T21:00:00Z"));
    let m = build(&sources);
    assert_eq!(m.stations.engineers.slots.len(), 4);
    assert_eq!(m.header.engineers.busy, Some(4));
    assert_eq!(m.header.engineers.slots, Some(2));
}

#[test]
fn idle_slots_and_a_dead_process_are_explicit() {
    let sources = world(
        vec![record(
            "app",
            1,
            "running",
            json!({"started": "2026-12-16T20:00:00Z", "alive": false}),
        )],
        board(vec![], vec![], vec![]),
    );
    let slots = build(&sources).stations.engineers.slots;
    assert_eq!(slots.len(), 2);
    assert_eq!(slots[0].alive, Some(false));
    assert!(slots[1].job.is_none() && slots[1].elapsed_s.is_none() && slots[1].alive.is_none());
    assert!(slots[0].step.is_none());
}

#[test]
fn colours_follow_sorted_names_and_wrap_at_six() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    let names = ["g", "b", "a", "c", "f", "e", "d"];
    sources.scope = Source::fetched(scope(&names), at("2026-12-16T21:00:00Z"));
    let repos = build(&sources).repos;
    let got: Vec<_> = repos.iter().map(|r| (r.short.as_str(), r.colour)).collect();
    assert_eq!(
        got,
        [
            ("a", 0),
            ("b", 1),
            ("c", 2),
            ("d", 3),
            ("e", 4),
            ("f", 5),
            ("g", 0)
        ]
    );
    assert_eq!(repos[0].name, "example-owner/a");
}

#[test]
fn a_busy_station_keeps_every_job() {
    let issues = (1..=9)
        .map(|n| issue("app", n, &["ready"], "2026-12-10T00:00:00Z"))
        .collect();
    let m = build(&world(vec![], board(issues, vec![], vec![])));
    assert_eq!(m.stations.intake.jobs.len(), 9);
}

#[test]
fn review_jobs_carry_ci_and_reviewed() {
    let sources = world(
        vec![
            record("web", 1, "pr", json!({"pr": pr_url("web", 10)})),
            record("web", 2, "pr", json!({"pr": pr_url("web", 20)})),
            record("web", 3, "pr", json!({"pr": pr_url("web", 30)})),
        ],
        board(
            vec![],
            vec![
                open_pr("web", 10, &["REVIEWED"], Some("SUCCESS")),
                open_pr("web", 20, &[], Some("FAILURE")),
                open_pr("web", 30, &[], None),
            ],
            vec![],
        ),
    );
    let jobs = build(&sources).stations.review.jobs;
    let got: Vec<_> = jobs.iter().map(|j| (j.ci, j.reviewed)).collect();
    assert_eq!(
        got,
        [
            ("success", Some(true)),
            ("failure", Some(false)),
            ("none", Some(false))
        ]
    );
    assert_eq!(jobs[0].pr_url.as_deref(), Some(pr_url("web", 10).as_str()));
}

#[test]
fn github_down_marks_its_stations_unknown_and_keeps_record_jobs() {
    let mut sources = world(
        vec![
            record("app", 1, "running", json!({})),
            record("app", 2, "answered", json!({})),
            record("app", 3, "handoff", json!({})),
            record(
                "web",
                4,
                "question",
                json!({"started": "2026-12-16T10:00:00Z"}),
            ),
            record("web", 5, "failed", json!({"ended": "2026-12-16T20:00:00Z"})),
            record("web", 6, "pr", json!({"pr": pr_url("web", 60)})),
        ],
        board(vec![], vec![], vec![]),
    );
    failed_github(&mut sources, "gh exited 1: rate limited");
    let m = build(&sources);
    let s = &m.stations;
    assert_eq!(engineer_refs(&m), ["app#1"]);
    assert_eq!(refs(&s.chief_answer), ["app#2"]);
    assert_eq!(refs(&s.handoff), ["app#3"]);
    assert_eq!(s.handoff.state, State::Ok);
    for station in [&s.intake, &s.dispatch, &s.review, &s.shipped, &s.needs_you] {
        assert_eq!(station.state, State::Unknown);
        assert!(station.error.as_deref().unwrap().contains("rate limited"));
    }
    assert_eq!(refs(&s.needs_you), ["web#4"]);
    assert!(s.review.jobs.is_empty() && s.shipped.jobs.is_empty());
    assert_eq!(m.needs_you_first.unwrap().reference, "example-owner/web#4");
    assert_eq!(m.today.shipped, None);
    assert_eq!(m.today.failed, None);
    assert!(!m.sources.github.ok);
    assert!(m.sources.local.ok);
    assert_eq!(m.header.github_at, None);
}

#[test]
fn github_down_with_no_certain_job_has_no_first() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    failed_github(&mut sources, "boom");
    let m = build(&sources);
    assert_eq!(m.stations.needs_you.state, State::Unknown);
    assert!(m.needs_you_first.is_none());
}

#[test]
fn a_missing_board_is_unknown_not_empty() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.boards.clear();
    let m = build(&sources);
    assert_eq!(m.stations.intake.state, State::Unknown);
    assert!(m.sources.github.error.unwrap().contains("no GitHub data"));
}

#[test]
fn one_failed_owner_leaves_the_other_placed() {
    let mut sources = world(
        vec![
            record("app", 1, "question", json!({})),
            serde_json::from_value(
                json!({"repo": "example-org/svc", "issue": 2, "status": "question"}),
            )
            .unwrap(),
        ],
        board(
            vec![issue("app", 5, &["ready"], "2026-12-10T00:00:00Z")],
            vec![],
            vec![],
        ),
    );
    sources.scope = Source::fetched(
        serde_json::from_value(json!({
            "topic": "t", "owners": [OWNER, "example-org"],
            "repos": [format!("{OWNER}/app"), "example-org/svc"],
            "truncated": false, "truncated_owners": [],
        }))
        .unwrap(),
        at("2026-12-16T21:00:00Z"),
    );
    sources
        .boards
        .insert("example-org".into(), Source::failed("gh exited 1"));
    let m = build(&sources);
    assert_eq!(refs(&m.stations.intake), ["app#5"]);
    assert_eq!(refs(&m.stations.needs_you), ["svc#2", "app#1"]);
    assert_eq!(m.stations.intake.state, State::Unknown);
    let error = m.stations.intake.error.unwrap();
    assert!(error.contains("example-org: gh exited 1") && !error.contains("example-owner"));
}

#[test]
fn only_the_failed_owners_jobs_lose_rule_three() {
    let mut sources = world(
        vec![serde_json::from_value(json!({"repo": "example-org/svc", "issue": 2, "status": "failed", "ended": "2026-12-16T20:00:00Z"})).unwrap()],
        board(vec![], vec![], vec![]),
    );
    sources.scope = Source::fetched(
        serde_json::from_value(json!({
            "topic": "t", "owners": [OWNER, "example-org"],
            "repos": [format!("{OWNER}/app"), "example-org/svc"],
            "truncated": false, "truncated_owners": [],
        }))
        .unwrap(),
        at("2026-12-16T21:00:00Z"),
    );
    sources
        .boards
        .insert("example-org".into(), Source::failed("gh exited 1"));
    let m = build(&sources);
    assert!(m.stations.needs_you.jobs.is_empty());
    assert_eq!(m.stations.needs_you.state, State::Unknown);
}

#[test]
fn a_failed_scope_makes_github_stations_unknown_and_keeps_records() {
    let mut sources = world(
        vec![record("app", 1, "running", json!({}))],
        board(
            vec![issue("app", 5, &["ready"], "2026-12-10T00:00:00Z")],
            vec![],
            vec![],
        ),
    );
    sources.scope = Source::failed("team-status exited 2");
    let m = build(&sources);
    assert_eq!(engineer_refs(&m), ["app#1"]);
    assert_eq!(m.stations.intake.state, State::Unknown);
    assert!(m.stations.intake.jobs.is_empty());
    assert!(m.repos.is_empty());
    assert!(!m.sources.scope.ok);
}

#[test]
fn failed_records_make_every_station_unknown() {
    let mut sources = world(
        vec![],
        board(
            vec![issue("app", 5, &["ready"], "2026-12-10T00:00:00Z")],
            vec![],
            vec![],
        ),
    );
    sources.records = Source::failed("team-status exited 1");
    let m = build(&sources);
    let s = &m.stations;
    for station in [
        &s.intake,
        &s.dispatch,
        &s.review,
        &s.shipped,
        &s.handoff,
        &s.chief_answer,
        &s.needs_you,
    ] {
        assert_eq!(station.state, State::Unknown);
        assert!(station.jobs.is_empty());
    }
    assert_eq!(s.engineers.state, State::Unknown);
    assert_eq!(m.header.engineers.busy, None);
    assert_eq!(
        (m.today.failed, m.today.answered, m.today.shipped),
        (None, None, None)
    );
}

#[test]
fn a_failed_config_hides_the_slot_count() {
    let mut sources = world(
        vec![record("app", 1, "running", json!({}))],
        board(vec![], vec![], vec![]),
    );
    sources.config = Source::failed("config.json: missing");
    let m = build(&sources);
    assert_eq!(m.header.engineers.slots, None);
    assert_eq!(m.stations.engineers.state, State::Unknown);
    assert_eq!(m.stations.engineers.slots.len(), 1);
    assert!(!m.sources.local.ok);
}

#[test]
fn tick_time_reason_and_failure() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    let m = build(&sources);
    assert_eq!(m.header.next_tick.as_deref(), Some("2026-12-16T21:06:00Z"));
    assert!(m.sources.schedule.ok);

    let next = |dispatch| NextTick {
        scheduler: "launchd".into(),
        dispatch,
        librarian: Tick::At(at("2026-12-17T14:00:00Z")),
        miner: Tick::Unknown("not scheduled".into()),
    };
    sources.next_tick = Source::fetched(
        next(Tick::Unknown("launchd has no next time".into())),
        at("2026-12-16T21:00:00Z"),
    );
    let m = build(&sources);
    assert_eq!(m.header.next_tick, None);
    assert_eq!(
        m.header.next_tick_reason.as_deref(),
        Some("launchd has no next time")
    );
    assert!(m.sources.schedule.ok);

    sources.next_tick = Source::failed("team-schedule could not start");
    let m = build(&sources);
    assert_eq!(m.header.next_tick, None);
    assert!(!m.sources.schedule.ok);
    assert_eq!(
        m.sources.schedule.error.as_deref(),
        Some("team-schedule could not start")
    );
}

#[test]
fn truncation_is_flagged_from_boards_and_scope() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    assert!(!build(&sources).header.truncated);

    let mut full = board(vec![], vec![], vec![]);
    full.truncated = true;
    sources.boards.insert(
        OWNER.into(),
        Source::fetched(full, at("2026-12-16T21:00:00Z")),
    );
    assert!(build(&sources).header.truncated);

    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.scope = Source::fetched(
        serde_json::from_value(json!({
            "topic": "t", "owners": [OWNER], "repos": [format!("{OWNER}/app")],
            "truncated": true, "truncated_owners": [OWNER],
        }))
        .unwrap(),
        at("2026-12-16T21:00:00Z"),
    );
    let m = build(&sources);
    assert!(m.header.truncated);
    assert_eq!(m.sources.scope.incomplete_owners, [OWNER]);
    assert_eq!(m.repos.len(), 1);
}

#[test]
fn github_at_is_the_oldest_good_owner_fetch() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.scope = Source::fetched(
        serde_json::from_value(json!({
            "topic": "t", "owners": [OWNER, "example-org"], "repos": [],
            "truncated": false, "truncated_owners": [],
        }))
        .unwrap(),
        at("2026-12-16T21:00:00Z"),
    );
    sources.boards.insert(
        "example-org".into(),
        Source::fetched(board(vec![], vec![], vec![]), at("2026-12-16T20:59:00Z")),
    );
    let m = build(&sources);
    assert_eq!(m.header.github_at.as_deref(), Some("2026-12-16T20:59:00Z"));
    assert_eq!(m.now, "2026-12-16T21:00:00Z");
}

#[test]
fn unreadable_times_and_duplicate_records_are_reported() {
    let mut sources = world(
        vec![
            record("app", 1, "failed", json!({"ended": "yesterday"})),
            record("app", 2, "running", json!({})),
            record("app", 2, "running", json!({})),
        ],
        board(vec![], vec![], vec![]),
    );
    sources.records.value.as_mut().unwrap().skipped = vec!["record 4: missing field".into()];
    let m = build(&sources);
    let warnings = &m.sources.local.warnings;
    assert!(warnings
        .iter()
        .any(|w| w.contains("bad time \"yesterday\"")));
    assert!(warnings.iter().any(|w| w.contains("more than one record")));
    assert!(warnings.iter().any(|w| w.contains("record 4")));
    assert!(m.sources.local.ok);
    assert_eq!(engineer_refs(&m), ["app#2"]);
}

#[test]
fn a_report_dated_the_host_day_is_today_whatever_utc_says() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.librarian = Source::fetched(Some("2026-12-17".into()), at("2026-12-16T21:00:00Z"));
    let m = build(&sources);
    assert!(m.stations.librarian.today);
    assert!(!m.stations.miner.today);
}

#[test]
fn reports_carry_last_and_errors() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.miner = Source::failed("unreadable");
    let m = build(&sources);
    assert_eq!(m.stations.librarian.last.as_deref(), Some("2026-12-16"));
    assert_eq!(m.stations.librarian.state, State::Ok);
    assert!(
        !m.stations.librarian.today,
        "2026-12-16 is the host's yesterday"
    );
    assert_eq!(m.stations.miner.state, State::Unknown);
    assert!(!m.sources.local.ok);
}

#[test]
fn jobs_with_no_time_sort_after_dated_jobs() {
    let sources = world(
        vec![
            record("app", 1, "question", json!({})),
            record(
                "web",
                2,
                "question",
                json!({"started": "2026-12-16T10:00:00Z"}),
            ),
        ],
        board(vec![], vec![], vec![]),
    );
    assert_eq!(
        refs(&build(&sources).stations.needs_you),
        ["web#2", "app#1"]
    );
}

#[test]
fn ci_states_map_from_the_rollup() {
    let states = [
        ("SUCCESS", "success"),
        ("FAILURE", "failure"),
        ("ERROR", "failure"),
        ("PENDING", "pending"),
        ("EXPECTED", "pending"),
        ("WEIRD", "unknown"),
    ];
    for (n, (rollup, want)) in states.into_iter().enumerate() {
        let n = n as u64 + 1;
        let sources = world(
            vec![record("web", n, "pr", json!({"pr": pr_url("web", n)}))],
            board(vec![], vec![open_pr("web", n, &[], Some(rollup))], vec![]),
        );
        assert_eq!(build(&sources).stations.review.jobs[0].ci, want, "{rollup}");
    }
}

#[test]
fn questions_is_the_records_own_counter() {
    let sources = world(
        vec![
            record("app", 1, "question", json!({"questions": 2})),
            record(
                "app",
                2,
                "question",
                json!({"chief_log": [{"at": "2026-12-16T20:00:00Z", "outcome": "escalated"}]}),
            ),
        ],
        board(vec![], vec![], vec![]),
    );
    let jobs = build(&sources).stations.needs_you.jobs;
    assert_eq!(jobs[0].questions, Some(2));
    assert_eq!(jobs[1].questions, None);
}

#[test]
fn github_is_not_ok_when_config_and_scope_both_fail() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.config = Source::failed("config.json: missing");
    sources.scope = Source::failed("exited 2");
    sources.boards.clear();
    let m = build(&sources);
    assert!(!m.sources.github.ok);
    assert!(m.sources.github.error.unwrap().contains("config"));
}

#[test]
fn failed_sources_names_each_failed_source_in_a_fixed_order() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    assert!(build(&sources).failed_sources().is_empty());
    sources.next_tick = Source::failed("no timer installed");
    failed_github(&mut sources, "HTTP 502");
    sources.records = Source::failed("cannot read run records");
    let failed = build(&sources).failed_sources();
    assert_eq!(failed.len(), 3, "{failed:?}");
    assert!(
        failed[0].starts_with("local: ") && failed[0].contains("cannot read run records"),
        "{failed:?}"
    );
    assert!(
        failed[1].starts_with("github: ") && failed[1].contains("HTTP 502"),
        "{failed:?}"
    );
    assert_eq!(failed[2], "schedule: no timer installed");
}

#[test]
fn the_last_good_github_time_survives_a_newer_error() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.boards.insert(
        OWNER.into(),
        Source {
            value: Some(board(vec![], vec![], vec![])),
            at: Some(at("2026-12-16T20:58:00Z")),
            error: Some("gh exited 1".into()),
        },
    );
    let m = build(&sources);
    assert_eq!(m.header.github_at.as_deref(), Some("2026-12-16T20:58:00Z"));
    assert_eq!(m.sources.github.at.as_deref(), Some("2026-12-16T20:58:00Z"));
    assert!(!m.sources.github.ok);
    assert_eq!(m.stations.intake.state, State::Unknown);
}

fn stale_board(good: Board) -> Source<Board> {
    Source {
        value: Some(good),
        at: Some(at("2026-12-16T20:58:00Z")),
        error: Some("gh exited 1".into()),
    }
}

fn two_job_board() -> Board {
    board(
        vec![
            issue("app", 1, &["ready"], "2026-12-10T00:00:00Z"),
            issue("web", 2, &["needs-human"], "2026-12-11T00:00:00Z"),
            issue("worker", 3, &["claimed:eng"], "2026-12-12T00:00:00Z"),
        ],
        vec![],
        vec![],
    )
}

fn stale_since(station: &Station) -> Vec<Option<&str>> {
    station
        .jobs
        .iter()
        .map(|j| j.stale_since.as_deref())
        .collect()
}

#[test]
fn last_good_intake_and_needs_you_jobs_survive_a_failed_refresh_marked_stale() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources
        .boards
        .insert(OWNER.into(), stale_board(two_job_board()));
    let m = build(&sources);
    assert_eq!(m.stations.intake.state, State::Unknown);
    assert_eq!(m.stations.needs_you.state, State::Unknown);
    assert_eq!(refs(&m.stations.intake), ["app#1"]);
    assert_eq!(refs(&m.stations.needs_you), ["web#2"]);
    assert_eq!(
        stale_since(&m.stations.intake),
        [Some("2026-12-16T20:58:00Z")]
    );
    assert_eq!(
        stale_since(&m.stations.needs_you),
        [Some("2026-12-16T20:58:00Z")]
    );
    assert!(m.stations.dispatch.jobs.is_empty());
    assert_eq!(m.stations.dispatch.state, State::Unknown);
}

#[test]
fn a_job_the_live_data_places_is_not_marked_stale() {
    let mut sources = world(
        vec![record("web", 2, "question", json!({"question": "which?"}))],
        board(vec![], vec![], vec![]),
    );
    sources
        .boards
        .insert(OWNER.into(), stale_board(two_job_board()));
    let m = build(&sources);
    assert_eq!(refs(&m.stations.needs_you), ["web#2"]);
    assert_eq!(stale_since(&m.stations.needs_you), [None]);
}

#[test]
fn a_github_that_never_answered_has_no_stale_jobs() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    failed_github(&mut sources, "HTTP 502");
    let m = build(&sources);
    assert!(m.stations.intake.jobs.is_empty());
    assert!(m.stations.needs_you.jobs.is_empty());
}

fn org_issue(number: u64, labels: &[&str]) -> BoardIssue {
    serde_json::from_value(json!({
        "number": number, "title": format!("title {number}"),
        "url": format!("https://github.com/example-org/svc/issues/{number}"),
        "createdAt": "2026-12-12T00:00:00Z",
        "repository": {"nameWithOwner": "example-org/svc"},
        "labels": {"nodes": labels.iter().map(|n| json!({"name": n})).collect::<Vec<_>>()},
    }))
    .unwrap()
}

fn two_owner_world(org: Source<Board>) -> Sources {
    let mut sources = world(
        vec![],
        board(
            vec![issue("app", 5, &["ready"], "2026-12-10T00:00:00Z")],
            vec![],
            vec![],
        ),
    );
    sources.scope = Source::fetched(
        serde_json::from_value(json!({
            "topic": "t", "owners": [OWNER, "example-org"],
            "repos": [format!("{OWNER}/app"), "example-org/svc"],
            "truncated": false, "truncated_owners": [],
        }))
        .unwrap(),
        at("2026-12-16T21:00:00Z"),
    );
    sources.boards.insert("example-org".into(), org);
    sources
}

#[test]
fn with_one_owner_down_the_live_owners_job_is_shown_once_and_not_stale() {
    let mut org = stale_board(board(vec![org_issue(9, &["ready"])], vec![], vec![]));
    org.error = Some("gh exited 1".into());
    let m = build(&two_owner_world(org));
    assert_eq!(refs(&m.stations.intake), ["app#5", "svc#9"]);
    assert_eq!(
        stale_since(&m.stations.intake),
        [None, Some("2026-12-16T20:58:00Z")]
    );
}

#[test]
fn each_stale_job_carries_its_own_owners_fetch_time() {
    let mut old = stale_board(board(vec![org_issue(9, &["ready"])], vec![], vec![]));
    old.at = Some(at("2026-12-16T20:00:00Z"));
    let mut sources = two_owner_world(old);
    sources.boards.insert(
        OWNER.into(),
        stale_board(board(
            vec![issue("app", 5, &["ready"], "2026-12-10T00:00:00Z")],
            vec![],
            vec![],
        )),
    );
    let m = build(&sources);
    assert_eq!(refs(&m.stations.intake), ["app#5", "svc#9"]);
    assert_eq!(
        stale_since(&m.stations.intake),
        [Some("2026-12-16T20:58:00Z"), Some("2026-12-16T20:00:00Z")]
    );
}

#[test]
fn a_stale_job_never_claims_a_ci_or_review_state() {
    let mut sources = world(
        vec![record("web", 2, "pr", json!({"pr": pr_url("web", 20)}))],
        board(vec![], vec![], vec![]),
    );
    sources.boards.insert(
        OWNER.into(),
        stale_board(board(
            vec![issue("web", 2, &["needs-human"], "2026-12-11T00:00:00Z")],
            vec![open_pr("web", 20, &["REVIEWED"], Some("SUCCESS"))],
            vec![],
        )),
    );
    let m = build(&sources);
    let job = &m.stations.needs_you.jobs[0];
    assert_eq!(job.stale_since.as_deref(), Some("2026-12-16T20:58:00Z"));
    assert_eq!(job.ci, "unknown");
    assert_eq!(job.reviewed, None);
}

#[test]
fn stale_jobs_survive_a_failed_scope_too() {
    let mut sources = world(vec![], two_job_board());
    sources.scope.fail("scope exited 1");
    let m = build(&sources);
    assert_eq!(m.stations.intake.state, State::Unknown);
    assert_eq!(refs(&m.stations.intake), ["app#1"]);
    assert_eq!(refs(&m.stations.needs_you), ["web#2"]);
    assert_eq!(stale_since(&m.stations.intake).len(), 1);
    assert!(stale_since(&m.stations.intake)[0].is_some());
}

#[test]
fn rules_eight_and_nine_need_record_status_pr() {
    let sources = world(
        vec![
            record(
                "web",
                1,
                "failed",
                json!({"ended": "2026-12-01T00:00:00Z", "pr": pr_url("web", 10)}),
            ),
            record(
                "web",
                2,
                "failed",
                json!({"ended": "2026-12-01T00:00:00Z", "pr": pr_url("web", 20)}),
            ),
            record("web", 3, "pr", json!({"pr": pr_url("web", 30)})),
            record("web", 4, "pr", json!({"pr": pr_url("web", 40)})),
        ],
        board(
            vec![],
            vec![open_pr("web", 10, &[], None), open_pr("web", 30, &[], None)],
            vec![
                merged("web", 20, "2026-12-16T20:30:00Z"),
                merged("web", 40, "2026-12-16T20:30:00Z"),
            ],
        ),
    );
    let m = build(&sources);
    assert_eq!(refs(&m.stations.review), ["web#3"]);
    assert_eq!(refs(&m.stations.shipped), ["web#4"]);
}

#[test]
fn dispatch_needs_an_issue_with_no_record_at_all() {
    let sources = world(
        vec![record(
            "app",
            1,
            "failed",
            json!({"ended": "2026-12-01T00:00:00Z"}),
        )],
        board(
            vec![
                issue("app", 1, &["claimed:eng"], "2026-12-10T00:00:00Z"),
                issue("app", 2, &["claimed:eng"], "2026-12-10T00:00:00Z"),
            ],
            vec![],
            vec![],
        ),
    );
    let m = build(&sources);
    assert_eq!(refs(&m.stations.dispatch), ["app#2"]);
    assert!(m.stations.needs_you.jobs.is_empty());
}

#[test]
fn a_truncated_owner_makes_every_station_unknown() {
    let mut sources = world(
        vec![
            record("app", 1, "running", json!({})),
            serde_json::from_value(
                json!({"repo": "example-org/svc", "issue": 2, "status": "running"}),
            )
            .unwrap(),
        ],
        board(
            vec![issue("app", 5, &["ready"], "2026-12-10T00:00:00Z")],
            vec![],
            vec![],
        ),
    );
    sources.scope = Source::fetched(
        serde_json::from_value(json!({
            "topic": "t", "owners": [OWNER, "example-org"], "repos": [format!("{OWNER}/app")],
            "truncated": true, "truncated_owners": ["example-org"],
        }))
        .unwrap(),
        at("2026-12-16T21:00:00Z"),
    );
    sources.boards.insert(
        "example-org".into(),
        Source::fetched(board(vec![], vec![], vec![]), at("2026-12-16T21:00:00Z")),
    );
    let m = build(&sources);
    let s = &m.stations;
    assert_eq!(engineer_refs(&m), ["app#1"]);
    assert_eq!(m.header.engineers.busy, None);
    assert_eq!(refs(&s.intake), ["app#5"]);
    for station in [
        &s.intake,
        &s.dispatch,
        &s.review,
        &s.shipped,
        &s.handoff,
        &s.chief_answer,
        &s.needs_you,
    ] {
        assert_eq!(station.state, State::Unknown);
        assert!(station.error.as_deref().unwrap().contains("example-org"));
    }
    assert_eq!(s.engineers.state, State::Unknown);
    assert!(s
        .engineers
        .error
        .as_deref()
        .unwrap()
        .contains("example-org"));
    assert_eq!(
        (m.today.shipped, m.today.failed, m.today.answered),
        (None, None, None)
    );
}

#[test]
fn repo_names_and_pr_urls_match_without_regard_to_case() {
    let mut sources = world(
        vec![serde_json::from_value(json!({
            "repo": "example-owner/App", "issue": 1, "status": "pr",
            "pr": "https://github.com/example-owner/App/pull/9",
        }))
        .unwrap()],
        board(
            vec![issue("app", 1, &["claimed:eng"], "2026-12-10T00:00:00Z")],
            vec![open_pr("app", 9, &[], Some("SUCCESS"))],
            vec![],
        ),
    );
    let m = build(&sources);
    assert!(m.stations.dispatch.jobs.is_empty());
    assert_eq!(m.stations.review.jobs.len(), 1);
    assert_eq!(m.stations.review.jobs[0].ci, "success");
    assert_eq!(m.stations.review.jobs[0].repo, "example-owner/App");
    sources.scope = Source::fetched(scope(&["App"]), at("2026-12-16T21:00:00Z"));
    assert_eq!(build(&sources).stations.review.jobs.len(), 1);
}

#[test]
fn a_failed_record_without_an_end_time_is_reported() {
    let sources = world(
        vec![record("app", 1, "failed", json!({}))],
        board(vec![], vec![], vec![]),
    );
    let m = build(&sources);
    assert!(m.stations.needs_you.jobs.is_empty());
    assert!(m
        .sources
        .local
        .warnings
        .iter()
        .any(|w| w.contains("app#1") && w.contains("no ended time")));
}

#[test]
fn reviewed_is_null_unless_the_open_pr_labels_are_known() {
    let sources = world(
        vec![
            record("web", 1, "pr", json!({"pr": pr_url("web", 10)})),
            record("web", 2, "pr", json!({"pr": pr_url("web", 20)})),
            record("web", 3, "handoff", json!({})),
        ],
        board(
            vec![],
            vec![open_pr("web", 10, &[], None)],
            vec![merged("web", 20, "2026-12-16T20:30:00Z")],
        ),
    );
    let m = build(&sources);
    assert_eq!(m.stations.review.jobs[0].reviewed, Some(false));
    assert_eq!(m.stations.shipped.jobs[0].reviewed, None);
    assert_eq!(m.stations.handoff.jobs[0].reviewed, Some(false));
}

#[test]
fn a_failed_config_keeps_the_issue_jobs_of_a_good_board_at_unknown_stations() {
    let mut sources = world(
        vec![],
        board(
            vec![
                issue("app", 5, &["ready"], "2026-12-10T00:00:00Z"),
                issue("web", 6, &["needs-human"], "2026-12-11T00:00:00Z"),
            ],
            vec![],
            vec![],
        ),
    );
    sources.config = Source::failed("config.json: missing");
    let m = build(&sources);
    assert_eq!(refs(&m.stations.intake), ["app#5"]);
    assert_eq!(m.stations.intake.state, State::Unknown);
    assert_eq!(refs(&m.stations.needs_you), ["web#6"]);
    assert_eq!(m.needs_you_first.unwrap().reference, "example-owner/web#6");
}

#[test]
fn an_empty_owner_list_with_a_failed_scope_is_not_a_good_github() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.config = Source::fetched(
        serde_json::from_value(json!({"owners": []})).unwrap(),
        at("2026-12-16T21:00:00Z"),
    );
    sources.scope = Source::failed("team-status exited 2");
    sources.boards.clear();
    let m = build(&sources);
    assert!(!m.sources.github.ok);
    assert!(m
        .sources
        .github
        .error
        .unwrap()
        .contains("nothing was queried"));
    assert_eq!(m.stations.intake.state, State::Unknown);
}

#[test]
fn an_open_pr_with_no_checks_is_none_and_an_unrecognised_state_is_unknown() {
    let sources = world(
        vec![
            record("web", 1, "pr", json!({"pr": pr_url("web", 10)})),
            record("web", 2, "pr", json!({"pr": pr_url("web", 20)})),
        ],
        board(
            vec![],
            vec![
                open_pr("web", 10, &[], None),
                open_pr("web", 20, &[], Some("STALE")),
            ],
            vec![],
        ),
    );
    let ci: Vec<_> = build(&sources)
        .stations
        .review
        .jobs
        .iter()
        .map(|j| j.ci)
        .collect();
    assert_eq!(ci, ["none", "unknown"]);
}

fn claim_refs(model: &Model) -> Vec<String> {
    model
        .up_next
        .claims
        .as_ref()
        .expect("claims known")
        .iter()
        .map(|c| {
            format!(
                "{}#{} {}",
                c.repo.rsplit('/').next().unwrap(),
                c.issue,
                c.how
            )
        })
        .collect()
}

#[test]
fn up_next_lists_resumes_oldest_end_first_then_ready_issues_oldest_created_first() {
    let mut sources = world(
        vec![
            record(
                "app",
                3,
                "handoff",
                json!({"ended": "2026-12-15T00:00:00Z"}),
            ),
            record(
                "web",
                9,
                "answered",
                json!({"ended": "2026-12-14T00:00:00Z"}),
            ),
            record("app", 1, "running", json!({"alive": true})),
        ],
        board(
            vec![
                issue("app", 3, &["claimed:eng"], "2026-12-01T00:00:00Z"),
                issue("web", 9, &["claimed:eng"], "2026-12-01T00:00:00Z"),
                issue("app", 10, &["ready"], "2026-12-12T00:00:00Z"),
                issue("app", 8, &["ready"], "2026-12-11T00:00:00Z"),
            ],
            vec![],
            vec![],
        ),
    );
    sources.config = Source::fetched(config(3), at("2026-12-16T21:00:00Z"));
    let m = build(&sources);
    assert_eq!(
        claim_refs(&m),
        ["web#9 resume", "app#3 resume", "app#8 new", "app#10 new"]
    );
    assert_eq!(m.up_next.free_slots, Some(2));
    assert_eq!(m.up_next.claims.as_ref().unwrap()[0].title, "title 9");
}

#[test]
fn up_next_breaks_equal_creation_times_by_repo_then_issue_number_as_text() {
    let sources = world(
        vec![],
        board(
            vec![
                issue("web", 2, &["ready"], "2026-12-10T00:00:00Z"),
                issue("app", 9, &["ready"], "2026-12-10T00:00:00Z"),
                issue("app", 10, &["ready"], "2026-12-10T00:00:00Z"),
            ],
            vec![],
            vec![],
        ),
    );
    assert_eq!(
        claim_refs(&build(&sources)),
        ["app#10 new", "app#9 new", "web#2 new"]
    );
}

#[test]
fn up_next_skips_ready_issues_dispatch_refuses_and_says_why() {
    let sources = world(
        vec![],
        board(
            vec![
                issue("app", 14, &["ready", "epic"], "2026-12-10T00:00:00Z"),
                issue("web", 13, &["ready", "needs-human"], "2026-12-10T00:00:00Z"),
                issue("web", 15, &["ready", "question"], "2026-12-10T00:00:00Z"),
                issue("app", 16, &["ready", "claimed:eng"], "2026-12-10T00:00:00Z"),
                issue("app", 17, &["needs-human"], "2026-12-10T00:00:00Z"),
            ],
            vec![],
            vec![],
        ),
    );
    let m = build(&sources);
    assert_eq!(claim_refs(&m), Vec::<String>::new());
    let skipped: Vec<_> = m
        .up_next
        .skipped
        .iter()
        .map(|s| (s.issue, s.reason))
        .collect();
    assert_eq!(
        skipped,
        [
            (14, "an epic"),
            (16, "already claimed"),
            (13, "needs you"),
            (15, "has a question"),
        ]
    );
}

#[test]
fn up_next_is_unknown_when_github_failed_but_keeps_the_slots_and_times() {
    let mut sources = world(
        vec![record("app", 1, "running", json!({"alive": true}))],
        board(vec![], vec![], vec![]),
    );
    failed_github(&mut sources, "HTTP 502");
    let m = build(&sources);
    assert!(m.up_next.claims.is_none());
    assert!(m.up_next.skipped.is_empty());
    assert_eq!(m.up_next.free_slots, Some(1));
    assert_eq!(
        m.up_next.librarian.at.as_deref(),
        Some("2026-12-17T14:00:00Z")
    );
}

#[test]
fn up_next_has_no_slot_count_when_the_records_failed() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.records = Source::failed("team-status exited 1");
    let m = build(&sources);
    assert_eq!(m.up_next.free_slots, None);
    assert!(m.up_next.claims.is_none());
}

#[test]
fn up_next_has_no_slot_count_when_the_config_failed_and_never_goes_below_zero() {
    let mut sources = world(
        vec![
            record("app", 1, "running", json!({"alive": true})),
            record("app", 2, "running", json!({"alive": true})),
            record("app", 3, "running", json!({"alive": true})),
        ],
        board(vec![], vec![], vec![]),
    );
    assert_eq!(build(&sources).up_next.free_slots, Some(0));
    sources.config = Source::failed("config.json: missing");
    assert_eq!(build(&sources).up_next.free_slots, None);
}

#[test]
fn up_next_carries_the_librarian_and_miner_times_or_their_reasons() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    let m = build(&sources);
    assert_eq!(
        m.up_next.librarian.at.as_deref(),
        Some("2026-12-17T14:00:00Z")
    );
    assert_eq!(m.up_next.librarian.reason, None);
    assert_eq!(m.up_next.miner.at, None);
    assert_eq!(m.up_next.miner.reason.as_deref(), Some("not scheduled"));

    sources.next_tick = Source::failed("no timer installed");
    let m = build(&sources);
    assert_eq!(m.up_next.librarian.at, None);
    assert_eq!(m.up_next.librarian.reason, None);
    assert_eq!(m.up_next.librarian.cause, Some(Cause::Schedule));
    assert_eq!(m.up_next.miner.reason, None);
    assert_eq!(m.up_next.miner.cause, Some(Cause::Schedule));
}

#[test]
fn prs_merged_today_that_no_record_names_count_as_by_hand() {
    let sources = world(
        vec![record("web", 1, "pr", json!({"pr": pr_url("web", 10)}))],
        board(
            vec![],
            vec![],
            vec![
                merged("web", 10, "2026-12-16T20:30:00Z"),
                merged("web", 20, "2026-12-16T20:40:00Z"),
                merged("app", 30, "2026-12-16T20:50:00Z"),
                merged("app", 40, "2026-12-16T12:59:59Z"),
            ],
        ),
    );
    let m = build(&sources);
    assert_eq!(m.today.shipped, Some(1));
    assert_eq!(m.today.by_hand, Some(2));
}

#[test]
fn by_hand_is_unknown_not_zero_while_github_is_down() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    failed_github(&mut sources, "gh exited 1");
    let m = build(&sources);
    assert_eq!(m.today.by_hand, None);
    assert_eq!(
        serde_json::to_value(&m).unwrap()["today"]["by_hand"],
        Value::Null
    );
}

#[test]
fn a_needs_you_job_on_a_closed_issue_says_so() {
    let mut open_board = board(vec![], vec![], vec![]);
    open_board.closed = vec![closed("app", 7)];
    let sources = world(
        vec![
            record("app", 7, "question", json!({})),
            record("app", 8, "question", json!({})),
        ],
        open_board,
    );
    let m = build(&sources);
    let flags: Vec<(u64, bool)> = m
        .stations
        .needs_you
        .jobs
        .iter()
        .map(|j| (j.issue, j.closed))
        .collect();
    assert_eq!(flags, [(7, true), (8, false)]);
    let json = serde_json::to_value(&m).unwrap();
    assert!(json["stations"]["needs_you"]["jobs"][1]
        .get("closed")
        .is_none());
}

fn causes(sources: &Sources) -> Vec<Cause> {
    build(sources).up_next.claims_unknown_because
}

#[test]
fn a_known_queue_has_no_cause() {
    let sources = world(vec![], board(vec![], vec![], vec![]));
    let m = build(&sources);
    assert!(m.up_next.claims.is_some());
    assert!(m.up_next.claims_unknown_because.is_empty());
    assert_eq!(m.header.next_tick_cause, None);
}

#[test]
fn the_queue_cause_is_the_records_when_they_failed() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.records = Source::failed("team-status exited 1");
    assert_eq!(causes(&sources), [Cause::Records]);
}

#[test]
fn the_queue_cause_is_github_when_an_owner_failed() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    failed_github(&mut sources, "HTTP 502");
    assert_eq!(causes(&sources), [Cause::Github]);
}

#[test]
fn the_queue_cause_is_the_scope_when_it_failed() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.scope = Source::failed("team-status exited 2");
    let m = build(&sources);
    assert!(m.up_next.claims_unknown_because.contains(&Cause::Scope));
    assert!(!m.up_next.claims_unknown_because.contains(&Cause::Truncated));
}

#[test]
fn the_queue_cause_is_the_config_when_it_failed() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.config = Source::failed("config.json: missing");
    assert!(causes(&sources).contains(&Cause::Config));
}

#[test]
fn the_queue_cause_is_truncation_alone_when_every_source_is_ok() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.scope = Source::fetched(
        serde_json::from_value(json!({
            "topic": "t", "owners": [OWNER], "repos": [format!("{OWNER}/app")],
            "truncated": true, "truncated_owners": [OWNER],
        }))
        .unwrap(),
        at("2026-12-16T21:00:00Z"),
    );
    sources.next_tick = Source::failed("no timer installed");
    let m = build(&sources);
    assert_eq!(m.up_next.claims_unknown_because, [Cause::Truncated]);
    assert!(m.header.truncated);
    assert!(m.sources.local.ok && m.sources.github.ok && m.sources.scope.ok);
}

#[test]
fn a_schedule_failure_is_never_a_queue_cause() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.next_tick = Source::failed("no timer installed");
    let m = build(&sources);
    assert!(m.up_next.claims.is_some());
    assert!(m.up_next.claims_unknown_because.is_empty());
}

#[test]
fn the_next_tick_cause_is_the_schedule_when_it_failed_and_none_for_a_dispatcher_reason() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.next_tick = Source::failed("no timer installed");
    assert_eq!(
        build(&sources).header.next_tick_cause,
        Some(Cause::Schedule)
    );

    sources.next_tick = Source::fetched(
        NextTick {
            scheduler: "launchd".into(),
            dispatch: Tick::Unknown("launchd has no next time".into()),
            librarian: Tick::Unknown("x".into()),
            miner: Tick::Unknown("x".into()),
        },
        at("2026-12-16T21:00:00Z"),
    );
    let m = build(&sources);
    assert_eq!(m.header.next_tick_cause, None);
    assert!(m.header.next_tick_reason.is_some());
}

#[test]
fn causes_serialize_as_snake_case_words() {
    let mut sources = world(vec![], board(vec![], vec![], vec![]));
    sources.records = Source::failed("x");
    sources.next_tick = Source::failed("y");
    let json = serde_json::to_value(build(&sources)).unwrap();
    assert_eq!(
        json["up_next"]["claims_unknown_because"],
        json!(["records"])
    );
    assert_eq!(json["header"]["next_tick_cause"], json!("schedule"));
}

#[test]
fn by_hand_is_unknown_when_a_search_hit_its_limit() {
    let mut full = board(vec![], vec![], vec![]);
    full.truncated = true;
    let m = build(&world(vec![], full));
    assert!(m.header.truncated);
    assert_eq!(m.today.by_hand, None);
}
