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
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md"))
        .unwrap()
        .replace("\r\n", "\n")
}

fn section_in(text: &str, name: &str) -> String {
    let text = text.replace("\r\n", "\n");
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

fn section(name: &str) -> String {
    section_in(&readme(), name)
}

#[test]
fn a_crlf_checkout_has_the_same_sections() {
    let lf = readme().replace("\r\n", "\n");
    let crlf = lf.replace('\n', "\r\n");
    for name in SECTIONS {
        assert_eq!(section_in(&crlf, name), section_in(&lf, name), "{name}");
    }
}

#[test]
fn the_readme_holds_no_statement_the_code_has_outgrown() {
    let text = readme();
    for stale in [
        "terminal view",
        "only the scaffold is merged",
        "planned v1",
        "Sources and model are built",
        "newest librarian and miner JSON",
        "Groups 1 to 6",
        "is a change in that repo",
    ] {
        assert!(!text.contains(stale), "README still says {stale:?}");
    }
}

#[test]
fn the_diagrams_hold_no_statement_the_code_has_outgrown() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/diagrams");
    let mut checked = 0;
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        for stale in [
            "TEAM_STATE_DIR JSON",
            "planned v1",
            "PLANNED V1",
            "only the scaffold",
            "ONLY THE SCAFFOLD",
        ] {
            assert!(!text.contains(stale), "{path:?} still says {stale:?}");
        }
        checked += 1;
    }
    assert!(checked >= 4, "two svg and two html sources");
}

#[test]
fn the_development_section_says_how_the_powershell_tests_run() {
    let development = section("Development");
    for needle in ["pwsh", "TEAM_WATCH_REQUIRE_PWSH", "--nocapture"] {
        assert!(
            development.contains(needle),
            "{needle:?} missing from Development"
        );
    }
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
        "powershell -ExecutionPolicy Bypass -File .\\install.ps1",
        "pwsh -File .\\install.ps1",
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
