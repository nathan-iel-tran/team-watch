use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const NO_CHECKOUT: &str = "unknown (no git checkout)";
pub const GIT_FAILED: &str = "unknown (git failed)";
pub const INPUTS: [&str; 4] = ["src", "assets", "Cargo.toml", "Cargo.lock"];

pub enum Git {
    Absent,
    NotARepository,
    Failed(String),
}

pub fn git(dir: &Path, args: &[&str]) -> Result<String, Git> {
    let output = match Command::new("git").args(args).current_dir(dir).output() {
        Ok(output) => output,
        Err(e) if e.kind() == ErrorKind::NotFound => return Err(Git::Absent),
        Err(e) => return Err(Git::Failed(format!("git {}: {e}", args.join(" ")))),
    };
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if !output.status.success() {
        if stderr.contains("not a git repository") {
            return Err(Git::NotARepository);
        }
        return Err(Git::Failed(format!("git {}: {stderr}", args.join(" "))));
    }
    String::from_utf8(output.stdout)
        .map(|text| text.trim().to_owned())
        .map_err(|e| Git::Failed(format!("git {}: {e}", args.join(" "))))
}

fn describe(dir: &Path) -> Result<String, Git> {
    if !git(dir, &["rev-parse", "--show-prefix"])?.is_empty() {
        return Err(Git::NotARepository);
    }
    let hash = git(dir, &["rev-parse", "--short", "HEAD"])?;
    let mut status = vec!["status", "--porcelain", "--"];
    status.extend(INPUTS.iter().filter(|input| dir.join(input).exists()));
    if git(dir, &status)?.is_empty() {
        Ok(hash)
    } else {
        Ok(format!("{hash}-dirty"))
    }
}

pub fn build_string(dir: &Path) -> (String, Option<String>) {
    match describe(dir) {
        Ok(build) => (build, None),
        Err(Git::Absent | Git::NotARepository) => (NO_CHECKOUT.to_owned(), None),
        Err(Git::Failed(why)) => (GIT_FAILED.to_owned(), Some(why)),
    }
}

fn watch(dir: &Path, git_path: &str) {
    let Ok(path) = git(dir, &["rev-parse", "--git-path", git_path]) else {
        return;
    };
    let path = PathBuf::from(path);
    let path = if path.is_absolute() {
        path
    } else {
        dir.join(path)
    };
    println!("cargo:rerun-if-changed={}", path.display());
}

fn main() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    println!("cargo:rerun-if-changed=build.rs");
    for input in INPUTS {
        println!("cargo:rerun-if-changed={input}");
    }
    watch(&dir, "HEAD");
    watch(&dir, "index");
    if let Ok(reference) = git(&dir, &["symbolic-ref", "-q", "HEAD"]) {
        watch(&dir, &reference);
    }
    let (build, warning) = build_string(&dir);
    if let Some(why) = warning {
        println!(
            "cargo:warning=build commit unknown: {}",
            why.replace('\n', " ")
        );
    }
    println!("cargo:rustc-env=TEAM_WATCH_BUILD={build}");
}
