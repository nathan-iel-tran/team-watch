#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("ci/public-safety-scan.sh")
}

fn scan(path: &Path) -> std::process::Output {
    Command::new("bash")
        .arg(script())
        .arg(path)
        .output()
        .expect("run scan script")
}

fn sample(name: &str, content: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("safety-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("sample.json"), content).unwrap();
    dir
}

#[test]
fn example_names_pass() {
    let dir = sample(
        "good",
        r#"{"nameWithOwner": "example-owner/app", "ref": "example-org/worker#301", "url": "https://github.com/example-owner/app/issues/1"}"#,
    );
    let out = scan(&dir);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn real_looking_owner_in_url_fails() {
    let dir = sample(
        "url",
        r#"{"url": "https://github.com/someone-real/app/pull/2"}"#,
    );
    let out = scan(&dir);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("someone-real"));
}

#[test]
fn real_looking_name_with_owner_fails() {
    let dir = sample("nwo", r#"{"nameWithOwner": "someone-real/secret-repo"}"#);
    assert!(!scan(&dir).status.success());
}

#[test]
fn real_looking_issue_ref_fails() {
    let dir = sample("ref", "needs you: someone-real/worker#301 tests red");
    assert!(!scan(&dir).status.success());
}

#[test]
fn missing_path_is_skipped() {
    let out = scan(Path::new("/nonexistent/team-watch-scan"));
    assert!(out.status.success());
}

#[test]
fn repo_design_refs_are_clean() {
    let refs = Path::new(env!("CARGO_MANIFEST_DIR")).join("design/refs");
    let out = scan(&refs);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
