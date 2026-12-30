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

fn commit_edit(dir: &Path) {
    let file = dir.join("src/lib.rs");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, format!("{text}fn next() {{}}\n")).unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", "next"]);
}

fn snapshot(path: &Path) -> String {
    if path.is_dir() {
        let mut entries: Vec<String> = fs::read_dir(path)
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap().path();
                format!("{}={}", entry.display(), snapshot(&entry))
            })
            .collect();
        entries.sort();
        return entries.join("\n");
    }
    match fs::read(path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(_) => "<missing>".to_owned(),
    }
}

fn watch_states(paths: &[std::path::PathBuf]) -> Vec<String> {
    paths.iter().map(|path| snapshot(path)).collect()
}

fn assert_commit_changes_watch(dir: &Path, commit: impl FnOnce()) {
    let paths: Vec<_> = build_script::git_paths_to_watch(dir)
        .into_iter()
        .filter(|path| path.file_name().unwrap() != "index")
        .collect();
    let before = watch_states(&paths);
    commit();
    assert_ne!(
        watch_states(&paths),
        before,
        "a commit left every watched path as it was: {paths:?}"
    );
}

#[test]
fn the_index_is_not_watched() {
    let dir = repository();
    for path in build_script::git_paths_to_watch(dir.path()) {
        assert_ne!(path.file_name().unwrap(), "index", "{}", path.display());
    }
}

#[test]
fn a_commit_in_a_reftable_repository_changes_the_watch() {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "--ref-format=reftable"]);
    fs::create_dir(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/lib.rs"), "fn a() {}\n").unwrap();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-q", "-m", "first"]);
    assert_commit_changes_watch(dir.path(), || commit_edit(dir.path()));
    git(dir.path(), &["branch", "other"]);
    assert_commit_changes_watch(dir.path(), || {
        git(dir.path(), &["checkout", "-q", "other"]);
    });
}

#[test]
fn a_commit_on_a_loose_branch_ref_changes_the_watch() {
    let dir = repository();
    assert_commit_changes_watch(dir.path(), || commit_edit(dir.path()));
}

#[test]
fn a_commit_after_refs_are_packed_changes_the_watch() {
    let dir = repository();
    git(dir.path(), &["pack-refs", "--all", "--prune"]);
    assert_commit_changes_watch(dir.path(), || commit_edit(dir.path()));
}

#[test]
fn a_commit_on_a_packed_nested_branch_changes_the_watch() {
    let dir = repository();
    git(dir.path(), &["checkout", "-q", "-b", "topic/deep/one"]);
    git(dir.path(), &["pack-refs", "--all", "--prune"]);
    assert_commit_changes_watch(dir.path(), || commit_edit(dir.path()));
}

#[test]
fn a_commit_after_a_packed_nested_branch_dir_is_pruned_changes_the_watch() {
    let dir = repository();
    git(dir.path(), &["checkout", "-q", "-b", "topic/deep/one"]);
    commit_edit(dir.path());
    git(dir.path(), &["pack-refs", "--all", "--prune"]);
    assert_commit_changes_watch(dir.path(), || commit_edit(dir.path()));
}

#[test]
fn the_first_commit_of_an_unborn_branch_changes_the_watch() {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q"]);
    fs::create_dir(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/lib.rs"), "fn a() {}\n").unwrap();
    git(dir.path(), &["add", "."]);
    assert_commit_changes_watch(dir.path(), || {
        git(dir.path(), &["commit", "-q", "-m", "first"]);
    });
}

#[test]
fn a_branch_switch_changes_the_watch() {
    let dir = repository();
    git(dir.path(), &["branch", "other"]);
    assert_commit_changes_watch(dir.path(), || {
        git(dir.path(), &["checkout", "-q", "other"]);
    });
}

#[test]
fn a_detached_head_commit_changes_the_watch() {
    let dir = repository();
    git(dir.path(), &["checkout", "-q", "--detach"]);
    assert_commit_changes_watch(dir.path(), || commit_edit(dir.path()));
}

#[test]
fn a_reset_and_an_amend_change_the_watch() {
    let dir = repository();
    commit_edit(dir.path());
    assert_commit_changes_watch(dir.path(), || {
        git(dir.path(), &["commit", "-q", "--amend", "-m", "again"]);
    });
    assert_commit_changes_watch(dir.path(), || {
        git(dir.path(), &["reset", "-q", "--soft", "HEAD~1"]);
    });
}

fn linked_worktree(dir: &Path) -> tempfile::TempDir {
    let linked = tempfile::tempdir().unwrap();
    git(
        dir,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "linked",
            linked.path().join("wt").to_str().unwrap(),
        ],
    );
    linked
}

#[test]
fn a_commit_in_a_linked_worktree_changes_its_watch() {
    let dir = repository();
    let linked = linked_worktree(dir.path());
    let wt = linked.path().join("wt");
    assert_commit_changes_watch(&wt, || commit_edit(&wt));
}

#[test]
fn a_commit_in_a_linked_worktree_after_refs_are_packed_changes_its_watch() {
    let dir = repository();
    let linked = linked_worktree(dir.path());
    let wt = linked.path().join("wt");
    git(dir.path(), &["pack-refs", "--all", "--prune"]);
    assert_commit_changes_watch(&wt, || commit_edit(&wt));
    for path in build_script::git_paths_to_watch(&wt) {
        assert!(path.exists(), "{}", path.display());
    }
}

#[test]
fn a_commit_in_a_linked_reftable_worktree_changes_its_watch() {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "--ref-format=reftable"]);
    fs::create_dir(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/lib.rs"), "fn a() {}\n").unwrap();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-q", "-m", "first"]);
    let linked = linked_worktree(dir.path());
    let wt = linked.path().join("wt");
    let paths = build_script::git_paths_to_watch(&wt);
    let common = fs::canonicalize(dir.path().join(".git/reftable")).unwrap();
    assert!(
        paths
            .iter()
            .any(|p| fs::canonicalize(p).is_ok_and(|p| p == common)),
        "{common:?} not in {paths:?}"
    );
    assert_commit_changes_watch(&wt, || commit_edit(&wt));
}

#[test]
fn a_detached_commit_in_a_linked_worktree_changes_its_watch() {
    let dir = repository();
    let linked = linked_worktree(dir.path());
    let wt = linked.path().join("wt");
    git(&wt, &["checkout", "-q", "--detach"]);
    assert_commit_changes_watch(&wt, || commit_edit(&wt));
}

#[test]
fn every_watched_path_exists_after_a_commit_on_a_packed_ref() {
    let dir = repository();
    git(dir.path(), &["pack-refs", "--all", "--prune"]);
    commit_edit(dir.path());
    for path in build_script::git_paths_to_watch(dir.path()) {
        assert!(path.exists(), "{}", path.display());
    }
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
