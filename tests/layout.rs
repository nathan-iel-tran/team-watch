use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn test_files() -> BTreeSet<String> {
    fs::read_dir(root().join("tests"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .map(|path| path.file_stem().unwrap().to_str().unwrap().to_string())
        .collect()
}

fn declared_modules() -> BTreeSet<String> {
    let source = fs::read_to_string(root().join("tests/it.rs")).unwrap();
    source
        .lines()
        .filter_map(|line| line.trim().strip_prefix("mod "))
        .filter_map(|rest| rest.strip_suffix(';'))
        .map(str::to_string)
        .collect()
}

fn declared_targets() -> BTreeSet<String> {
    let manifest = fs::read_to_string(root().join("Cargo.toml")).unwrap();
    manifest
        .lines()
        .filter_map(|line| line.trim().strip_prefix("path = \"tests/"))
        .filter_map(|rest| rest.strip_suffix(".rs\""))
        .map(str::to_string)
        .collect()
}

#[test]
fn every_test_file_is_compiled() {
    let modules = declared_modules();
    let targets = declared_targets();
    let orphans: Vec<String> = test_files()
        .into_iter()
        .filter(|stem| !modules.contains(stem) && !targets.contains(stem))
        .collect();
    assert!(
        orphans.is_empty(),
        "autotests is off, so these tests/*.rs files never compile or run; add `mod <name>;` to tests/it.rs or a [[test]] to Cargo.toml: {orphans:?}"
    );
}

fn section(manifest: &str, name: &str) -> Vec<String> {
    let header = format!("[{name}]");
    manifest
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != header)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .map(str::to_string)
        .collect()
}

#[test]
fn the_dev_profile_keeps_line_tables_only_debuginfo() {
    let manifest = fs::read_to_string(root().join("Cargo.toml")).unwrap();
    let dev = section(&manifest, "profile.dev");
    assert!(
        dev.iter()
            .any(|line| line == "debug = \"line-tables-only\""),
        "[profile.dev] must set debug = \"line-tables-only\" (perf-22): {dev:?}"
    );
    let overrides: Vec<&str> = manifest
        .lines()
        .map(str::trim)
        .filter(|line| {
            line.starts_with("[profile.test")
                || line.starts_with("[profile.dev.package")
                || line.starts_with("[profile.dev.build-override")
        })
        .collect();
    assert!(
        overrides.is_empty(),
        "these profile tables can undo perf-22's debuginfo setting: {overrides:?}"
    );
}

fn fragment_problem(name: &str, body: &str) -> Option<String> {
    let misnamed = || Some(format!("{name}: not named <type>-<N>.md"));
    let Some(id) = name.strip_suffix(".md") else {
        return misnamed();
    };
    let Some((kind, number)) = id.split_once('-') else {
        return misnamed();
    };
    let well_named = !kind.is_empty()
        && kind.bytes().all(|b| b.is_ascii_lowercase())
        && !number.is_empty()
        && !number.starts_with('0')
        && number.bytes().all(|b| b.is_ascii_digit());
    if !well_named {
        return misnamed();
    }
    let lines: Vec<&str> = body.lines().collect();
    if lines.len() != 1 || lines[0].trim().is_empty() {
        return Some(format!("{name}: must hold exactly one non-empty line"));
    }
    let line = lines[0].trim_start();
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let numbered = digits > 0 && line[digits..].starts_with(". ");
    if ["- ", "* ", "+ "].iter().any(|m| line.starts_with(m)) || numbered {
        return Some(format!("{name}: the line must not be a list item"));
    }
    let bare = line
        .trim_start_matches(['*', '_', '`', '[', '('])
        .to_lowercase();
    if labelled_with_id(&bare, id) {
        return Some(format!("{name}: the line must not start with an ID"));
    }
    None
}

fn labelled_with_id(bare: &str, own_id: &str) -> bool {
    let kind = bare.bytes().take_while(u8::is_ascii_lowercase).count();
    let Some(rest) = bare[kind..].strip_prefix('-') else {
        return false;
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if kind == 0 || digits == 0 {
        return false;
    }
    let after = &rest[digits..];
    if after.starts_with(|c: char| c.is_alphanumeric()) {
        return false;
    }
    let found = &bare[..kind + 1 + digits];
    found == own_id || !after.starts_with(char::is_whitespace)
}

#[test]
fn fragment_rules_reject_bad_fragments() {
    assert_eq!(fragment_problem("fix-1.md", "Does a thing.\n"), None);
    assert!(fragment_problem("fix.md", "x\n").is_some());
    assert!(fragment_problem("Fix-1.md", "x\n").is_some());
    assert!(fragment_problem("fix-1.txt", "x\n").is_some());
    assert!(fragment_problem("fix-1.md", "").is_some());
    assert!(fragment_problem("fix-1.md", "  \n").is_some());
    assert!(fragment_problem("fix-1.md", "a\nb\n").is_some());
    assert!(fragment_problem("fix-1.md", "fix-1: does a thing\n").is_some());
    assert!(fragment_problem("fix-1.md", "- fix-1: x\n").is_some());
    assert!(fragment_problem("fix-1.md", "* x\n").is_some());
    assert!(fragment_problem("fix-1.md", "- x\n").is_some());
    assert!(fragment_problem("fix-1.md", "**fix-1**: x\n").is_some());
    assert!(fragment_problem("fix-1.md", "Fix-1: x\n").is_some());
    assert!(fragment_problem("fix-1.md", "fix-1 x\n").is_some());
    assert!(fragment_problem("fix-1.md", "fix-1\n").is_some());
    assert_eq!(
        fragment_problem("fix-1.md", "fix-10 regression guard\n"),
        None
    );
    assert!(fragment_problem("fix-01.md", "x\n").is_some());
    assert!(fragment_problem("fix-1.md", "+ x\n").is_some());
    assert!(fragment_problem("fix-1.md", "1. x\n").is_some());
    assert!(fragment_problem("fix-1.md", "12. x\n").is_some());
    assert!(fragment_problem("fix-1.md", "fix-2: x\n").is_some());
    assert!(fragment_problem("fix-1.md", "feat-30\n").is_some());
    assert!(fragment_problem("fix-1.md", "**perf-4**: x\n").is_some());
    assert!(fragment_problem("fix-1.md", "[fix-1] x\n").is_some());
    assert!(fragment_problem("fix-1.md", "[fix-2] x\n").is_some());
    for label in [
        "fix-2. x",
        "fix-2, x",
        "fix-2; x",
        "fix-2/ x",
        "fix-2.",
        "(fix-2) x",
        "(fix-1) x",
        "_fix-2_ x",
        "`fix-2` x",
        "`fix-1` x",
    ] {
        assert!(
            fragment_problem("fix-1.md", &format!("{label}\n")).is_some(),
            "{label}"
        );
    }
    assert_eq!(fragment_problem("fix-1.md", "Bumps 3.5 to 4\n"), None);
    assert_eq!(fragment_problem("fix-1.md", "fix-ups land\n"), None);
}

#[test]
fn every_changelog_fragment_follows_the_convention() {
    let dir = root().join("changelog.d");
    let mut problems = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        if name == "README.md" {
            continue;
        }
        let body = fs::read_to_string(&path).unwrap();
        if let Some(problem) = fragment_problem(&name, &body) {
            problems.push(problem);
        }
    }
    assert!(
        problems.is_empty(),
        "changelog.d fragments must follow changelog.d/README.md: {problems:?}"
    );
}

#[test]
fn every_declaration_has_a_file() {
    let tests = root().join("tests");
    let missing: Vec<String> = declared_modules()
        .into_iter()
        .chain(declared_targets())
        .filter(|stem| {
            !tests.join(format!("{stem}.rs")).exists() && !tests.join(stem).join("mod.rs").exists()
        })
        .collect();
    assert!(missing.is_empty(), "declared but missing: {missing:?}");
}
