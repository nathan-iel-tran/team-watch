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
