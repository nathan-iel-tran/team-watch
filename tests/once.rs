#![cfg(unix)]

use crate::common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use common::fake;
use serde_json::{json, Value};

const NOW: &str = "2026-12-16T21:00:00Z";

struct Fixture {
    bin: tempfile::TempDir,
    config: tempfile::TempDir,
    state: tempfile::TempDir,
}

fn labels(names: &[&str]) -> Value {
    json!({"nodes": names.iter().map(|n| json!({"name": n})).collect::<Vec<_>>()})
}

fn issue(repo: &str, number: u64, names: &[&str], created: &str) -> Value {
    json!({"number": number, "title": format!("issue {number}"), "createdAt": created,
        "url": format!("https://github.com/{repo}/issues/{number}"),
        "repository": {"nameWithOwner": repo}, "labels": labels(names)})
}

fn answer(issues: Vec<Value>, open_prs: Vec<Value>, merged: Vec<Value>) -> String {
    json!({"data": {"issues": {"nodes": issues}, "open_prs": {"nodes": open_prs}, "merged": {"nodes": merged}, "closed": {"nodes": []}}}).to_string()
}

fn owner_answer() -> String {
    let open = json!({"number": 40, "title": "Open PR 40", "createdAt": "2026-12-15T00:00:00Z", "url": "https://github.com/example-owner/web/pull/40", "isDraft": false, "mergeable": "MERGEABLE",
        "repository": {"nameWithOwner": "example-owner/web"}, "labels": labels(&["REVIEWED"]),
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "PENDING"}}}]}});
    let merged = json!({"number": 50, "url": "https://github.com/example-owner/web/pull/50",
        "mergedAt": "2026-12-16T20:30:00Z", "repository": {"nameWithOwner": "example-owner/web"}});
    answer(
        vec![
            issue("example-owner/app", 10, &["ready"], "2026-12-10T00:00:00Z"),
            issue(
                "example-owner/app",
                11,
                &["claimed:eng"],
                "2026-12-11T00:00:00Z",
            ),
            issue(
                "example-owner/web",
                13,
                &["needs-human"],
                "2026-12-12T00:00:00Z",
            ),
            issue(
                "example-owner/worker",
                14,
                &["ready", "epic"],
                "2026-12-13T00:00:00Z",
            ),
        ],
        vec![open],
        vec![merged],
    )
}

fn org_answer() -> String {
    answer(
        vec![issue(
            "example-org/svc",
            1,
            &["ready"],
            "2026-12-09T00:00:00Z",
        )],
        vec![],
        vec![],
    )
}

fn records() -> String {
    let rec = |repo: &str, issue: u64, status: &str, extra: Value| {
        let mut row = json!({"repo": repo, "issue": issue, "status": status, "runs": 1});
        row.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        row
    };
    json!([
        rec(
            "example-owner/app",
            1,
            "running",
            json!({"started": "2026-12-16T20:56:00Z", "alive": true})
        ),
        rec(
            "example-owner/app",
            2,
            "answered",
            json!({"chief_log": [{"at": "2026-12-16T19:00:00Z", "outcome": "answered"}]})
        ),
        rec(
            "example-owner/app",
            3,
            "handoff",
            json!({"started": "2026-12-15T00:00:00Z", "questions": 2})
        ),
        rec(
            "example-owner/web",
            4,
            "pr",
            json!({"pr": "https://github.com/example-owner/web/pull/40"})
        ),
        rec(
            "example-owner/web",
            5,
            "pr",
            json!({"pr": "https://github.com/example-owner/web/pull/50"})
        ),
        rec(
            "example-owner/web",
            6,
            "failed",
            json!({"ended": "2026-12-16T20:00:00Z", "reason": "tests red"})
        ),
        rec(
            "example-owner/app",
            7,
            "question",
            json!({"started": "2026-12-15T00:00:00Z", "questions": 2})
        ),
        rec(
            "example-owner/worker",
            8,
            "failed",
            json!({"ended": "2026-12-10T00:00:00Z"})
        ),
    ])
    .to_string()
}

impl Fixture {
    fn new() -> Self {
        let f = Self {
            bin: tempfile::tempdir().unwrap(),
            config: tempfile::tempdir().unwrap(),
            state: tempfile::tempdir().unwrap(),
        };
        let data = |name: &str, text: &str| fs::write(f.bin.path().join(name), text).unwrap();
        data("records.json", &records());
        data(
            "scope.json",
            &json!({"topic": "example-topic", "owners": ["example-owner", "example-org"],
                "repos": ["example-owner/app", "example-owner/web", "example-owner/worker", "example-org/svc"],
                "truncated": false, "truncated_owners": []})
            .to_string(),
        );
        data(
            "next.json",
            r#"{"scheduler":"cron","dispatch":"2026-12-16T21:06:00Z","librarian":"2026-12-17T14:00:00Z","miner":null,"unknown":{"miner":"not scheduled"}}"#,
        );
        data("owner.json", &owner_answer());
        data("org.json", &org_answer());
        let dir = f.bin.path().display();
        fake(
            f.bin.path(),
            "team-status",
            &format!("case \"$1\" in --json) cat {dir}/records.json;; --scope-json) cat {dir}/scope.json;; esac"),
        );
        fake(
            f.bin.path(),
            "team-schedule",
            &format!("cat {dir}/next.json"),
        );
        fake(
            f.bin.path(),
            "gh",
            &format!("echo \"$*\" >> {dir}/gh.log\ncase \"$*\" in *repo:example-org/*) cat {dir}/org.json;; *) cat {dir}/owner.json;; esac"),
        );
        fs::write(
            f.config.path().join("config.json"),
            r#"{"owners":["example-owner","example-org"],"concurrency":2,"dispatch_every_minutes":10}"#,
        )
        .unwrap();
        fs::create_dir(f.state.path().join("librarian")).unwrap();
        fs::write(f.state.path().join("librarian/2026-12-16.json"), "{}").unwrap();
        f
    }

    fn replace(&self, name: &str, body: &str) {
        fake(self.bin.path(), name, body);
    }

    fn gh_log(&self) -> Vec<String> {
        fs::read_to_string(self.bin.path().join("gh.log"))
            .map(|t| t.lines().map(String::from).collect())
            .unwrap_or_default()
    }

    fn run(&self, now: &str) -> Output {
        self.run_in(now, "Australia/Sydney")
    }

    fn run_in(&self, now: &str, zone: &str) -> Output {
        self.command(zone)
            .env("TEAM_WATCH_NOW", now)
            .output()
            .unwrap()
    }

    fn command(&self, zone: &str) -> Command {
        let path = std::env::join_paths(
            std::iter::once(self.bin.path().to_path_buf())
                .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
        )
        .unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_team-watch"));
        command
            .arg("--once")
            .env("PATH", path)
            .env("TEAM_CONFIG_DIR", self.config.path())
            .env("TEAM_STATE_DIR", self.state.path())
            .env_remove("TEAM_WATCH_NOW")
            .env("TZ", zone);
        command
    }
}

fn tree(root: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let text = fs::read_to_string(&path).unwrap();
                out.push((path.strip_prefix(root).unwrap().to_path_buf(), text));
            }
        }
    }
    out.sort();
    out
}

fn model(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not the model ({e}): {}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

#[test]
fn healthy_sources_print_the_model_and_exit_zero() {
    let f = Fixture::new();
    let output = f.run(NOW);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    insta::assert_json_snapshot!("healthy", model(&output));
}

#[test]
fn a_string_dispatch_every_minutes_is_ignored() {
    let f = Fixture::new();
    fs::write(
        f.config.path().join("config.json"),
        r#"{"owners":["example-owner","example-org"],"concurrency":2,"dispatch_every_minutes":"10"}"#,
    )
    .unwrap();
    let output = f.run(NOW);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn one_gh_call_per_owner_and_nothing_written() {
    let f = Fixture::new();
    let before = (tree(f.config.path()), tree(f.state.path()));
    assert_eq!(f.run(NOW).status.code(), Some(0));
    let log = f.gh_log();
    assert_eq!(log.len(), 2, "{log:?}");
    assert!(log.iter().all(|l| l.starts_with("api graphql ")), "{log:?}");
    assert_eq!(before, (tree(f.config.path()), tree(f.state.path())));
}

#[test]
fn github_down_prints_unknowns_and_exits_one() {
    let f = Fixture::new();
    f.replace("gh", "echo 'HTTP 502' >&2\nexit 1");
    let output = f.run(NOW);
    assert_eq!(output.status.code(), Some(1));
    insta::assert_json_snapshot!("github_down", model(&output));
}

#[test]
fn one_owner_down_leaves_the_other_placed() {
    let f = Fixture::new();
    let dir = f.bin.path().display();
    f.replace(
        "gh",
        &format!("case \"$*\" in *repo:example-org/*) echo 'HTTP 502' >&2; exit 1;; *) cat {dir}/owner.json;; esac"),
    );
    let output = f.run(NOW);
    assert_eq!(output.status.code(), Some(1));
    insta::assert_json_snapshot!("one_owner_down", model(&output));
}

#[test]
fn only_the_schedule_failing_still_prints_everything_and_exits_one() {
    let f = Fixture::new();
    f.replace("team-schedule", "echo 'no timer installed' >&2\nexit 1");
    let output = f.run(NOW);
    assert_eq!(output.status.code(), Some(1));
    let m = model(&output);
    assert_eq!(m["header"]["next_tick"], Value::Null);
    assert_eq!(m["sources"]["schedule"]["ok"], json!(false));
    assert_eq!(m["sources"]["github"]["ok"], json!(true));
    assert_eq!(m["stations"]["intake"]["jobs"].as_array().unwrap().len(), 2);
}

#[test]
fn the_host_zone_decides_today() {
    let f = Fixture::new();
    let sydney = model(&f.run(NOW));
    assert_eq!(
        sydney["stations"]["shipped"]["jobs"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(sydney["today"]["shipped"], json!(1));
    let moscow = model(&f.run_in(NOW, "Europe/Moscow"));
    assert_eq!(
        moscow["stations"]["shipped"]["jobs"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(moscow["today"]["shipped"], json!(0));
}

#[test]
fn a_miner_ledger_beside_the_dated_record_does_not_hide_today() {
    let f = Fixture::new();
    fs::create_dir(f.state.path().join("miner")).unwrap();
    fs::write(f.state.path().join("miner/2026-12-17.json"), "{}").unwrap();
    fs::write(f.state.path().join("miner/ledger.json"), "{}").unwrap();
    let miner = &model(&f.run(NOW))["stations"]["miner"];
    assert_eq!(miner["last"], json!("2026-12-17"));
    assert_eq!(miner["today"], json!(true));
}

#[test]
fn a_failed_local_source_alone_exits_one() {
    let f = Fixture::new();
    f.replace(
        "team-status",
        &format!(
            "case \"$1\" in --scope-json) cat {}/scope.json;; *) echo 'cannot read records' >&2; exit 2;; esac",
            f.bin.path().display()
        ),
    );
    let output = f.run(NOW);
    assert_eq!(output.status.code(), Some(1));
    let m = model(&output);
    assert_eq!(m["sources"]["local"]["ok"], json!(false));
    for other in ["github", "schedule"] {
        assert_eq!(m["sources"][other]["ok"], json!(true), "{other}");
    }
}

#[test]
fn a_failed_scope_alone_exits_one() {
    let f = Fixture::new();
    f.replace(
        "team-status",
        &format!(
            "case \"$1\" in --json) cat {}/records.json;; *) echo 'search failed' >&2; exit 1;; esac",
            f.bin.path().display()
        ),
    );
    let output = f.run(NOW);
    assert_eq!(output.status.code(), Some(1));
    let m = model(&output);
    assert_eq!(m["sources"]["scope"]["ok"], json!(false));
    assert_eq!(m["sources"]["local"]["ok"], json!(true));
    assert_eq!(m["sources"]["schedule"]["ok"], json!(true));
}

#[test]
fn an_unknown_host_zone_exits_two_without_a_model() {
    let f = Fixture::new();
    let output = f.run_in(NOW, "Not/A_Zone");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("time zone"));
}

#[test]
fn a_closed_stdout_is_an_error_not_a_panic() {
    let f = Fixture::new();
    let mut child = f
        .command("Australia/Sydney")
        .env("TEAM_WATCH_NOW", NOW)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(stderr.contains("stdout"), "{stderr}");
}

#[test]
fn the_model_clock_is_read_after_the_collectors_finish() {
    let f = Fixture::new();
    let dir = f.bin.path().display();
    f.replace(
        "team-schedule",
        &format!(
            "perl -MTime::HiRes=time -e 'printf \"%d\\n\", time * 1e6' > {dir}/finished\ncat {dir}/next.json"
        ),
    );
    let output = f.command("Australia/Sydney").output().unwrap();
    let model = model(&output);
    let now: jiff::Timestamp = model["now"].as_str().unwrap().parse().unwrap();
    let finished: i128 = fs::read_to_string(f.bin.path().join("finished"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(
        now.as_microsecond() as i128 >= finished,
        "model clock {now} is before the last collector finished at {finished} us: {}",
        model["sources"]["schedule"]
    );
}

#[test]
fn an_unreadable_clock_exits_two_without_a_model() {
    let f = Fixture::new();
    let output = f.run("yesterday");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("TEAM_WATCH_NOW"));
}

fn sprites_of(output: &Output) -> Value {
    model(output)["sprites"].clone()
}

fn set_sprites_path(f: &Fixture, path: &str) {
    let config = json!({"owners": ["example-owner", "example-org"], "concurrency": 2,
        "sprites": {"path": path}});
    fs::write(f.config.path().join("config.json"), config.to_string()).unwrap();
}

fn snapshot_run(f: &Fixture) -> (Output, String) {
    let file = f.state.path().join("out.html");
    let path = std::env::join_paths(
        std::iter::once(f.bin.path().to_path_buf())
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_team-watch"))
        .arg("--snapshot")
        .arg(&file)
        .env("PATH", path)
        .env("TEAM_CONFIG_DIR", f.config.path())
        .env("TEAM_STATE_DIR", f.state.path())
        .env("TEAM_WATCH_NOW", NOW)
        .env("TZ", "Australia/Sydney")
        .output()
        .unwrap();
    (output, fs::read_to_string(&file).unwrap_or_default())
}

#[test]
fn the_model_carries_the_default_sheet_when_sprites_path_is_unset() {
    let f = Fixture::new();
    let sprites = sprites_of(&f.run(NOW));
    assert_eq!(sprites["source"], "default");
    assert_eq!(sprites["error"], Value::Null);
    assert_eq!(sprites["cols"], 10);
    assert_eq!(sprites["frames"]["eng"]["working"], 4);
    assert_eq!(sprites["fallback"], Value::Null);
    let url = sprites["sheet"].as_str().unwrap();
    assert!(
        url.starts_with("/sprites/") && url.ends_with(".png"),
        "{url}"
    );
}

#[test]
fn sprites_path_in_the_config_replaces_the_default() {
    let f = Fixture::new();
    let art = f.config.path().join("art");
    fs::create_dir(&art).unwrap();
    fs::write(
        art.join("sheet.png"),
        include_bytes!("../assets/sprites/sheet.png"),
    )
    .unwrap();
    fs::write(
        art.join("frames.json"),
        include_str!("../assets/sprites/frames.json"),
    )
    .unwrap();
    set_sprites_path(&f, "art");
    let output = f.run(NOW);
    assert_eq!(output.status.code(), Some(0));
    let sprites = sprites_of(&output);
    assert_eq!(sprites["source"], "custom");
    assert_eq!(sprites["fallback"]["sheet"], "/sprites/default.png");
    assert_eq!(sprites["fallback"]["cols"], 10);
}

#[test]
fn a_bad_sprites_path_keeps_the_default_and_says_why_without_failing_a_source() {
    let f = Fixture::new();
    set_sprites_path(&f, "missing-dir");
    let output = f.run(NOW);
    assert_eq!(output.status.code(), Some(0));
    let sprites = sprites_of(&output);
    assert_eq!(sprites["source"], "default");
    let error = sprites["error"].as_str().unwrap();
    assert!(
        error.contains("missing-dir") && error.contains("sheet.png"),
        "{error}"
    );
}

#[test]
fn a_snapshot_inlines_the_sheet_as_a_data_uri() {
    let f = Fixture::new();
    let (output, html) = snapshot_run(&f);
    assert_eq!(output.status.code(), Some(0));
    assert!(html.contains("data:image/png;base64,"));
    assert!(
        !html.contains("/sprites/"),
        "no URL the snapshot CSP would block"
    );
    let sheet = team_watch::sprites::Sheet::default_sheet().data_uri();
    assert!(html.contains(&sheet));
}

#[test]
fn a_custom_snapshot_inlines_the_fallback_sheet_too() {
    let f = Fixture::new();
    let art = f.config.path().join("art");
    fs::create_dir(&art).unwrap();
    fs::write(
        art.join("sheet.png"),
        include_bytes!("../assets/sprites/sheet.png"),
    )
    .unwrap();
    fs::write(
        art.join("frames.json"),
        include_str!("../assets/sprites/frames.json"),
    )
    .unwrap();
    set_sprites_path(&f, "art");
    let (_, html) = snapshot_run(&f);
    assert!(
        !html.contains("/sprites/"),
        "no URL the snapshot CSP would block"
    );
    assert_eq!(html.matches("data:image/png;base64,").count(), 2);
}

#[test]
fn a_snapshot_with_a_bad_sprites_path_still_exits_zero_and_names_the_reason() {
    let f = Fixture::new();
    set_sprites_path(&f, "missing-dir");
    let (output, html) = snapshot_run(&f);
    assert_eq!(output.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("sprites: sprites.path \"missing-dir\"")
    );
    assert!(html.contains("data:image/png;base64,"));
}

fn set_raw_sprites(f: &Fixture, sprites: Value) {
    let config =
        json!({"owners": ["example-owner", "example-org"], "concurrency": 2, "sprites": sprites});
    fs::write(f.config.path().join("config.json"), config.to_string()).unwrap();
}

#[test]
fn a_sprites_setting_of_the_wrong_type_is_shown_and_fails_no_source() {
    for (bad, reason) in [
        (json!("~/art"), "sprites: want an object"),
        (json!(["art"]), "sprites: want an object"),
        (json!(7), "sprites: want an object"),
        (json!({"path": 5}), "sprites.path: want a string"),
        (json!({"path": ["a"]}), "sprites.path: want a string"),
    ] {
        let f = Fixture::new();
        set_raw_sprites(&f, bad.clone());
        let output = f.run(NOW);
        assert_eq!(output.status.code(), Some(0), "{bad}");
        let m = model(&output);
        assert_eq!(m["sources"]["local"]["ok"], true, "{bad}");
        assert_eq!(m["header"]["engineers"]["slots"], 2, "{bad}");
        assert_eq!(m["sprites"]["source"], "default", "{bad}");
        let error = m["sprites"]["error"].as_str().unwrap_or_default();
        assert!(error.contains(reason), "{bad}: {error}");
    }
}

#[test]
fn a_null_or_empty_sprites_setting_is_the_default_without_an_error() {
    for value in [Value::Null, json!({}), json!({"path": null})] {
        let f = Fixture::new();
        set_raw_sprites(&f, value.clone());
        let output = f.run(NOW);
        assert_eq!(output.status.code(), Some(0), "{value}");
        let sprites = sprites_of(&output);
        assert_eq!(sprites["source"], "default", "{value}");
        assert_eq!(sprites["error"], Value::Null, "{value}");
    }
}
