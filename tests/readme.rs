use std::fs;
use std::path::Path;
use std::process::Command;

use team_watch::launch;

const SECTIONS: [&str; 8] = [
    "Install",
    "Run",
    "SSH tunnel",
    "Flags",
    "Keys",
    "Data sources",
    "GitHub cost",
    "What it never does",
];

fn readme() -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md")).unwrap()
}

fn section(name: &str) -> String {
    let text = readme();
    let heading = format!("\n## {name}\n");
    let start = text
        .find(&heading)
        .unwrap_or_else(|| panic!("README has no `## {name}` section"))
        + heading.len();
    let end = text[start..]
        .find("\n## ")
        .map_or(text.len(), |i| start + i);
    text[start..end].to_string()
}

#[test]
fn the_readme_has_every_documented_section() {
    for name in SECTIONS {
        assert!(!section(name).trim().is_empty(), "`## {name}` is empty");
    }
}

#[test]
fn the_install_section_names_both_installers_and_the_command_they_run() {
    let install = section("Install");
    for needle in [
        "./install.sh",
        ".\\install.ps1",
        "cargo install --locked --path .",
        "https://rustup.rs",
    ] {
        assert!(install.contains(needle), "{needle:?} missing from Install");
    }
}

#[test]
fn the_flags_section_names_every_flag_the_binary_has() {
    let help = Command::new(env!("CARGO_BIN_EXE_team-watch"))
        .arg("--help")
        .output()
        .unwrap();
    let help = String::from_utf8(help.stdout).unwrap();
    let flags: Vec<&str> = help
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter(|word| word.starts_with("--") && word.len() > 2)
        .collect();
    assert!(flags.len() >= 4, "no flags found in --help: {help}");
    let documented = section("Flags");
    for flag in flags {
        assert!(documented.contains(flag), "{flag} missing from Flags");
    }
}

#[test]
fn the_tunnel_section_shows_the_line_the_launch_code_prints() {
    let plan = launch::plan(
        |name| (name == "SSH_CONNECTION").then(|| "10.0.0.1 5000 192.0.2.9 22".to_string()),
        7341,
        false,
    );
    let printed = plan
        .lines
        .iter()
        .find(|line| line.starts_with("ssh -L"))
        .expect("launch prints an ssh -L line under SSH");
    let template = printed
        .replace("7341", "<port>")
        .replace("192.0.2.9", "<host>");
    assert!(
        section("SSH tunnel").contains(&template),
        "{template:?} missing from SSH tunnel"
    );
}

#[test]
fn the_cost_section_states_the_call_budget() {
    let cost = section("GitHub cost");
    assert!(cost.contains("gh api graphql"));
    assert!(cost.contains("60 s"));
    assert!(cost.contains("per owner"));
}
