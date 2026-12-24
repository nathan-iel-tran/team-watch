use std::fs;
use std::path::Path;

const INSTALLERS: [&str; 2] = ["install.sh", "install.ps1"];
const INSTALL_COMMAND: &str = "cargo install --locked --path .";
const MISSING_CARGO: &str = "team-watch install: cargo not found. Install Rust from https://rustup.rs, open a new terminal, then run this installer again.";
const LANDED: &str =
    "team-watch installed in $bin (cargo's default; an install.root in your cargo config moves it).";
const NOT_ON_PATH: &str = "team-watch is not on your PATH. Add $bin to it.";
const RUN_HINT: &str = "Run team-watch to start it, or team-watch --help for the flags.";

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
        for line in [LANDED, NOT_ON_PATH, RUN_HINT, probe] {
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
fn install_sh_is_strict_bash_that_finds_its_own_directory() {
    let text = read("install.sh");
    assert_eq!(text.lines().next(), Some("#!/bin/bash"));
    assert!(text.lines().any(|line| line == "set -eu"));
    assert!(text.contains("BASH_SOURCE"));
}

#[test]
fn install_ps1_is_strict_and_finds_its_own_directory() {
    let text = read("install.ps1");
    assert!(text.contains("Set-StrictMode -Version Latest"));
    assert!(text.contains("$ErrorActionPreference = 'Stop'"));
    assert!(text.contains("$PSScriptRoot"));
    assert!(
        text.contains("Pop-Location"),
        "the caller's directory is restored"
    );
    assert!(
        text.contains("$LASTEXITCODE"),
        "a failed cargo fails the script"
    );
}

#[cfg(unix)]
mod run {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::process::{Command, Output};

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

        fn log(&self) -> PathBuf {
            self.fake.path().join("cargo.log")
        }

        fn fake_cargo(&self, status: i32) {
            let cargo = self.fake.path().join("cargo");
            fs::write(
                &cargo,
                format!(
                    "#!/bin/bash\necho \"$PWD|$*\" >> '{}'\nexit {status}\n",
                    self.log().display()
                ),
            )
            .unwrap();
            fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
        }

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

        fn relative(&self, path: &[&Path]) -> Command {
            let mut bash = Command::new("/bin/bash");
            bash.arg("install.sh");
            self.configure(bash, root(), path)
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

    fn stdout(output: &Output) -> String {
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    fn stderr(output: &Output) -> String {
        String::from_utf8_lossy(&output.stderr).into_owned()
    }

    fn repo_root() -> PathBuf {
        fs::canonicalize(root()).unwrap()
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
    fn it_says_where_the_binary_landed_and_how_to_run_it() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        let output = sandbox.command(&[sandbox.fake.path()]).output().unwrap();
        let bin = sandbox.cargo_home.path().join("bin");
        let out = stdout(&output);
        assert!(out.contains(&bin.display().to_string()), "{out}");
        assert!(
            out.contains(&NOT_ON_PATH.replace("$bin", &bin.display().to_string())),
            "{out}"
        );
        assert!(out.trim_end().ends_with(RUN_HINT), "{out}");
    }

    #[test]
    fn it_does_not_nag_about_the_path_when_the_bin_directory_is_on_it() {
        let sandbox = Sandbox::new();
        sandbox.fake_cargo(0);
        let bin = sandbox.cargo_home.path().join("bin");
        fs::create_dir(&bin).unwrap();
        let tool = bin.join("team-watch");
        fs::write(&tool, "#!/bin/bash\n").unwrap();
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
        let output = sandbox
            .command(&[sandbox.fake.path(), &bin])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert!(!stdout(&output).contains("not on your PATH"));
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
        assert!(out.contains("/opt/tw-root/bin"), "{out}");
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
