use std::fs;
use std::path::Path;
use std::process::Command;

#[path = "../build.rs"]
#[allow(
    dead_code,
    reason = "the build script's main is not called from a test"
)]
mod build_script;

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "user.name=example-owner",
            "-c",
            "user.email=owner@example.com",
        ])
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn repository() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q"]);
    fs::create_dir(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/lib.rs"), "fn a() {}\n").unwrap();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-q", "-m", "first"]);
    dir
}

fn head(dir: &Path) -> String {
    let out = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(dir)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

#[test]
fn watched_git_paths_all_exist_after_refs_are_packed() {
    let dir = repository();
    git(dir.path(), &["pack-refs", "--all", "--prune"]);
    let paths = build_script::git_paths_to_watch(dir.path());
    assert!(paths.iter().any(|p| p.ends_with("packed-refs")));
    for path in &paths {
        assert!(path.exists(), "{} is watched but missing", path.display());
    }
}

#[test]
fn a_loose_branch_ref_is_watched() {
    let dir = repository();
    let paths = build_script::git_paths_to_watch(dir.path());
    assert!(paths
        .iter()
        .any(|p| p.starts_with(dir.path().join(".git/refs/heads"))));
}

#[test]
fn describing_a_checkout_leaves_the_index_untouched() {
    let dir = repository();
    let index = dir.path().join(".git/index");
    let before = fs::metadata(&index).unwrap().modified().unwrap();
    fs::write(dir.path().join("src/lib.rs"), "fn a() {}\n").unwrap();
    build_script::build_string(dir.path());
    assert_eq!(fs::metadata(&index).unwrap().modified().unwrap(), before);
}

#[test]
fn a_clean_checkout_is_its_short_hash() {
    let dir = repository();
    let (build, warning) = build_script::build_string(dir.path());
    assert_eq!(build, head(dir.path()));
    assert_eq!(warning, None);
}

#[test]
fn an_edited_tracked_input_is_dirty() {
    let dir = repository();
    fs::write(dir.path().join("src/lib.rs"), "fn b() {}\n").unwrap();
    let (build, _) = build_script::build_string(dir.path());
    assert_eq!(build, format!("{}-dirty", head(dir.path())));
}

#[test]
fn a_new_untracked_input_is_dirty() {
    let dir = repository();
    fs::write(dir.path().join("src/new.rs"), "fn c() {}\n").unwrap();
    let (build, _) = build_script::build_string(dir.path());
    assert_eq!(build, format!("{}-dirty", head(dir.path())));
}

#[test]
fn a_file_that_is_not_a_build_input_does_not_make_it_dirty() {
    let dir = repository();
    fs::write(dir.path().join("notes.md"), "x\n").unwrap();
    let (build, _) = build_script::build_string(dir.path());
    assert_eq!(build, head(dir.path()));
}

#[test]
fn a_directory_outside_any_repository_says_there_is_no_checkout() {
    let dir = tempfile::tempdir().unwrap();
    let (build, warning) = build_script::build_string(dir.path());
    assert_eq!(build, build_script::NO_CHECKOUT);
    assert_eq!(warning, None);
}

#[test]
fn a_subdirectory_of_a_repository_is_not_its_checkout() {
    let dir = repository();
    let (build, _) = build_script::build_string(&dir.path().join("src"));
    assert_eq!(build, build_script::NO_CHECKOUT);
}

#[test]
fn a_repository_git_cannot_describe_is_reported_not_called_absent() {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q"]);
    let (build, warning) = build_script::build_string(dir.path());
    assert_eq!(build, build_script::GIT_FAILED);
    assert!(warning.unwrap().contains("rev-parse"));
}
