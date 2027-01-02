#![cfg(unix)]

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use team_watch::sources::{self, Dirs};

fn resolve(vars: &[(&str, &str)]) -> Result<Dirs, String> {
    let map: HashMap<&str, &str> = vars.iter().copied().collect();
    Dirs::resolve(|name| map.get(name).map(OsString::from)).map_err(|e| e.to_string())
}

fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

struct Restore(Vec<PathBuf>);

impl Drop for Restore {
    fn drop(&mut self) {
        for path in &self.0 {
            if let Err(e) = fs::set_permissions(path, fs::Permissions::from_mode(0o755)) {
                eprintln!("could not restore {}: {e}", path.display());
            }
        }
    }
}

#[test]
fn explicit_team_dirs_win() {
    let dirs = resolve(&[
        ("TEAM_CONFIG_DIR", "/c"),
        ("TEAM_STATE_DIR", "/s"),
        ("XDG_CONFIG_HOME", "/x"),
        ("HOME", "/h"),
    ])
    .unwrap();
    assert_eq!((dirs.config, dirs.state), ("/c".into(), "/s".into()));
}

#[test]
fn xdg_then_home_fallbacks() {
    let xdg = resolve(&[("XDG_CONFIG_HOME", "/x/c"), ("XDG_STATE_HOME", "/x/s")]).unwrap();
    assert_eq!(xdg.config, Path::new("/x/c/do-no-work/team"));
    assert_eq!(xdg.state, Path::new("/x/s/do-no-work/team"));
    let home = resolve(&[("HOME", "/h")]).unwrap();
    assert_eq!(home.config, Path::new("/h/.config/do-no-work/team"));
    assert_eq!(home.state, Path::new("/h/.local/state/do-no-work/team"));
}

#[test]
fn empty_variables_count_as_unset() {
    let vars = [
        ("TEAM_CONFIG_DIR", ""),
        ("XDG_CONFIG_HOME", ""),
        ("TEAM_STATE_DIR", ""),
        ("HOME", "/h"),
    ];
    let dirs = resolve(&vars).unwrap();
    assert_eq!(dirs.config, Path::new("/h/.config/do-no-work/team"));
    assert_eq!(dirs.state, Path::new("/h/.local/state/do-no-work/team"));
}

#[test]
fn no_home_and_no_override_is_an_error() {
    let err = resolve(&[("TEAM_CONFIG_DIR", "/c")]).unwrap_err();
    assert!(
        err.contains("TEAM_STATE_DIR") && err.contains("HOME"),
        "{err}"
    );
    assert!(resolve(&[("HOME", "")]).is_err());
}

fn dirs_with_config(root: &Path, text: &str) -> Dirs {
    let dirs = Dirs {
        config: root.join("config"),
        state: root.join("state"),
    };
    fs::create_dir_all(&dirs.config).unwrap();
    fs::create_dir_all(&dirs.state).unwrap();
    fs::write(dirs.config.join("config.json"), text).unwrap();
    dirs
}

#[test]
fn config_reads_three_keys_with_defaults() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_with_config(root.path(), r#"{"owners":["example-owner"],"secret":"x"}"#);
    let cfg = sources::config(&dirs).unwrap();
    assert_eq!(
        (cfg.owners, cfg.concurrency, cfg.max_run_minutes),
        (vec!["example-owner".to_string()], 1, 90)
    );
}

#[test]
fn config_ignores_dispatch_every_minutes_whatever_its_value() {
    let root = tempfile::tempdir().unwrap();
    for value in [r#""10""#, "10", "null", "[1]"] {
        let text = format!(r#"{{"owners":["example-owner"],"dispatch_every_minutes":{value}}}"#);
        let dirs = dirs_with_config(root.path(), &text);
        assert!(sources::config(&dirs).is_ok(), "{value}");
    }
}

#[test]
fn a_badly_typed_used_key_still_names_the_file() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_with_config(root.path(), r#"{"owners":[],"concurrency":"2"}"#);
    let error = sources::config(&dirs).unwrap_err().to_string();
    assert!(error.contains("config.json"), "{error}");
}

#[test]
fn config_reads_max_run_minutes_and_refuses_zero() {
    let root = tempfile::tempdir().unwrap();
    let set = dirs_with_config(root.path(), r#"{"owners":[],"max_run_minutes":45}"#);
    assert_eq!(sources::config(&set).unwrap().max_run_minutes, 45);
    let zero = dirs_with_config(root.path(), r#"{"owners":[],"max_run_minutes":0}"#);
    let error = sources::config(&zero).unwrap_err().to_string();
    assert!(error.contains("max_run_minutes"), "{error}");
}

#[test]
fn an_absurd_concurrency_is_a_source_error() {
    let root = tempfile::tempdir().unwrap();
    let big = dirs_with_config(root.path(), r#"{"owners":[],"concurrency":4000000000}"#);
    let error = sources::config(&big).unwrap_err().to_string();
    assert!(
        error.contains("concurrency") && error.contains("64"),
        "{error}"
    );
    let top = dirs_with_config(root.path(), r#"{"owners":[],"concurrency":64}"#);
    assert_eq!(sources::config(&top).unwrap().concurrency, 64);
}

#[test]
fn missing_or_malformed_config_is_a_source_error() {
    let root = tempfile::tempdir().unwrap();
    let dirs = Dirs {
        config: root.path().join("none"),
        state: root.path().into(),
    };
    assert!(sources::config(&dirs)
        .unwrap_err()
        .to_string()
        .contains("config.json"));
    let bad = dirs_with_config(root.path(), "{");
    assert!(sources::config(&bad)
        .unwrap_err()
        .to_string()
        .contains("config.json"));
}

#[test]
fn last_report_picks_the_newest_name_and_ignores_other_files() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_with_config(root.path(), "{}");
    fs::create_dir_all(dirs.state.join("librarian")).unwrap();
    for name in [
        "2026-12-20.json",
        "2026-12-22.json",
        "2026-12-21.json",
        "2026-12-25.tmp",
    ] {
        fs::write(dirs.state.join("librarian").join(name), "{}").unwrap();
    }
    assert_eq!(
        sources::last_report(&dirs, "librarian").unwrap().as_deref(),
        Some("2026-12-22")
    );
    assert_eq!(sources::last_report(&dirs, "miner").unwrap(), None);
}

#[test]
fn last_report_ignores_json_entries_that_are_not_dated_records() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_with_config(root.path(), "{}");
    fs::create_dir_all(dirs.state.join("miner")).unwrap();
    fs::create_dir_all(dirs.state.join("librarian")).unwrap();
    for name in ["2026-12-26.json", "2026-12-27.json", "ledger.json"] {
        fs::write(dirs.state.join("miner").join(name), "{}").unwrap();
    }
    for name in ["ledger.json", "2026-12-2.json", "2026-12-27x.json"] {
        fs::write(dirs.state.join("librarian").join(name), "{}").unwrap();
    }
    assert_eq!(
        sources::last_report(&dirs, "miner").unwrap().as_deref(),
        Some("2026-12-27")
    );
    assert_eq!(sources::last_report(&dirs, "librarian").unwrap(), None);
}

#[test]
fn last_report_unreadable_dir_is_an_error() {
    if is_root() {
        eprintln!("skipped: root ignores file permissions, so the test would prove nothing");
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_with_config(root.path(), "{}");
    let reports = dirs.state.join("miner");
    fs::create_dir_all(&reports).unwrap();
    let _restore = Restore(vec![reports.clone()]);
    chmod(&reports, 0o000);
    let err = sources::last_report(&dirs, "miner")
        .unwrap_err()
        .to_string();
    assert!(err.contains("miner"), "{err}");
}

#[test]
fn config_and_state_are_opened_read_only() {
    if is_root() {
        eprintln!("skipped: root ignores file permissions, so the test would prove nothing");
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_with_config(root.path(), r#"{"owners":["example-owner"]}"#);
    let reports = dirs.state.join("librarian");
    fs::create_dir_all(&reports).unwrap();
    fs::write(reports.join("2026-12-22.json"), "{}").unwrap();
    let guarded = vec![dirs.config.clone(), reports.clone(), dirs.state.clone()];
    let _restore = Restore(guarded.clone());
    chmod(&dirs.config.join("config.json"), 0o444);
    guarded.iter().for_each(|dir| chmod(dir, 0o555));
    assert_eq!(sources::config(&dirs).unwrap().owners, ["example-owner"]);
    assert!(sources::last_report(&dirs, "librarian").unwrap().is_some());
    assert_eq!(fs::read_dir(&reports).unwrap().count(), 1);
    assert_eq!(
        fs::read_to_string(dirs.config.join("config.json")).unwrap(),
        r#"{"owners":["example-owner"]}"#
    );
}
