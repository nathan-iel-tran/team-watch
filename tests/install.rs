#[cfg(unix)]
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const INSTALLERS: [&str; 2] = ["install.sh", "install.ps1"];
const INSTALL_COMMAND: &str = "cargo install --locked --path .";
const MISSING_CARGO: &str = "team-watch install: cargo not found. Install Rust from https://rustup.rs, open a new terminal, then run this installer again.";
const LANDED: &str =
    "team-watch installed in $bin (cargo's default; an install.root in your cargo config moves it).";
const LANDED_ROOT: &str = "team-watch installed in $bin (from CARGO_INSTALL_ROOT).";
const NOT_ON_PATH: &str = "team-watch is not on your PATH. Add $bin to it.";
const SHADOWED: &str = "team-watch on your PATH is $found, not the one just installed in $bin. Put $bin before it on your PATH.";
const RUN_HINT: &str = "Run team-watch to start it, or team-watch --help for the flags.";
#[cfg_attr(not(unix), allow(dead_code))]
const NO_BIN_DIR: &str = "team-watch installed. CARGO_INSTALL_ROOT, CARGO_HOME and HOME are all unset, so where cargo put it is unknown here.";

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read(name: &str) -> String {
    fs::read_to_string(root().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn position(text: &str, needle: &str, file: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("{file} does not hold {needle:?}"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn repo_root() -> PathBuf {
    fs::canonicalize(root()).unwrap()
}

fn tool_name() -> &'static str {
    if cfg!(windows) {
        "team-watch.exe"
    } else {
        "team-watch"
    }
}

fn put_tool(dir: &Path) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    #[cfg(unix)]
    common::fake(dir, tool_name(), "");
    #[cfg(not(unix))]
    fs::write(dir.join(tool_name()), "").unwrap();
    dir.join(tool_name())
}

fn put_other_tool(dir: &Path) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    #[cfg(unix)]
    common::fake_apart(dir, tool_name(), "");
    #[cfg(not(unix))]
    fs::write(dir.join(tool_name()), "other").unwrap();
    dir.join(tool_name())
}

fn fill(template: &str, found: Option<&Path>, bin: &Path) -> String {
    let found = found.map(|p| p.display().to_string()).unwrap_or_default();
    template
        .replace("$found", &found)
        .replace("$bin", &bin.display().to_string())
}

fn assert_quiet_install(label: &str, output: &Output, bin: &Path) {
    assert_eq!(output.status.code(), Some(0), "{label}: {}", stderr(output));
    assert_eq!(
        stdout(output).lines().collect::<Vec<_>>(),
        [fill(LANDED, None, bin).as_str(), RUN_HINT],
        "{label}: exactly where it landed and how to run it"
    );
}

struct Sandbox {
    fake: tempfile::TempDir,
    cwd: tempfile::TempDir,
    cargo_home: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Self {
        Self {
            fake: tempfile::tempdir().unwrap(),
            cwd: tempfile::tempdir().unwrap(),
            cargo_home: tempfile::tempdir().unwrap(),
        }
    }

    fn bin(&self) -> PathBuf {
        self.cargo_home.path().join("bin")
    }

    fn log(&self) -> PathBuf {
        self.fake.path().join("cargo.log")
    }

    fn fake_cargo(&self, status: i32) {
        if cfg!(windows) {
            self.fake_cargo_cmd(status);
        } else {
            self.fake_cargo_bash(status);
        }
    }

    #[cfg_attr(windows, allow(dead_code))]
    fn fake_cargo_bash(&self, status: i32) {
        #[cfg(unix)]
        common::fake(
            self.fake.path(),
            "cargo",
            &format!(
                "echo '   Compiling team-watch' >&2\necho \"$PWD|$*\" >> '{}'\nexit {status}",
                self.log().display()
            ),
        );
        #[cfg(not(unix))]
        let _ = status;
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    fn fake_cargo_cmd(&self, status: i32) {
        fs::write(
            self.fake.path().join("cargo.cmd"),
            format!(
                "@echo off\r\necho    Compiling team-watch 1>&2\r\necho %CD%^|%*>>\"{}\"\r\nexit /b {status}\r\n",
                self.log().display()
            ),
        )
        .unwrap();
    }

    fn invocations(&self) -> Vec<(PathBuf, String)> {
        fs::read_to_string(self.log())
            .unwrap_or_default()
            .lines()
            .map(|line| {
                let (dir, args) = line.split_once('|').unwrap();
                (fs::canonicalize(dir).unwrap(), args.to_string())
            })
            .collect()
    }
}

#[test]
fn both_installers_hold_the_locked_path_install() {
    for file in INSTALLERS {
        assert!(read(file).contains(INSTALL_COMMAND), "{file}");
    }
}

#[test]
fn both_installers_say_the_same_thing_when_cargo_is_missing() {
    for file in INSTALLERS {
        let text = read(file);
        assert!(text.contains(MISSING_CARGO), "{file}");
        assert!(text.contains("exit 1"), "{file} must exit 1");
    }
}

#[test]
fn both_installers_check_for_cargo_before_they_install() {
    for (file, probe) in [
        ("install.sh", "command -v cargo"),
        ("install.ps1", "Get-Command cargo"),
    ] {
        let text = read(file);
        assert!(
            position(&text, probe, file) < position(&text, MISSING_CARGO, file),
            "{file}"
        );
        assert!(
            position(&text, MISSING_CARGO, file) < position(&text, INSTALL_COMMAND, file),
            "{file}"
        );
    }
}

#[test]
fn both_installers_report_where_it_landed_and_how_to_run_it() {
    for (file, probe) in [
        ("install.sh", "command -v team-watch"),
        ("install.ps1", "Get-Command team-watch"),
    ] {
        let text = read(file);
        for line in [LANDED, LANDED_ROOT, NOT_ON_PATH, SHADOWED, RUN_HINT, probe] {
            assert!(text.contains(line), "{file} does not hold {line:?}");
        }
        for var in ["CARGO_INSTALL_ROOT", "CARGO_HOME"] {
            assert!(text.contains(var), "{file} ignores {var}");
        }
    }
}

#[test]
fn neither_installer_fetches_anything_or_escalates() {
    let words = [
        "curl",
        "wget",
        "Invoke-WebRequest",
        "Invoke-RestMethod",
        "Invoke-Expression",
        "iwr",
        "irm",
        "iex",
        "sudo",
        "RunAs",
        "rustup-init",
    ];
    let phrases = ["| sh", "| bash", "git clone"];
    for file in INSTALLERS {
        let text = read(file);
        for line in text.lines() {
            let tokens = || line.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'));
            for word in words {
                assert!(
                    !tokens().any(|t| t == word),
                    "{file} holds {word:?}: {line}"
                );
            }
            for phrase in phrases {
                assert!(!line.contains(phrase), "{file} holds {phrase:?}: {line}");
            }
        }
    }
}

#[test]
fn both_installers_are_plain_ascii_with_unix_line_endings() {
    for file in INSTALLERS {
        let text = read(file);
        assert!(text.is_ascii(), "{file} must be ASCII for any PowerShell");
        assert!(!text.contains('\r'), "{file} must use LF");
    }
}

#[test]
fn the_checkout_keeps_the_installers_and_the_readme_at_lf() {
    let attributes = read(".gitattributes");
    for pinned in [
        "*.sh text eol=lf",
        "install.ps1 text eol=lf",
        "README.md text eol=lf",
    ] {
        assert!(
            attributes.lines().any(|line| line == pinned),
            ".gitattributes lacks {pinned:?}"
        );
    }
}

#[test]
fn install_sh_is_strict_bash_that_finds_its_own_directory() {
    let text = read("install.sh");
    assert_eq!(text.lines().next(), Some("#!/bin/bash"));
    assert!(text.lines().any(|line| line == "set -eu"));
    assert!(text.contains("BASH_SOURCE"));
    assert!(
        text.contains("readlink"),
        "a symlinked script finds its target"
    );
}

#[test]
fn install_ps1_is_strict_and_finds_its_own_directory() {
    let text = read("install.ps1");
    assert!(text.contains("Set-StrictMode -Version Latest"));
    assert!(text.contains("$ErrorActionPreference = 'Stop'"));
    assert!(text.contains("$PSCommandPath"));
    assert!(
        text.contains("ResolveLinkTarget"),
        "a symlinked script finds its target"
    );
    assert!(
        text.contains("Pop-Location"),
        "the caller's directory is restored"
    );
    assert!(
        text.contains("$LASTEXITCODE"),
        "a failed cargo fails the script"
    );
}

#[test]
fn install_ps1_does_not_let_cargo_progress_on_stderr_stop_it() {
    let text = read("install.ps1");
    let relaxed = position(&text, "$ErrorActionPreference = 'Continue'", "install.ps1");
    let install = position(&text, INSTALL_COMMAND, "install.ps1");
    let status = position(&text, "$LASTEXITCODE", "install.ps1");
    assert!(
        relaxed < install && install < status,
        "'Continue' must surround the cargo call, which is checked through $LASTEXITCODE"
    );
    let strict_again = text.rfind("$ErrorActionPreference = 'Stop'").unwrap();
    assert!(strict_again > install, "'Stop' is restored after cargo");
}

#[cfg(unix)]
mod run {
    use super::*;
    use std::os::unix::fs::{symlink, PermissionsExt};

    impl Sandbox {
        fn configure(&self, mut command: Command, cwd: &Path, path: &[&Path]) -> Command {
            command
                .current_dir(cwd)
                .env_clear()
                .env("PATH", std::env::join_paths(path).unwrap())
                .env("CARGO_HOME", self.cargo_home.path());
            command
        }

        fn command(&self, path: &[&Path]) -> Command {
            let script = Command::new(root().join("install.sh"));
            self.configure(script, self.cwd.path(), path)
        }

        fn via(&self, script: &Path, path: &[&Path]) -> Command {
            self.configure(Command::new(script), self.cwd.path(), path)
        }

        fn relative(&self, path: &[&Path]) -> Command {
            let mut bash = Command::new("/bin/bash");
            bash.arg("install.sh");
            self.configure(bash, root(), path)
        }
    }

    fn dir_of(program: &str) -> PathBuf {
        std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .find(|dir| dir.join(program).is_file())
            .unwrap_or_else(|| panic!("{program} is not on PATH"))
    }

    #[test]
    fn install_sh_is_executable() {
        let mode = fs::metadata(root().join("install.sh"))
            .unwrap()
            .permissions()
            .mode();
        assert_ne!(mode & 0o111, 0, "install.sh needs its executable bit");
    }

    #[test]
    fn without_cargo_it_fails_with_the_rustup_message_on_stderr() {
        let sandbox = Sandbox::new();
        let empty = tempfile::tempdir().unwrap();
        let output = sandbox.command(&[empty.path()]).output().unwrap();
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
        assert_eq!(stderr(&output).trim_end(), MISSING_CARGO);
        assert_eq!(stdout(&output), "");
    }

    #[test]
    fn it_installs_from_the_repo_root_whatever_the_current_directory() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        let output = sandbox.command(&[sandbox.fake.path()]).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(
            sandbox.invocations(),
            vec![(repo_root(), "install --locked --path .".to_string())]
        );
    }

    #[test]
    fn a_relative_invocation_installs_from_the_repo_root_too() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        let output = sandbox.relative(&[sandbox.fake.path()]).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(
            sandbox.invocations(),
            vec![(repo_root(), "install --locked --path .".to_string())]
        );
    }

    #[test]
    fn an_exported_cdpath_does_not_redirect_the_install_to_another_clone() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        let name = root().file_name().unwrap();
        let decoys = tempfile::tempdir().unwrap();
        fs::create_dir(decoys.path().join(name)).unwrap();
        let mut bash = Command::new("/bin/bash");
        bash.arg(Path::new(name).join("install.sh"));
        let output = sandbox
            .configure(bash, root().parent().unwrap(), &[sandbox.fake.path()])
            .env("CDPATH", decoys.path())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(
            sandbox.invocations(),
            vec![(repo_root(), "install --locked --path .".to_string())]
        );
    }

    #[test]
    fn a_symlink_to_the_installer_installs_from_the_repo_root_not_from_the_link() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        let links = tempfile::tempdir().unwrap();
        fs::create_dir(links.path().join("inner")).unwrap();
        symlink(root().join("install.sh"), links.path().join("inner/hop.sh")).unwrap();
        symlink("inner/hop.sh", links.path().join("chain.sh")).unwrap();
        let readlink = dir_of("readlink");
        for entry in ["inner/hop.sh", "chain.sh"] {
            let output = sandbox
                .via(&links.path().join(entry), &[sandbox.fake.path(), &readlink])
                .output()
                .unwrap();
            assert_eq!(
                output.status.code(),
                Some(0),
                "{entry}: {}",
                stderr(&output)
            );
        }
        assert_eq!(
            sandbox.invocations(),
            vec![
                (repo_root(), "install --locked --path .".to_string()),
                (repo_root(), "install --locked --path .".to_string())
            ]
        );
    }

    #[test]
    fn it_says_where_the_binary_landed_and_how_to_run_it() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        let output = sandbox.command(&[sandbox.fake.path()]).output().unwrap();
        let out = stdout(&output);
        assert!(out.contains(&fill(LANDED, None, &sandbox.bin())), "{out}");
        assert!(
            out.contains(&fill(NOT_ON_PATH, None, &sandbox.bin())),
            "{out}"
        );
        assert!(out.trim_end().ends_with(RUN_HINT), "{out}");
    }

    #[test]
    fn it_does_not_nag_about_the_path_when_the_bin_directory_is_on_it() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        put_tool(&sandbox.bin());
        let output = sandbox
            .command(&[sandbox.fake.path(), &sandbox.bin()])
            .output()
            .unwrap();
        assert_quiet_install("install.sh", &output, &sandbox.bin());
    }

    #[test]
    fn it_does_not_nag_when_the_path_reaches_the_bin_directory_through_a_symlink() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        put_tool(&sandbox.bin());
        let links = tempfile::tempdir().unwrap();
        let alias = links.path().join("alias");
        symlink(sandbox.bin(), &alias).unwrap();
        let output = sandbox
            .command(&[sandbox.fake.path(), &alias])
            .output()
            .unwrap();
        assert_quiet_install("install.sh", &output, &sandbox.bin());
    }

    #[test]
    fn it_does_not_nag_when_a_parent_of_the_bin_directory_is_a_symlink() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        put_tool(&sandbox.bin());
        let links = tempfile::tempdir().unwrap();
        let alias = links.path().join("dot-cargo");
        symlink(sandbox.cargo_home.path(), &alias).unwrap();
        let output = sandbox
            .command(&[sandbox.fake.path(), &alias.join("bin")])
            .output()
            .unwrap();
        assert_quiet_install("install.sh", &output, &sandbox.bin());
    }

    #[test]
    fn it_says_when_another_team_watch_comes_first_on_the_path() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        put_tool(&sandbox.bin());
        let old = tempfile::tempdir().unwrap();
        let older = put_other_tool(old.path());
        let output = sandbox
            .command(&[sandbox.fake.path(), old.path(), &sandbox.bin()])
            .output()
            .unwrap();
        let out = stdout(&output);
        assert!(
            out.contains(&fill(SHADOWED, Some(&older), &sandbox.bin())),
            "{out}"
        );
    }

    #[test]
    fn it_stays_quiet_about_a_shadow_it_cannot_prove() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        let other = tempfile::tempdir().unwrap();
        put_other_tool(other.path());
        let output = sandbox
            .command(&[sandbox.fake.path(), other.path()])
            .output()
            .unwrap();
        assert_quiet_install("install.sh", &output, &sandbox.bin());
    }

    #[test]
    fn cargo_install_root_wins_over_cargo_home() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        let output = sandbox
            .command(&[sandbox.fake.path()])
            .env("CARGO_INSTALL_ROOT", "/opt/tw-root")
            .output()
            .unwrap();
        let out = stdout(&output);
        assert!(
            out.contains(&fill(LANDED_ROOT, None, Path::new("/opt/tw-root/bin"))),
            "{out}"
        );
        assert!(
            !out.contains("install.root"),
            "the env var wins over a cargo config install.root, so no hint about it: {out}"
        );
        assert!(
            !out.contains(&sandbox.cargo_home.path().display().to_string()),
            "{out}"
        );
    }

    #[test]
    fn it_falls_back_to_the_home_cargo_directory() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        let output = sandbox
            .command(&[sandbox.fake.path()])
            .env_remove("CARGO_HOME")
            .env("HOME", "/home/someone")
            .output()
            .unwrap();
        assert!(
            stdout(&output).contains("/home/someone/.cargo/bin"),
            "{}",
            stdout(&output)
        );
    }

    #[test]
    fn it_survives_an_unset_home() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        let output = sandbox
            .command(&[sandbox.fake.path()])
            .env_remove("CARGO_HOME")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        let out = stdout(&output);
        assert_eq!(
            out.lines().collect::<Vec<_>>(),
            [NO_BIN_DIR, RUN_HINT],
            "no invented directory, no PATH advice"
        );
    }

    #[test]
    fn an_empty_cargo_home_and_install_root_count_as_unset() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        let output = sandbox
            .command(&[sandbox.fake.path()])
            .env("CARGO_HOME", "")
            .env("CARGO_INSTALL_ROOT", "")
            .output()
            .unwrap();
        assert_eq!(
            stdout(&output).lines().collect::<Vec<_>>(),
            [NO_BIN_DIR, RUN_HINT]
        );
    }

    #[test]
    fn a_failing_cargo_fails_the_installer_without_claiming_success() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(3);
        let output = sandbox.command(&[sandbox.fake.path()]).output().unwrap();
        assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
        assert!(
            !stdout(&output).contains("installed in"),
            "{}",
            stdout(&output)
        );
        assert_eq!(sandbox.invocations().len(), 1);
    }
}

mod powershell {
    use super::*;

    fn on_path(name: &str) -> Option<PathBuf> {
        std::env::split_paths(&std::env::var_os("PATH")?)
            .map(|dir| dir.join(name))
            .find(|file| file.is_file())
    }

    fn pick_shells(
        names: &[&str],
        required: Option<&str>,
        find: impl Fn(&str) -> Option<PathBuf>,
    ) -> Result<Vec<PathBuf>, String> {
        let found: Vec<PathBuf> = names.iter().copied().filter_map(&find).collect();
        if let Some(name) = required.filter(|name| find(name).is_none()) {
            return Err(format!(
                "TEAM_WATCH_REQUIRE_PWSH=1 but {name} is not on PATH"
            ));
        }
        Ok(found)
    }

    fn shells() -> Vec<PathBuf> {
        let names: &[&str] = if cfg!(windows) {
            &["pwsh.exe", "powershell.exe"]
        } else {
            &["pwsh"]
        };
        let must_run = if cfg!(windows) {
            "powershell.exe"
        } else {
            "pwsh"
        };
        let required =
            (std::env::var("TEAM_WATCH_REQUIRE_PWSH").as_deref() == Ok("1")).then_some(must_run);
        let found = pick_shells(names, required, on_path).unwrap_or_else(|e| panic!("{e}"));
        if found.is_empty() {
            eprintln!(
                "SKIPPED: no pwsh on PATH, so install.ps1 was not executed (CI requires it with TEAM_WATCH_REQUIRE_PWSH=1)"
            );
        }
        found
    }

    #[test]
    fn a_required_windows_powershell_is_not_replaced_by_pwsh() {
        let only_pwsh = |name: &str| (name == "pwsh.exe").then(|| PathBuf::from("C:/pwsh.exe"));
        let windows = ["pwsh.exe", "powershell.exe"];
        let err = pick_shells(&windows, Some("powershell.exe"), only_pwsh).unwrap_err();
        assert!(err.contains("powershell.exe"), "{err}");
        assert_eq!(
            pick_shells(&windows, None, only_pwsh).unwrap(),
            [PathBuf::from("C:/pwsh.exe")]
        );
    }

    #[test]
    fn a_missing_pwsh_fails_only_when_required() {
        let none = |_: &str| None;
        assert!(pick_shells(&["pwsh"], Some("pwsh"), none).is_err());
        assert_eq!(
            pick_shells(&["pwsh"], None, none).unwrap(),
            Vec::<PathBuf>::new()
        );
    }

    impl Sandbox {
        fn pwsh(&self, shell: &Path, path: &[&Path]) -> Command {
            self.pwsh_file(shell, &root().join("install.ps1"), path)
        }

        fn pwsh_file(&self, shell: &Path, script: &Path, path: &[&Path]) -> Command {
            let mut command = Command::new(shell);
            command.args(["-NoProfile", "-NonInteractive"]);
            if cfg!(windows) {
                command.args(["-ExecutionPolicy", "Bypass"]);
            }
            command
                .arg("-File")
                .arg(script)
                .current_dir(self.cwd.path())
                .env("PATH", std::env::join_paths(path).unwrap())
                .env("CARGO_HOME", self.cargo_home.path())
                .env_remove("CARGO_INSTALL_ROOT")
                .env_remove("PSModulePath")
                .env("POWERSHELL_TELEMETRY_OPTOUT", "1")
                .env("POWERSHELL_UPDATECHECK", "Off")
                .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1");
            command
        }
    }

    #[test]
    fn without_cargo_it_fails_with_the_rustup_message_on_stderr() {
        for shell in shells() {
            let sandbox = Sandbox::new();
            let empty = tempfile::tempdir().unwrap();
            let output = sandbox.pwsh(&shell, &[empty.path()]).output().unwrap();
            assert_eq!(
                output.status.code(),
                Some(1),
                "{shell:?}: {}",
                stderr(&output)
            );
            assert_eq!(stderr(&output).trim_end(), MISSING_CARGO, "{shell:?}");
            assert_eq!(stdout(&output), "", "{shell:?}");
        }
    }

    #[test]
    fn it_installs_from_the_repo_root_whatever_the_current_directory() {
        for shell in shells() {
            let sandbox = Sandbox::new();
            sandbox.fake_cargo(0);
            let output = sandbox
                .pwsh(&shell, &[sandbox.fake.path()])
                .output()
                .unwrap();
            assert_eq!(
                output.status.code(),
                Some(0),
                "{shell:?}: {}",
                stderr(&output)
            );
            assert_eq!(
                sandbox.invocations(),
                vec![(repo_root(), "install --locked --path .".to_string())],
                "{shell:?}"
            );
        }
    }

    #[test]
    fn it_says_where_the_binary_landed_and_how_to_run_it() {
        for shell in shells() {
            let sandbox = Sandbox::new();
            sandbox.fake_cargo(0);
            let output = sandbox
                .pwsh(&shell, &[sandbox.fake.path()])
                .output()
                .unwrap();
            let out = stdout(&output);
            assert!(
                out.contains(&fill(LANDED, None, &sandbox.bin())),
                "{shell:?}: {out}"
            );
            assert!(
                out.contains(&fill(NOT_ON_PATH, None, &sandbox.bin())),
                "{shell:?}: {out}"
            );
            assert!(out.trim_end().ends_with(RUN_HINT), "{shell:?}: {out}");
        }
    }

    #[test]
    fn it_does_not_nag_about_the_path_when_the_bin_directory_is_on_it() {
        for shell in shells() {
            let sandbox = Sandbox::new();
            sandbox.fake_cargo(0);
            put_tool(&sandbox.bin());
            let output = sandbox
                .pwsh(&shell, &[sandbox.fake.path(), &sandbox.bin()])
                .output()
                .unwrap();
            assert_quiet_install(&format!("{shell:?}"), &output, &sandbox.bin());
        }
    }

    #[test]
    fn it_says_when_another_team_watch_comes_first_on_the_path() {
        for shell in shells() {
            let sandbox = Sandbox::new();
            sandbox.fake_cargo(0);
            put_tool(&sandbox.bin());
            let old = tempfile::tempdir().unwrap();
            let older = put_other_tool(old.path());
            let output = sandbox
                .pwsh(&shell, &[sandbox.fake.path(), old.path(), &sandbox.bin()])
                .output()
                .unwrap();
            let out = stdout(&output);
            assert!(
                out.contains(&fill(SHADOWED, Some(&older), &sandbox.bin())),
                "{shell:?}: {out}"
            );
        }
    }

    #[test]
    fn it_stays_quiet_about_a_shadow_it_cannot_prove() {
        for shell in shells() {
            let sandbox = Sandbox::new();
            sandbox.fake_cargo(0);
            let other = tempfile::tempdir().unwrap();
            put_other_tool(other.path());
            let output = sandbox
                .pwsh(&shell, &[sandbox.fake.path(), other.path()])
                .output()
                .unwrap();
            assert_quiet_install(&format!("{shell:?}"), &output, &sandbox.bin());
        }
    }

    #[test]
    fn cargo_install_root_wins_over_cargo_home() {
        for shell in shells() {
            let sandbox = Sandbox::new();
            sandbox.fake_cargo(0);
            let install_root = tempfile::tempdir().unwrap();
            let output = sandbox
                .pwsh(&shell, &[sandbox.fake.path()])
                .env("CARGO_INSTALL_ROOT", install_root.path())
                .output()
                .unwrap();
            let out = stdout(&output);
            let bin = install_root.path().join("bin");
            assert!(
                out.contains(&fill(LANDED_ROOT, None, &bin)),
                "{shell:?}: {out}"
            );
            assert!(
                !out.contains("install.root"),
                "{shell:?}: the env var wins over a cargo config install.root, so no hint about it: {out}"
            );
            assert!(
                !out.contains(&sandbox.cargo_home.path().display().to_string()),
                "{shell:?}: {out}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn it_falls_back_to_the_home_cargo_directory() {
        for shell in shells() {
            let sandbox = Sandbox::new();
            sandbox.fake_cargo(0);
            let home = tempfile::tempdir().unwrap();
            let output = sandbox
                .pwsh(&shell, &[sandbox.fake.path()])
                .env_remove("CARGO_HOME")
                .env("HOME", home.path())
                .output()
                .unwrap();
            let bin = home.path().join(".cargo").join("bin");
            assert!(
                stdout(&output).contains(&fill(LANDED, None, &bin)),
                "{shell:?}: {}",
                stdout(&output)
            );
        }
    }

    #[test]
    fn a_failing_cargo_fails_the_installer_without_claiming_success() {
        for shell in shells() {
            let sandbox = Sandbox::new();
            sandbox.fake_cargo(3);
            let output = sandbox
                .pwsh(&shell, &[sandbox.fake.path()])
                .output()
                .unwrap();
            assert_eq!(
                output.status.code(),
                Some(3),
                "{shell:?}: {}",
                stderr(&output)
            );
            assert!(
                !stdout(&output).contains("installed in"),
                "{shell:?}: {}",
                stdout(&output)
            );
            assert_eq!(sandbox.invocations().len(), 1, "{shell:?}");
        }
    }

    #[test]
    fn cargo_progress_on_stderr_does_not_stop_the_script_when_streams_are_merged() {
        for shell in shells() {
            let sandbox = Sandbox::new();
            let wrapper = sandbox.cwd.path().join("merged.ps1");
            fs::write(
                &wrapper,
                format!(
                    "$text = & '{}' *>&1 | Out-String\n[Console]::Out.Write($text)\nexit $LASTEXITCODE\n",
                    root().join("install.ps1").display()
                ),
            )
            .unwrap();
            sandbox.fake_cargo(0);
            let output = sandbox
                .pwsh_file(&shell, &wrapper, &[sandbox.fake.path()])
                .output()
                .unwrap();
            let out = stdout(&output);
            assert_eq!(
                output.status.code(),
                Some(0),
                "{shell:?}: {}",
                stderr(&output)
            );
            assert!(
                out.contains(&fill(LANDED, None, &sandbox.bin())),
                "{shell:?}: {out}"
            );
            assert!(out.trim_end().ends_with(RUN_HINT), "{shell:?}: {out}");

            sandbox.fake_cargo(3);
            let output = sandbox
                .pwsh_file(&shell, &wrapper, &[sandbox.fake.path()])
                .output()
                .unwrap();
            assert_eq!(
                output.status.code(),
                Some(3),
                "{shell:?}: {}",
                stderr(&output)
            );
            assert!(
                !stdout(&output).contains("installed in"),
                "{shell:?}: {}",
                stdout(&output)
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_to_the_installer_installs_from_the_repo_root_not_from_the_link() {
        use std::os::unix::fs::symlink;
        for shell in shells() {
            let sandbox = Sandbox::new();
            sandbox.fake_cargo(0);
            let links = tempfile::tempdir().unwrap();
            fs::create_dir(links.path().join("inner")).unwrap();
            symlink(
                root().join("install.ps1"),
                links.path().join("inner/hop.ps1"),
            )
            .unwrap();
            symlink("inner/hop.ps1", links.path().join("chain.ps1")).unwrap();
            for entry in ["inner/hop.ps1", "chain.ps1"] {
                let output = sandbox
                    .pwsh_file(&shell, &links.path().join(entry), &[sandbox.fake.path()])
                    .output()
                    .unwrap();
                assert_eq!(
                    output.status.code(),
                    Some(0),
                    "{shell:?} {entry}: {}",
                    stderr(&output)
                );
            }
            let ran = (repo_root(), "install --locked --path .".to_string());
            assert_eq!(sandbox.invocations(), vec![ran.clone(), ran], "{shell:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn it_does_not_nag_when_the_path_reaches_the_bin_directory_through_a_symlink() {
        use std::os::unix::fs::symlink;
        for shell in shells() {
            let sandbox = Sandbox::new();
            sandbox.fake_cargo(0);
            put_tool(&sandbox.bin());
            let links = tempfile::tempdir().unwrap();
            let alias = links.path().join("alias");
            symlink(sandbox.bin(), &alias).unwrap();
            let output = sandbox
                .pwsh(&shell, &[sandbox.fake.path(), &alias])
                .output()
                .unwrap();
            assert_quiet_install(&format!("{shell:?}"), &output, &sandbox.bin());
        }
    }

    #[cfg(unix)]
    #[test]
    fn it_does_not_nag_when_a_parent_of_the_bin_directory_is_a_symlink() {
        use std::os::unix::fs::symlink;
        for shell in shells() {
            let sandbox = Sandbox::new();
            sandbox.fake_cargo(0);
            put_tool(&sandbox.bin());
            let links = tempfile::tempdir().unwrap();
            let alias = links.path().join("dot-cargo");
            symlink(sandbox.cargo_home.path(), &alias).unwrap();
            let output = sandbox
                .pwsh(&shell, &[sandbox.fake.path(), &alias.join("bin")])
                .output()
                .unwrap();
            assert_quiet_install(&format!("{shell:?}"), &output, &sandbox.bin());
        }
    }

    #[cfg(windows)]
    #[test]
    fn it_falls_back_to_the_user_profile_cargo_directory() {
        for shell in shells() {
            let sandbox = Sandbox::new();
            sandbox.fake_cargo(0);
            let profile = tempfile::tempdir().unwrap();
            let output = sandbox
                .pwsh(&shell, &[sandbox.fake.path()])
                .env_remove("CARGO_HOME")
                .env("USERPROFILE", profile.path())
                .output()
                .unwrap();
            let bin = profile.path().join(".cargo").join("bin");
            assert!(
                stdout(&output).contains(&fill(LANDED, None, &bin)),
                "{shell:?}: {}",
                stdout(&output)
            );
        }
    }
}
