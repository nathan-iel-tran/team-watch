#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn scan(dirs: &[&Path]) -> (bool, String) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/public-safety-scan.sh");
    let out = Command::new("bash")
        .arg(script)
        .args(dirs)
        .output()
        .expect("run scan script");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

fn sample_dir(name: &str, file: &str, body: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(file), body).unwrap();
    dir
}

#[test]
fn example_names_pass() {
    let dir = sample_dir(
        "safe",
        "a.json",
        r#"{"repo": "example-owner/app", "url": "https://github.com/example-org/app/issues/1", "ref": "example-owner/app#257"}"#,
    );
    let (ok, out) = scan(&[&dir]);
    assert!(ok, "{out}");
}

#[test]
fn real_looking_repo_field_fails() {
    let dir = sample_dir(
        "bad-field",
        "a.json",
        r#"{"nameWithOwner": "acme-corp/widgets"}"#,
    );
    let (ok, out) = scan(&[&dir]);
    assert!(!ok);
    assert!(out.contains("a.json"), "{out}");
}

#[test]
fn real_looking_url_fails() {
    let dir = sample_dir(
        "bad-url",
        "a.html",
        "<a href=\"https://github.com/acme-corp/widgets/pull/3\">x</a>",
    );
    assert!(!scan(&[&dir]).0);
}

#[test]
fn real_looking_ref_fails() {
    let dir = sample_dir("bad-ref", "a.md", "see acme-corp/widgets#301");
    assert!(!scan(&[&dir]).0);
}

#[test]
fn search_qualifier_fails() {
    let dir = sample_dir("bad-user", "q.txt", "user:acme-corp is:issue");
    assert!(!scan(&[&dir]).0);
}

#[test]
fn design_refs_are_clean() {
    let refs = Path::new(env!("CARGO_MANIFEST_DIR")).join("design/refs");
    let (ok, out) = scan(&[&refs]);
    assert!(ok, "{out}");
}
