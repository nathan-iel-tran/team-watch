use std::fs;
use std::path::Path;

struct Job {
    name: String,
    has_timeout: bool,
}

fn code(line: &str) -> &str {
    line.split(" #").next().unwrap_or(line).trim_end()
}

fn jobs(workflow: &str) -> Result<Vec<Job>, String> {
    let mut jobs: Vec<Job> = Vec::new();
    let mut in_jobs = false;
    let mut job_indent: Option<usize> = None;
    let mut key_indent: Option<usize> = None;
    for line in workflow.lines() {
        let text = line.trim_start();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let indent = line.len() - text.len();
        if indent == 0 {
            in_jobs = code(line) == "jobs:";
            job_indent = None;
            continue;
        }
        if !in_jobs {
            continue;
        }
        let header_indent = *job_indent.get_or_insert(indent);
        if indent == header_indent {
            let name = code(line).trim_start().strip_suffix(':').unwrap_or("");
            let valid = !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            if !valid {
                return Err(format!("not a job header: {line:?}"));
            }
            jobs.push(Job {
                name: name.to_string(),
                has_timeout: false,
            });
            key_indent = None;
        } else if indent == *key_indent.get_or_insert(indent)
            && text.starts_with("timeout-minutes:")
        {
            if let Some(job) = jobs.last_mut() {
                job.has_timeout = true;
            }
        }
    }
    Ok(jobs)
}

fn without_a_timeout(workflow: &str) -> Vec<String> {
    jobs(workflow)
        .unwrap()
        .into_iter()
        .filter(|job| !job.has_timeout)
        .map(|job| job.name)
        .collect()
}

#[test]
fn a_job_without_timeout_minutes_is_found() {
    let workflow = "name: ci\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: true\n  fast:\n    runs-on: ubuntu-latest\n    timeout-minutes: 3\n    steps:\n      - run: true\n  last:\n    runs-on: ubuntu-latest\n";
    assert_eq!(without_a_timeout(workflow), ["test", "last"]);
}

#[test]
fn a_timeout_inside_a_step_does_not_count() {
    let workflow = "jobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: true\n        timeout-minutes: 3\n";
    assert_eq!(without_a_timeout(workflow), ["test"]);
}

#[test]
fn comments_and_other_indentation_do_not_hide_a_job() {
    let workflow = "jobs: # all jobs\n    # a note\n    lint: # fast\n        runs-on: ubuntu-latest\n    test:\n        runs-on: ubuntu-latest\n        timeout-minutes: 3 # ok\n";
    assert_eq!(without_a_timeout(workflow), ["lint"]);
}

#[test]
fn a_job_written_in_any_other_shape_is_an_error() {
    let workflow = "jobs:\n  lint: {runs-on: ubuntu-latest}\n";
    assert!(jobs(workflow).is_err());
}

#[test]
fn every_job_in_every_workflow_has_timeout_minutes() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows");
    let mut seen = 0;
    let mut missing = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        let found = jobs(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(!found.is_empty(), "{}: no jobs found", path.display());
        seen += found.len();
        for job in found.iter().filter(|job| !job.has_timeout) {
            missing.push(format!("{}: {}", path.display(), job.name));
        }
    }
    assert!(seen > 0, "no workflow found in {}", dir.display());
    assert!(missing.is_empty(), "no timeout-minutes: {missing:#?}");
}

fn toolchain_lines(lines: &[&str]) -> Vec<usize> {
    let installers = ["rust-toolchain", "rustup", "actions-rs/toolchain"];
    (0..lines.len())
        .filter(|&i| installers.iter().any(|name| lines[i].contains(name)))
        .collect()
}

#[test]
fn a_toolchain_install_in_any_form_is_found() {
    let found = |line: &str| toolchain_lines(&[line]).len();
    assert_eq!(found("      - uses: dtolnay/rust-toolchain@stable"), 1);
    assert_eq!(found("      - uses: \"dtolnay/rust-toolchain@1.101.0\""), 1);
    assert_eq!(found("      - uses: actions-rs/toolchain@v1"), 1);
    assert_eq!(found("      - run: rustup update stable"), 1);
    assert_eq!(found("      - run: cargo build --locked"), 0);
}

#[test]
fn only_the_ubuntu_test_leg_installs_the_latest_stable_rust() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/ci.yml");
    let text = fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.lines().map(code).collect();
    let uses = toolchain_lines(&lines);
    assert_eq!(uses.len(), 1, "one toolchain step, in the test job");
    let step = uses[0];
    assert_eq!(
        lines[step].trim(),
        "- uses: dtolnay/rust-toolchain@stable",
        "the toolchain step is the latest stable"
    );
    let job = lines[..step]
        .iter()
        .rev()
        .find(|line| line.starts_with("  ") && !line.starts_with("   ") && line.ends_with(':'))
        .map(|line| line.trim());
    assert_eq!(job, Some("test:"));
    assert_eq!(
        lines[step + 1].trim(),
        "if: matrix.os == 'ubuntu-latest'",
        "the toolchain step is guarded to the ubuntu leg"
    );
    let top_env: Vec<&str> = lines
        .iter()
        .skip_while(|line| **line != "env:")
        .skip(1)
        .take_while(|line| line.starts_with("  "))
        .map(|line| line.trim())
        .collect();
    assert!(
        top_env.contains(&"CARGO_INCREMENTAL: 0"),
        "top-level env sets CARGO_INCREMENTAL: {top_env:?}"
    );
}

#[test]
fn a_new_push_to_a_pull_request_cancels_its_older_run_but_main_runs_are_kept() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/ci.yml");
    let text = fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.lines().map(code).collect();
    let start = lines
        .iter()
        .position(|line| *line == "concurrency:")
        .expect("no top-level concurrency block");
    let block: Vec<&str> = lines[start + 1..]
        .iter()
        .take_while(|line| line.starts_with("  "))
        .map(|line| line.trim())
        .collect();
    assert_eq!(
        block,
        [
            "group: ci-${{ github.event.pull_request.number || github.sha }}",
            "cancel-in-progress: ${{ github.event_name == 'pull_request' }}",
        ]
    );
}

#[test]
fn the_page_tests_run_the_headless_shell_cached_by_the_lockfile() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/ci.yml");
    let text = fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.lines().map(|line| code(line).trim()).collect();
    let at = |wanted: &str| {
        lines
            .iter()
            .position(|line| *line == wanted)
            .unwrap_or_else(|| panic!("missing {wanted:?}"))
    };
    let cache = at("path: ~/.cache/ms-playwright");
    assert_eq!(
        lines[cache + 1],
        "key: playwright-headless-shell-${{ runner.os }}-${{ hashFiles('package-lock.json') }}"
    );
    let install = at("- run: npx playwright-core install --only-shell chromium");
    let chosen = at(r#"echo "TEAM_WATCH_CHROME=$shell" >> "$GITHUB_ENV""#);
    let tests = at("run: npm test");
    assert!(cache < install && install < chosen && chosen < tests);
}

#[test]
fn every_rust_test_job_runs_nextest_and_the_doc_tests() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/ci.yml");
    let text = fs::read_to_string(&path).unwrap();
    let runs = |command: &str| {
        text.lines()
            .filter(|line| code(line).trim_start() == format!("- run: {command}"))
            .count()
    };
    let nextest = runs("cargo nextest run --locked");
    assert_eq!(nextest, 2, "the test and windows jobs run nextest");
    assert_eq!(runs("cargo test --locked --doc"), nextest);
    assert_eq!(
        runs("cargo test --locked"),
        0,
        "nextest replaces cargo test"
    );
}

#[test]
fn clippy_and_fmt_run_once_on_the_ubuntu_leg() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/ci.yml");
    let text = fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.lines().map(|line| code(line).trim()).collect();
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("os: [") && line.contains("ubuntu-latest")),
        "the test matrix includes ubuntu-latest"
    );
    for command in [
        "cargo clippy --locked --all-targets -- -D warnings",
        "cargo fmt --check",
    ] {
        let at: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.ends_with(command))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(at.len(), 1, "{command} appears once");
        assert_eq!(lines[at[0]], format!("run: {command}"));
        assert_eq!(
            lines[at[0] - 1],
            "- if: matrix.os == 'ubuntu-latest'",
            "{command} is guarded to the ubuntu leg"
        );
    }
}

fn rust_files(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_source_or_test_file_has_a_macos_only_cfg() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    rust_files(&root.join("tests"), &mut files);
    if root.join("build.rs").exists() {
        files.push(root.join("build.rs"));
    }
    assert!(!files.is_empty());
    let mut hits = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap();
        for line in macos_only_attributes(&text) {
            hits.push(format!("{}: {line}", file.display()));
        }
    }
    assert!(
        hits.is_empty(),
        "CI runs clippy on the ubuntu leg only; a macOS-only cfg attribute hides code from it, so run clippy on the macOS leg again in .github/workflows/ci.yml (cfg!() expressions are fine, they compile everywhere): {hits:#?}"
    );
}

fn macos_only_attributes(text: &str) -> Vec<String> {
    let banned = [
        ["target_os = \"", "macos\""].concat(),
        ["target_vendor = \"", "apple\""].concat(),
        ["not(target_os = \"", "linux\")"].concat(),
    ];
    let mut found = Vec::new();
    let mut open: Option<(String, i32)> = None;
    for line in text.lines().map(str::trim) {
        let (mut attribute, mut depth) = match open.take() {
            Some(pending) => pending,
            None if line.starts_with("#[") || line.starts_with("#![") => (String::new(), 0),
            None => continue,
        };
        attribute.push_str(line);
        attribute.push(' ');
        depth += line.matches('[').count() as i32 - line.matches(']').count() as i32;
        if depth > 0 {
            open = Some((attribute, depth));
        } else if banned.iter().any(|word| attribute.contains(word.as_str())) {
            found.push(attribute.trim_end().to_string());
        }
    }
    found
}

#[test]
fn a_cfg_attribute_for_macos_is_found_but_a_cfg_expression_is_not() {
    let os = ["target_os = \"", "macos\""].concat();
    let vendor = ["target_vendor = \"", "apple\""].concat();
    assert!(macos_only_attributes(&format!("    else if cfg!({os}) {{")).is_empty());
    assert!(macos_only_attributes(&format!("let x = cfg!({vendor}) && y;")).is_empty());
    assert_eq!(macos_only_attributes(&format!("#[cfg({os})]")).len(), 1);
    assert_eq!(
        macos_only_attributes(&format!("#![cfg({vendor})]")).len(),
        1
    );
    assert_eq!(
        macos_only_attributes(&format!("    #[cfg(all(unix, {os}))]")).len(),
        1
    );
    assert_eq!(
        macos_only_attributes(&format!("#[cfg_attr(any(windows, {vendor}), ignore)]")).len(),
        1
    );
    assert_eq!(
        macos_only_attributes(&format!(
            "#[cfg_attr(\n    {os},\n    ignore = \"a long reason\"\n)]\nfn a() {{}}"
        ))
        .len(),
        1
    );
    let not_linux = ["not(target_os = \"", "linux\")"].concat();
    assert_eq!(
        macos_only_attributes(&format!("#[cfg({not_linux})]")).len(),
        1
    );
    assert!(macos_only_attributes("#[cfg(unix)]").is_empty());
    assert!(macos_only_attributes("#[cfg(target_os = \"linux\")]").is_empty());
}
