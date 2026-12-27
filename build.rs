use std::path::PathBuf;
use std::process::Command;

const NO_CHECKOUT: &str = "unknown (no git checkout)";

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout)
        .ok()
        .map(|text| text.trim().to_owned())
}

fn build() -> String {
    let at_checkout_root = git(&["rev-parse", "--show-prefix"]).is_some_and(|p| p.is_empty());
    if !at_checkout_root {
        return NO_CHECKOUT.to_owned();
    }
    let Some(hash) = git(&["rev-parse", "--short", "HEAD"]).filter(|h| !h.is_empty()) else {
        return NO_CHECKOUT.to_owned();
    };
    match git(&["status", "--porcelain"]) {
        Some(status) if status.is_empty() => hash,
        Some(_) => format!("{hash}-dirty"),
        None => NO_CHECKOUT.to_owned(),
    }
}

fn watch(git_path: &str) {
    let Some(path) = git(&["rev-parse", "--git-path", git_path]) else {
        return;
    };
    let path = PathBuf::from(path);
    let path = if path.is_absolute() {
        path
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)
    };
    println!("cargo:rerun-if-changed={}", path.display());
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    watch("HEAD");
    watch("index");
    if let Some(reference) = git(&["symbolic-ref", "-q", "HEAD"]) {
        watch(&reference);
    }
    println!("cargo:rustc-env=TEAM_WATCH_BUILD={}", build());
}
