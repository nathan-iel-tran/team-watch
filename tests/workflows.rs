use std::fs;
use std::path::Path;

const MAX_TIMEOUT_MINUTES: u32 = 30;

struct Job {
    name: String,
    timeout: Option<String>,
    lines: Vec<String>,
}

impl Job {
    fn timeout_problem(&self) -> Option<String> {
        let value = self.timeout.as_deref()?;
        let expression = value
            .strip_prefix("${{")
            .and_then(|rest| rest.strip_suffix("}}"));
        let literals: Vec<&str> = match expression {
            None => vec![value],
            Some(inner) => {
                let ternary = inner
                    .split_once("&&")
                    .filter(|(condition, _)| !condition.contains("||"))
                    .and_then(|(_, rest)| rest.split_once("||"));
                let Some((then, otherwise)) = ternary else {
                    return Some(format!(
                        "{value:?} is neither a number nor `<condition> && <minutes> || <minutes>`"
                    ));
                };
                vec![then.trim(), otherwise.trim()]
            }
        };
        let bad: Vec<&str> = literals
            .into_iter()
            .filter(|literal| {
                !literal
                    .parse::<u32>()
                    .is_ok_and(|m| (1..=MAX_TIMEOUT_MINUTES).contains(&m))
            })
            .collect();
        (!bad.is_empty())
            .then(|| format!("{value:?}: {bad:?} is not a number within 1..={MAX_TIMEOUT_MINUTES}"))
    }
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
                timeout: None,
                lines: Vec::new(),
            });
            key_indent = None;
            continue;
        }
        let Some(job) = jobs.last_mut() else { continue };
        job.lines.push(code(text).to_string());
        if indent == *key_indent.get_or_insert(indent) {
            if let Some(value) = text.strip_prefix("timeout-minutes:") {
                job.timeout = Some(code(value).trim().to_string());
            }
        }
    }
    Ok(jobs)
}

fn without_a_timeout(workflow: &str) -> Vec<String> {
    jobs(workflow)
        .unwrap()
        .into_iter()
        .filter(|job| job.timeout.is_none())
        .map(|job| job.name)
        .collect()
}

fn with_a_bad_timeout(workflow: &str) -> Vec<String> {
    jobs(workflow)
        .unwrap()
        .into_iter()
        .filter(|job| job.timeout_problem().is_some())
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
    let mut unreasonable = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        let found = jobs(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(!found.is_empty(), "{}: no jobs found", path.display());
        seen += found.len();
        for job in &found {
            if job.timeout.is_none() {
                missing.push(format!("{}: {}", path.display(), job.name));
            }
            if let Some(problem) = job.timeout_problem() {
                unreasonable.push(format!("{}: {}: {problem}", path.display(), job.name));
            }
        }
    }
    assert!(seen > 0, "no workflow found in {}", dir.display());
    assert!(missing.is_empty(), "no timeout-minutes: {missing:#?}");
    assert!(
        unreasonable.is_empty(),
        "bad timeout-minutes: {unreasonable:#?}"
    );
}

#[test]
fn a_timeout_that_is_zero_or_huge_or_not_a_number_is_found() {
    let workflow = |value: &str| {
        format!("jobs:\n  a:\n    runs-on: x\n    timeout-minutes: {value}\n  b:\n    timeout-minutes: 3\n")
    };
    for bad in [
        "0",
        "360",
        "31",
        "${{ inputs.minutes }}",
        "${{ matrix.os == 'x' && 12 || 0 }}",
        "${{ inputs.minutes || 20 }}",
        "${{ inputs.minutes || matrix.os == 'macos-26-intel' && 12 || 5 }}",
        "${{ vars.TIMEOUT_V2 }}",
        "${{ matrix.os == 'x' && 12 || inputs.minutes }}",
        "\"10\"",
        "soon",
    ] {
        assert_eq!(with_a_bad_timeout(&workflow(bad)), ["a"], "{bad}");
    }
    for good in [
        "1",
        "30 # ok",
        "${{ matrix.os == 'macos-26-intel' && 12 || 5 }}",
    ] {
        assert!(with_a_bad_timeout(&workflow(good)).is_empty(), "{good}");
    }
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
    let found = jobs(&text).unwrap();
    let job = found
        .iter()
        .find(|job| job.name == "page-tests")
        .expect("no page-tests job");
    let lines: Vec<&str> = job.lines.iter().map(String::as_str).collect();
    let cache = lines
        .iter()
        .position(|line| *line == "path: ~/.cache/ms-playwright")
        .expect("missing the playwright cache path");
    assert_eq!(
        lines[cache + 1],
        "key: playwright-headless-shell-${{ runner.os }}-${{ hashFiles('package-lock.json') }}"
    );
    let order = in_order(
        &lines,
        &[
            "- run: npm ci",
            "path: ~/.cache/ms-playwright",
            "- run: npx playwright-core install --only-shell chromium",
            r#"echo "TEAM_WATCH_CHROME=$shell" >> "$GITHUB_ENV""#,
            "run: npm test",
        ],
    );
    assert_eq!(order, Ok(()));
}

const OPT_LEVEL: &str = "CARGO_PROFILE_DEV_OPT_LEVEL";
const OPT_LEVEL_SETTING: &str =
    "CARGO_PROFILE_DEV_OPT_LEVEL: ${{ matrix.os == 'macos-26-intel' && '1' || '0' }}";

fn opt_level_problems(workflow: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let all = workflow
        .lines()
        .map(code)
        .filter(|l| l.contains(OPT_LEVEL))
        .count();
    let found = jobs(workflow).unwrap();
    let Some(test) = found.iter().find(|job| job.name == "test") else {
        return vec!["no test job".to_string()];
    };
    let at: Vec<usize> = test
        .lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.contains(OPT_LEVEL))
        .map(|(i, _)| i)
        .collect();
    if all != 1 || at.len() != 1 {
        problems.push(format!(
            "{OPT_LEVEL} must appear once, in the test job: {all} in the file, {} in the job",
            at.len()
        ));
        return problems;
    }
    let at = at[0];
    if test.lines[at] != OPT_LEVEL_SETTING {
        problems.push(format!("wrong setting: {}", test.lines[at]));
    }
    let steps = test.lines.iter().position(|line| line == "steps:");
    if steps.is_none_or(|steps| at > steps) {
        problems.push("the setting is not job-level env".to_string());
    }
    if at == 0 || test.lines[at - 1] != "env:" {
        problems.push("the setting is not directly under env:".to_string());
    }
    problems
}

#[test]
fn only_the_macos_test_leg_builds_at_opt_level_1_for_every_step() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/ci.yml");
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(opt_level_problems(&text), Vec::<String>::new());
}

#[test]
fn an_opt_level_that_drifts_is_found() {
    let ok = format!(
        "jobs:\n  test:\n    env:\n      {OPT_LEVEL_SETTING}\n    steps:\n      - run: cargo test\n  windows:\n    steps:\n      - run: cargo test\n"
    );
    assert_eq!(opt_level_problems(&ok), Vec::<String>::new());
    let missing = ok.replace(OPT_LEVEL_SETTING, "A: 1");
    assert_eq!(opt_level_problems(&missing).len(), 1);
    let wrong = ok.replace("&& '1'", "&& '0'");
    assert_eq!(opt_level_problems(&wrong).len(), 1);
    let other_job = ok.replace(
        "  windows:\n",
        "  windows:\n    env:\n      CARGO_PROFILE_DEV_OPT_LEVEL: 1\n",
    );
    assert_eq!(opt_level_problems(&other_job).len(), 1);
    let per_step = ok.replace(
        "      - run: cargo test\n  windows",
        "      - run: cargo test\n        env:\n          CARGO_PROFILE_DEV_OPT_LEVEL: 0\n  windows",
    );
    assert_eq!(opt_level_problems(&per_step).len(), 1);
    let top = format!("env:\n  CARGO_PROFILE_DEV_OPT_LEVEL: 1\n{ok}");
    assert_eq!(opt_level_problems(&top).len(), 1);
}

fn in_order(lines: &[&str], steps: &[&str]) -> Result<(), String> {
    let mut previous: Option<(usize, &str)> = None;
    for step in steps {
        let at = lines
            .iter()
            .position(|line| line == step)
            .ok_or_else(|| format!("missing {step:?}"))?;
        if let Some((before, name)) = previous {
            if at < before {
                return Err(format!("{step:?} comes before {name:?}"));
            }
        }
        previous = Some((at, step));
    }
    Ok(())
}

#[test]
fn steps_out_of_order_or_missing_are_found() {
    let lines = ["- run: npm test", "- run: npm ci", "- run: build"];
    assert_eq!(in_order(&lines, &["- run: npm ci", "- run: build"]), Ok(()));
    assert_eq!(
        in_order(&lines, &["- run: npm ci", "- run: npm test"]),
        Err(r#""- run: npm test" comes before "- run: npm ci""#.into())
    );
    assert_eq!(
        in_order(&lines, &["- run: npm ci", "- run: lint"]),
        Err(r#"missing "- run: lint""#.into())
    );
}

#[test]
fn every_rust_test_job_runs_nextest_and_the_doc_tests() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/ci.yml");
    let text = fs::read_to_string(&path).unwrap();
    let found = jobs(&text).unwrap();
    assert_eq!(
        runs_per_job(&found, "cargo nextest run --locked"),
        [("test", 1), ("windows", 1)]
    );
    assert_eq!(
        runs_per_job(&found, "cargo test --locked --doc"),
        [("test", 1), ("windows", 1)]
    );
    assert_eq!(
        runs_per_job(&found, "cargo test --locked"),
        [] as [(&str, usize); 0],
        "nextest replaces cargo test"
    );
}

fn runs_per_job<'a>(found: &'a [Job], command: &str) -> Vec<(&'a str, usize)> {
    found
        .iter()
        .map(|job| {
            let runs = job
                .lines
                .iter()
                .filter(|line| line.as_str() == format!("- run: {command}"))
                .count();
            (job.name.as_str(), runs)
        })
        .filter(|(_, runs)| *runs > 0)
        .collect()
}

#[test]
fn a_command_counted_in_the_wrong_job_or_twice_is_not_a_pass() {
    let workflow = "jobs:\n  test:\n    steps:\n      - run: cargo nextest run --locked\n      - run: cargo nextest run --locked\n  windows:\n    steps:\n      - run: cargo build\n  lint:\n    steps:\n      - run: cargo nextest run --locked\n";
    let found = jobs(workflow).unwrap();
    assert_eq!(
        runs_per_job(&found, "cargo nextest run --locked"),
        [("test", 2), ("lint", 1)]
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

fn starts_a_word(chars: &[char], at: usize) -> bool {
    let joins = |c: char| c.is_alphanumeric() || c == '_';
    match at {
        0 => true,
        _ if !joins(chars[at - 1]) => true,
        1 => matches!(chars[0], 'b' | 'c'),
        _ => matches!(chars[at - 1], 'b' | 'c') && !joins(chars[at - 2]),
    }
}

fn literal_end(chars: &[char], at: usize) -> Option<usize> {
    let end = chars.len();
    match chars[at] {
        '"' => {
            let mut k = at + 1;
            while k < end {
                match chars[k] {
                    '\\' => k += 2,
                    '"' => return Some(k + 1),
                    _ => k += 1,
                }
            }
            Some(end)
        }
        'r' if starts_a_word(chars, at) => {
            let hashes = chars[at + 1..].iter().take_while(|c| **c == '#').count();
            if chars.get(at + 1 + hashes) != Some(&'"') {
                return None;
            }
            let closing: Vec<char> = std::iter::once('"')
                .chain(std::iter::repeat_n('#', hashes))
                .collect();
            let body = at + 2 + hashes;
            let close = (body..end).find(|&k| chars[k..].starts_with(&closing));
            Some(close.map_or(end, |k| k + closing.len()))
        }
        '\'' if chars.get(at + 1) == Some(&'\\') => {
            let close = (at + 3..end).find(|&k| chars[k] == '\'');
            Some(close.map_or(end, |k| k + 1))
        }
        '\'' if chars.get(at + 2) == Some(&'\'') => Some(at + 3),
        _ => None,
    }
}

fn attributes(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if let Some(end) = literal_end(&chars, i) {
            i = end;
            continue;
        }
        let ahead = |s: &str| chars[i..].starts_with(&s.chars().collect::<Vec<_>>());
        if ahead("//") {
            i += chars[i..].iter().take_while(|c| **c != '\n').count();
        } else if ahead("/*") {
            let mut depth = 0;
            while i < chars.len() {
                if chars[i..].starts_with(&['/', '*']) {
                    depth += 1;
                    i += 2;
                } else if chars[i..].starts_with(&['*', '/']) {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
        } else if ahead("#[") || ahead("#![") {
            let start = i;
            let mut depth = 0;
            while i < chars.len() {
                if let Some(end) = literal_end(&chars, i) {
                    i = end;
                    continue;
                }
                match chars[i] {
                    '[' => depth += 1,
                    ']' => depth -= 1,
                    _ => {}
                }
                i += 1;
                if depth == 0 && chars[i - 1] == ']' {
                    break;
                }
            }
            let attribute: String = chars[start..i.min(chars.len())].iter().collect();
            found.push(attribute.split_whitespace().collect::<Vec<_>>().join(" "));
        } else {
            i += 1;
        }
    }
    found
}

fn negates_linux(compact: &str) -> bool {
    let linux = "target_os=\"linux\"";
    compact.match_indices("not(").any(|(at, _)| {
        let inner = &compact[at + 4..];
        let mut depth = 1;
        let end = inner
            .char_indices()
            .find(|(_, c)| {
                depth += i32::from(*c == '(') - i32::from(*c == ')');
                depth == 0
            })
            .map_or(inner.len(), |(k, _)| k);
        inner[..end].contains(linux)
    })
}

fn macos_only_attributes(text: &str) -> Vec<String> {
    let banned = ["target_os=\"macos\"", "target_vendor=\"apple\""];
    attributes(text)
        .into_iter()
        .filter(|attribute| {
            let compact: String = attribute.split_whitespace().collect();
            banned.iter().any(|word| compact.contains(word)) || negates_linux(&compact)
        })
        .collect()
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

#[test]
fn a_negation_that_wraps_linux_in_any_form_is_found() {
    let linux = ["target_os = \"", "linux\""].concat();
    for expression in [
        format!("not(any({linux}, windows))"),
        format!("not(all(unix, {linux}))"),
        format!("all(unix, not(any(windows, {linux})))"),
        format!("not( {linux} )"),
    ] {
        let found = macos_only_attributes(&format!("#[cfg({expression})]"));
        assert_eq!(found.len(), 1, "{expression}");
    }
    assert!(macos_only_attributes("#[cfg(not(any(windows, target_os = \"freebsd\")))]").is_empty());
    assert!(macos_only_attributes(&format!("#[cfg(any({linux}, windows))]")).is_empty());
}

#[test]
fn a_cfg_inside_a_cfg_if_block_is_found() {
    let os = ["target_os = \"", "macos\""].concat();
    let block = format!(
        "cfg_if::cfg_if! {{\n    if #[cfg({os})] {{\n        fn a() {{}}\n    }} else {{\n        fn a() {{}}\n    }}\n}}"
    );
    assert_eq!(macos_only_attributes(&block).len(), 1);
    let chain =
        format!("cfg_if! {{\n    if #[cfg(unix)] {{ }} else if #[cfg({os})] {{ }} else {{ }}\n}}");
    assert_eq!(macos_only_attributes(&chain).len(), 1);
}

#[test]
fn a_bracket_inside_a_string_does_not_hide_the_next_attribute() {
    let os = ["target_os = \"", "macos\""].concat();
    let text = format!(
        "#[ignore = \"needs [x\"]\nfn a() {{}}\n#[cfg({os})]\nfn b() {{}}\n#[test = \"]\"]\nfn c() {{}}"
    );
    let found = macos_only_attributes(&text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("#[cfg("), "{found:?}");
}

#[test]
fn comments_strings_and_char_literals_hold_no_attribute() {
    let os = ["target_os = \"", "macos\""].concat();
    let text = format!(
        "// #[cfg({os})]\n/* #[cfg({os})] */\nlet s = \"#[cfg({os})]\";\nlet r = r#\"#[cfg({os})]\"#;\nlet c = '[';\nfn a<'a>() {{}}"
    );
    assert!(macos_only_attributes(&text).is_empty());
}

#[test]
fn a_literal_before_a_real_attribute_does_not_hide_it() {
    let os = ["target_os = \"", "macos\""].concat();
    let attribute = format!("#[cfg({os})]\nfn f() {{}}");
    for before in [
        "let q = '\"';",
        "let q = '\\'';",
        "let r = r#\"a\"b\"#;",
        "let r = br\"C:\\\";",
        "let r = br#\"a \"q\" b\"#;",
        "let r = cr\"C:\\\";",
        "/* a /* b */ \"x */",
        "let s = \"a\\\"b\";",
    ] {
        let found = macos_only_attributes(&format!("{before}\n{attribute}"));
        assert_eq!(found.len(), 1, "{before}: {found:?}");
    }
}

#[test]
fn a_nested_block_comment_holds_no_attribute() {
    let os = ["target_os = \"", "macos\""].concat();
    let text = format!("/* a /* b */ #[cfg({os})] */\nfn f() {{}}");
    assert!(macos_only_attributes(&text).is_empty());
}

#[test]
fn the_page_tests_order_is_read_from_the_page_tests_job_alone() {
    let workflow = "jobs:\n  other:\n    steps:\n      - run: npm ci\n  page-tests:\n    steps:\n      - run: npx playwright-core install --only-shell chromium\n";
    let found = jobs(workflow).unwrap();
    let job = found.iter().find(|job| job.name == "page-tests").unwrap();
    let lines: Vec<&str> = job.lines.iter().map(String::as_str).collect();
    assert_eq!(
        in_order(
            &lines,
            &[
                "- run: npm ci",
                "- run: npx playwright-core install --only-shell chromium"
            ]
        ),
        Err(r#"missing "- run: npm ci""#.into())
    );
}
