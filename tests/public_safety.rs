#![cfg(unix)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn corp() -> String {
    ["acme", "corp"].join("-")
}

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/public-safety-scan.sh")
}

fn result(out: std::process::Output) -> (bool, String) {
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

fn scan(dirs: &[&Path]) -> (bool, String) {
    result(
        Command::new("bash")
            .arg(script())
            .args(dirs)
            .output()
            .expect("run scan script"),
    )
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .expect("run git");
    assert!(status.success(), "git {args:?}");
}

fn scan_repo(name: &str, files: &[(&str, &str)]) -> (bool, String) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q"]);
    for (path, body) in files {
        let full = dir.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, body).unwrap();
    }
    git(&dir, &["add", "-A"]);
    result(
        Command::new("bash")
            .arg(script())
            .current_dir(&dir)
            .output()
            .expect("run scan script"),
    )
}

fn sample_dir(name: &str, file: &str, body: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(file), body).unwrap();
    dir
}

fn assert_flagged(name: &str, file: &str, body: &str) {
    let dir = sample_dir(name, file, body);
    let (ok, out) = scan(&[&dir]);
    assert!(!ok, "{name} should be flagged");
    assert!(out.contains(file), "{out}");
}

fn assert_clean(name: &str, file: &str, body: &str) {
    let dir = sample_dir(name, file, body);
    let (ok, out) = scan(&[&dir]);
    assert!(ok, "{name}: {out}");
}

#[test]
fn example_names_pass() {
    assert_clean(
        "safe",
        "a.json",
        r#"{"repo": "example-owner/app", "url": "https://github.com/example-org/app/issues/1", "ref": "example-owner/app#257", "owners": ["example-owner", "example-org"], "repos": [{"name": "example-owner/app", "short": "app"}], "list": ["example-org/api"]}"#,
    );
}

#[test]
fn real_looking_repo_field_fails() {
    let c = corp();
    assert_flagged(
        "bad-field",
        "a.json",
        &format!(r#"{{"nameWithOwner": "{c}/widgets"}}"#),
    );
}

#[test]
fn real_looking_url_fails() {
    let c = corp();
    assert_flagged(
        "bad-url",
        "a.html",
        &format!("<a href=\"https://github.com/{c}/widgets/pull/3\">x</a>"),
    );
}

#[test]
fn real_looking_ref_fails() {
    let c = corp();
    assert_flagged("bad-ref", "a.md", &format!("see {c}/widgets#301"));
}

#[test]
fn search_qualifier_fails() {
    let c = corp();
    assert_flagged("bad-user", "q.txt", &format!("user:{c} is:issue"));
}

#[test]
fn owner_array_fails() {
    let c = corp();
    assert_flagged("bad-owners", "a.json", &format!(r#"{{"owners": ["{c}"]}}"#));
}

#[test]
fn owner_array_with_one_bad_entry_fails() {
    let c = corp();
    assert_flagged(
        "bad-owners-mixed",
        "a.json",
        &format!(r#"{{"owners": ["example-owner", "{c}"]}}"#),
    );
}

#[test]
fn owner_scalar_fails() {
    let c = corp();
    assert_flagged("bad-owner", "a.json", &format!(r#"{{"owner": "{c}"}}"#));
}

#[test]
fn bare_slug_array_fails() {
    let c = corp();
    assert_flagged(
        "bad-slug-array",
        "a.json",
        &format!(r#"{{"scope": ["{c}/widgets"]}}"#),
    );
}

#[test]
fn name_key_slug_fails() {
    let c = corp();
    assert_flagged(
        "bad-name",
        "a.json",
        &format!(r#"{{"repos": [{{"name": "{c}/widgets"}}]}}"#),
    );
}

#[test]
fn repos_list_slug_fails() {
    let c = corp();
    assert_flagged(
        "bad-repos",
        "a.json",
        &format!(r#"{{"repos": ["{c}/widgets"]}}"#),
    );
}

#[test]
fn plain_names_and_paths_pass() {
    assert_clean(
        "plain-names",
        "a.json",
        r#"{"name": "team-watch", "short": "app", "path": "tests/fixtures/a.json"}"#,
    );
}

#[test]
fn missing_scan_root_fails() {
    let missing = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-such-root");
    let (ok, out) = scan(&[&missing]);
    assert!(!ok);
    assert!(out.contains("does not exist"), "{out}");
}

#[test]
fn tracked_file_in_new_location_is_scanned() {
    let c = corp();
    let (ok, out) = scan_repo(
        "git-new-location",
        &[("data/extra/x.json", &format!(r#"{{"owners": ["{c}"]}}"#))],
    );
    assert!(!ok);
    assert!(out.contains("data/extra/x.json"), "{out}");
}

#[test]
fn nested_snapshot_dir_under_src_is_scanned() {
    let c = corp();
    let (ok, out) = scan_repo(
        "git-src-snapshots",
        &[(
            "src/web/snapshots/a.snap",
            &format!(r#"{{"repo": "{c}/widgets"}}"#),
        )],
    );
    assert!(!ok);
    assert!(out.contains("src/web/snapshots/a.snap"), "{out}");
}

#[test]
fn src_code_is_not_scanned() {
    let (ok, out) = scan_repo(
        "git-src-code",
        &[(
            "src/lib.rs",
            "use std::path::Path;\nconst P: &str = \"std/path\";\nconst U: &str = \"https://github.com/{c}/x\";\n",
        )],
    );
    assert!(ok, "{out}");
}

#[test]
fn image_bytes_are_not_scanned_as_text() {
    let c = corp();
    let (ok, out) = scan_repo(
        "git-png",
        &[("docs/screenshots/a.png", &format!(r#""{c}/widgets""#))],
    );
    assert!(ok, "{out}");
}

#[test]
fn repo_design_refs_and_tracked_files_are_clean() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = Command::new("bash")
        .arg(script())
        .current_dir(root)
        .output()
        .expect("run scan script");
    let (ok, out) = result(out);
    assert!(ok, "{out}");
}

#[test]
fn bare_slug_in_a_js_fixture_fails() {
    let c = corp();
    assert_flagged(
        "bad-mjs-slug",
        "fixtures.mjs",
        &format!(r#"export const repo = "{c}/widgets";"#),
    );
}

#[test]
fn mime_types_and_paths_in_js_are_not_slugs() {
    assert_clean(
        "mime-mjs",
        "types.mjs",
        r#"export const t = ["text/html", "application/json", "../..", "Australia/Sydney"];"#,
    );
}

#[test]
fn quote_styles_of_mime_types_and_paths_in_js_are_not_slugs() {
    assert_clean(
        "mime-quotes-mjs",
        "types.mjs",
        "export const t = ['text/html', `application/json`, './app.js', `../x`, 'Australia/Sydney'];",
    );
}

#[test]
fn unquoted_owners_key_in_a_js_fixture_fails() {
    let c = corp();
    assert_flagged(
        "bad-mjs-owners",
        "fixtures.mjs",
        &format!(r#"const scope = {{ owners: ["{c}"] }};"#),
    );
}

#[test]
fn unquoted_owners_key_with_one_bad_entry_in_a_js_fixture_fails() {
    let c = corp();
    assert_flagged(
        "bad-mjs-owners-mixed",
        "fixtures.mjs",
        &format!(r#"const scope = {{ owners: ["{c}", "example-org"] }};"#),
    );
}

#[test]
fn single_quoted_owners_in_a_js_fixture_fail() {
    let c = corp();
    assert_flagged(
        "bad-mjs-owners-single",
        "fixtures.mjs",
        &format!("const scope = {{ owners: ['example-owner', '{c}'] }};"),
    );
}

#[test]
fn unquoted_owner_key_in_a_js_fixture_fails() {
    let c = corp();
    assert_flagged(
        "bad-mjs-owner",
        "fixtures.mjs",
        &format!("const o = {{ owner: '{c}' }};"),
    );
}

#[test]
fn unquoted_repo_key_in_a_js_fixture_fails() {
    let c = corp();
    assert_flagged(
        "bad-mjs-repo",
        "fixtures.mjs",
        &format!(r#"const r = {{ nameWithOwner: "{c}" }};"#),
    );
}

#[test]
fn truncated_owners_values_are_checked() {
    let c = corp();
    assert_flagged(
        "bad-truncated-owners",
        "a.json",
        &format!(r#"{{"truncated_owners": ["{c}"]}}"#),
    );
}

#[test]
fn incomplete_owners_values_are_checked_in_a_js_fixture() {
    let c = corp();
    assert_flagged(
        "bad-incomplete-owners",
        "fixtures.mjs",
        &format!("const scope = {{ incomplete_owners: ['example-owner', '{c}'] }};"),
    );
}

#[test]
fn example_names_in_the_truncation_lists_pass() {
    assert_clean(
        "safe-truncation",
        "fixtures.mjs",
        r#"const scope = { truncated_owners: ["example-owner"], incomplete_owners: ['example-org'] };
const none = { truncated_owners: [], incomplete_owners: [] };
"#,
    );
}

#[test]
fn single_quoted_slug_in_a_js_fixture_fails() {
    let c = corp();
    assert_flagged(
        "bad-mjs-single",
        "fixtures.mjs",
        &format!("export const repo = '{c}/widgets';"),
    );
}

#[test]
fn backtick_slug_in_a_js_fixture_fails() {
    let c = corp();
    assert_flagged(
        "bad-mjs-backtick",
        "fixtures.mjs",
        &format!("export const repo = `{c}/widgets`;"),
    );
}

#[test]
fn backtick_slug_in_a_page_fails() {
    let c = corp();
    assert_flagged(
        "bad-html-backtick",
        "page.html",
        &format!("<script>const r = `{c}/widgets`;</script>"),
    );
}

#[test]
fn example_names_in_js_fixtures_pass() {
    assert_clean(
        "safe-mjs",
        "fixtures.mjs",
        r#"const scope = { owners: ["example-owner", 'example-org'], owner: `example-owner`, repos: ['example-owner/app'] };
const r = { nameWithOwner: "example-org/svc", repo: 'example-owner/web', name: `example-owner/worker` };
const a = 'example-owner/app'; const b = `example-org/api`; const c = "example-org/x";
const t = { name: 'team-watch', login: undefined, owners: owners, repo };
"#,
    );
}

#[test]
fn backtick_paths_and_protocols_in_markdown_are_not_slugs() {
    assert_clean(
        "md-paths",
        "notes.md",
        "see `assets/index.html`, `design/refs`, `scripts/public-safety-scan.sh`, `.github/workflows` and `HTTP/1.0`\n",
    );
}

#[test]
fn backtick_slug_in_markdown_fails() {
    let c = corp();
    assert_flagged(
        "bad-md-backtick",
        "notes.md",
        &format!("see `{c}/widgets` for details\n"),
    );
}

#[test]
fn every_file_of_a_scan_is_reported_on_its_own_in_file_order() {
    let c = corp();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("many-files");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.md"), format!("see `{c}/one`\n")).unwrap();
    fs::write(dir.join("b.md"), "see `example-owner/two`\n").unwrap();
    fs::write(dir.join("c.json"), format!(r#"{{"owner": "{c}"}}"#)).unwrap();
    fs::write(
        dir.join("d.rs"),
        format!("let u = \"https://github.com/{c}/x\";\n"),
    )
    .unwrap();
    let (ok, out) = scan(&[&dir]);
    assert!(!ok, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    let a = dir.join("a.md").display().to_string();
    let c_json = dir.join("c.json").display().to_string();
    let d = dir.join("d.rs").display().to_string();
    assert_eq!(
        lines,
        [
            format!("public-safety: {a}:1:`{c}/one` (owner/repo string)"),
            format!("public-safety: {c_json}:1:{c} (owner field)"),
            format!("public-safety: {d}:1:github.com/{c} (github url owner)"),
        ],
        "{out}"
    );
}

#[test]
fn a_tracked_file_named_dash_fails_the_scan() {
    let c = corp();
    let (ok, out) = scan_repo("dash-name", &[("-", &format!("\"{c}/widgets\"\n"))]);
    assert!(!ok, "{out}");
    assert!(out.contains("public-safety: - (grep reads"), "{out}");
}

fn scan_with_grep(name: &str, grep_body: &str) -> (bool, String) {
    let dir = sample_dir(name, "notes.md", "see `example-owner/app`\n");
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    common::fake(&bin, "grep", grep_body);
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    result(
        Command::new("bash")
            .arg(script())
            .arg(dir.join("notes.md").parent().unwrap())
            .env("PATH", path)
            .output()
            .expect("run scan script"),
    )
}

#[test]
fn a_grep_that_errors_fails_the_scan() {
    let (ok, out) = scan_with_grep("grep-error", "exit 2");
    assert!(!ok, "{out}");
    assert!(out.contains("public-safety: grep exited 2"), "{out}");
}

#[test]
fn grep_output_without_a_scanned_file_fails_the_scan() {
    let (ok, out) = scan_with_grep("grep-stray", "echo 'Binary file x matches'");
    assert!(!ok, "{out}");
    assert!(
        out.contains("public-safety: unexpected grep output: Binary file x matches"),
        "{out}"
    );
}

#[test]
fn findings_collected_before_a_grep_error_are_still_printed() {
    let c = corp();
    let dir = sample_dir(
        "grep-error-late",
        "a.json",
        &format!(r#"{{"owner": "{c}"}}"#),
    );
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let real = String::from_utf8(Command::new("which").arg("grep").output().unwrap().stdout)
        .unwrap()
        .trim()
        .to_string();
    common::fake(
        &bin,
        "grep",
        &format!("case \"$*\" in *'(user|org|repo)'*) exit 2 ;; esac\nexec {real} \"$@\""),
    );
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let (ok, out) = result(
        Command::new("bash")
            .arg(script())
            .arg(&dir)
            .env("PATH", path)
            .output()
            .expect("run scan script"),
    );
    assert!(!ok, "{out}");
    let json = dir.join("a.json").display().to_string();
    assert_eq!(
        out.lines().collect::<Vec<_>>(),
        [
            format!("public-safety: {json}:1:{c} (owner field)"),
            "public-safety: grep exited 2 on pattern (user|org|repo):[A-Za-z0-9_.-]+".to_string(),
        ],
        "{out}"
    );
}

#[test]
fn a_file_name_with_a_space_is_scanned_and_reported() {
    let c = corp();
    let dir = sample_dir(
        "space-name",
        "my notes.json",
        &format!(r#"{{"owner": "{c}"}}"#),
    );
    let (ok, out) = scan(&[&dir]);
    assert!(!ok, "{out}");
    assert!(out.contains("my notes.json:1:"), "{out}");
}

#[test]
fn a_tracked_file_name_with_a_space_is_scanned() {
    let c = corp();
    let (ok, out) = scan_repo(
        "git-space-name",
        &[("docs/my notes.md", &format!("see `{c}/widgets`\n"))],
    );
    assert!(!ok, "{out}");
    assert!(out.contains("docs/my notes.md"), "{out}");
}

#[test]
fn font_files_are_not_scanned_as_text() {
    let c = corp();
    let (ok, out) = scan_repo(
        "git-woff2",
        &[("assets/font.woff2", &format!(r#""{c}/widgets""#))],
    );
    assert!(ok, "{out}");
}

#[test]
fn a_tracked_file_with_a_non_ascii_name_is_scanned() {
    let c = corp();
    let (ok, out) = scan_repo(
        "git-non-ascii-name",
        &[("docs/caf\u{e9}.md", &format!("see `{c}/widgets`\n"))],
    );
    assert!(!ok, "{out}");
    assert!(out.contains("docs/caf\u{e9}.md"), "{out}");
}

#[test]
fn a_tracked_file_with_a_quote_in_its_name_is_scanned() {
    let c = corp();
    let (ok, out) = scan_repo(
        "git-quote-name",
        &[("docs/say \"hi\".md", &format!("see `{c}/widgets`\n"))],
    );
    assert!(!ok, "{out}");
    assert!(out.contains("docs/say \"hi\".md"), "{out}");
}

fn scan_repo_with_links(name: &str, make: impl FnOnce(&Path)) -> (bool, String) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("docs")).unwrap();
    git(&dir, &["init", "-q"]);
    make(&dir);
    git(&dir, &["add", "-A"]);
    result(
        Command::new("bash")
            .arg(script())
            .current_dir(&dir)
            .output()
            .expect("run scan script"),
    )
}

#[test]
fn a_tracked_dangling_symlink_fails_the_scan() {
    let c = corp();
    let (ok, out) = scan_repo_with_links("git-dangling-link", |dir| {
        std::os::unix::fs::symlink(format!("../{c}/widgets"), dir.join("docs/link")).unwrap();
    });
    assert!(!ok, "{out}");
    assert!(
        out.contains("docs/link (tracked but not a regular file"),
        "{out}"
    );
}

#[test]
fn a_tracked_symlink_to_a_real_file_fails_the_scan() {
    let (ok, out) = scan_repo_with_links("git-file-link", |dir| {
        fs::write(dir.join("docs/real.md"), "nothing\n").unwrap();
        std::os::unix::fs::symlink("real.md", dir.join("docs/link.md")).unwrap();
    });
    assert!(!ok, "{out}");
    assert!(
        out.contains("docs/link.md (tracked but not a regular file"),
        "{out}"
    );
}

#[test]
fn a_tracked_file_deleted_from_the_work_tree_fails_the_scan() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("git-deleted");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("docs")).unwrap();
    git(&dir, &["init", "-q"]);
    fs::write(dir.join("docs/gone.md"), "nothing\n").unwrap();
    git(&dir, &["add", "-A"]);
    fs::remove_file(dir.join("docs/gone.md")).unwrap();
    let (ok, out) = result(
        Command::new("bash")
            .arg(script())
            .current_dir(&dir)
            .output()
            .expect("run scan script"),
    );
    assert!(!ok, "{out}");
    assert!(
        out.contains("docs/gone.md (tracked but not a regular file"),
        "{out}"
    );
}

#[test]
fn a_git_that_cannot_list_files_fails_the_scan() {
    let dir = sample_dir("git-ls-fails", "notes.md", "see `example-owner/app`\n");
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    common::fake(
        &bin,
        "git",
        "case \"$1\" in rev-parse) echo \"$PWD\" ;; *) echo 'fatal: broken index' >&2; exit 128 ;; esac",
    );
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let (ok, out) = result(
        Command::new("bash")
            .arg(script())
            .current_dir(&dir)
            .env("PATH", path)
            .output()
            .expect("run scan script"),
    );
    assert!(!ok, "{out}");
    assert!(
        out.contains("public-safety: git ls-files exited 128"),
        "{out}"
    );
}

#[test]
fn a_file_name_with_a_colon_fails_the_scan() {
    let dir = sample_dir("colon-name", "a:b.md", "nothing to see\n");
    let (ok, out) = scan(&[&dir]);
    assert!(!ok, "{out}");
    assert!(
        out.contains("a:b.md (a file name with a colon cannot be scanned)"),
        "{out}"
    );
}
