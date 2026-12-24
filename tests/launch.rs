use std::collections::BTreeMap;

use team_watch::launch::{plan, Plan};

const SSH: &str = "198.51.100.7 51234 198.51.100.9 22";

fn plan_with(vars: &[(&str, &str)], no_open: bool) -> Plan {
    let env: BTreeMap<String, String> = vars
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    plan(|name| env.get(name).cloned(), 7341, no_open)
}

const URL: &str = "http://127.0.0.1:7341";

#[test]
fn ssh_without_a_display_prints_the_tunnel_and_opens_nothing() {
    let plan = plan_with(&[("SSH_CONNECTION", SSH)], false);
    assert_eq!(
        plan.lines,
        [
            format!("team-watch on {URL}"),
            "ssh -L 7341:127.0.0.1:7341 198.51.100.9".to_string()
        ]
    );
    assert!(plan.open.is_none());
}

#[test]
fn ssh_with_a_display_prints_the_tunnel_and_opens_the_browser() {
    let plan = plan_with(&[("SSH_CONNECTION", SSH), ("DISPLAY", ":0")], false);
    assert_eq!(plan.lines.len(), 2);
    assert_eq!(
        plan.open.unwrap().args.last().map(String::as_str),
        Some(URL)
    );
}

#[test]
fn ssh_with_a_browser_variable_opens_that_browser() {
    let plan = plan_with(
        &[("SSH_CONNECTION", SSH), ("BROWSER", "/opt/b/my-browser")],
        false,
    );
    let opener = plan.open.unwrap();
    assert_eq!(opener.program, "/opt/b/my-browser");
    assert_eq!(opener.args, [URL]);
}

#[test]
fn no_open_prints_only_the_url_even_on_a_desktop() {
    let plan = plan_with(&[("DISPLAY", ":0"), ("BROWSER", "/opt/b/my-browser")], true);
    assert_eq!(plan.lines, [format!("team-watch on {URL}")]);
    assert!(plan.open.is_none());
}

#[test]
fn a_desktop_opens_the_url_without_the_tunnel_line() {
    let plan = plan_with(&[], false);
    assert_eq!(plan.lines, [format!("team-watch on {URL}")]);
    let opener = plan.open.unwrap();
    assert_eq!(opener.args.last().map(String::as_str), Some(URL));
}

#[test]
fn empty_variables_count_as_unset() {
    let plan = plan_with(
        &[("SSH_CONNECTION", SSH), ("DISPLAY", ""), ("BROWSER", "")],
        false,
    );
    assert!(plan.open.is_none());
    let desktop = plan_with(&[("SSH_CONNECTION", "")], false);
    assert_eq!(desktop.lines.len(), 1);
    assert!(desktop.open.is_some());
}

#[test]
fn a_host_field_that_is_not_an_ip_address_is_never_printed() {
    for field in [
        "$(touch${IFS}pwned)",
        "\u{1b}]0;x\u{7}",
        "example.invalid",
        "198.51.100.9;rm",
        "",
    ] {
        let connection = format!("198.51.100.7 51234 {field} 22");
        let plan = plan_with(&[("SSH_CONNECTION", &connection)], false);
        assert_eq!(
            plan.lines[1], "ssh -L 7341:127.0.0.1:7341 <host>",
            "{field:?}"
        );
    }
}

#[test]
fn an_ipv6_server_address_is_printed_as_parsed() {
    let plan = plan_with(
        &[("SSH_CONNECTION", "2001:db8::7 51234 2001:db8::9 22")],
        false,
    );
    assert_eq!(plan.lines[1], "ssh -L 7341:127.0.0.1:7341 2001:db8::9");
}

#[test]
fn an_unreadable_ssh_connection_names_a_placeholder_host() {
    let plan = plan_with(&[("SSH_CONNECTION", "garbage")], false);
    assert_eq!(plan.lines[1], "ssh -L 7341:127.0.0.1:7341 <host>");
}

#[cfg(unix)]
mod unix {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use team_watch::launch::{open, Opener};

    fn opener_script(dir: &std::path::Path, name: &str) -> Opener {
        let path = dir.join(name);
        let marker = dir.join("opened");
        fs::write(
            &path,
            format!("#!/bin/bash\necho \"$1\" > '{}'\n", marker.display()),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        Opener {
            program: path.to_string_lossy().into_owned(),
            args: vec!["http://127.0.0.1:7341".into()],
        }
    }

    #[test]
    fn the_opener_runs_with_the_url_and_never_through_a_shell() {
        let dir = tempfile::tempdir().unwrap();
        let odd = dir.path().join("my browser; touch pwned $(touch pwned)");
        fs::create_dir(&odd).unwrap();
        let opener = opener_script(&odd, "open it");
        assert!(open(&opener).unwrap().wait().unwrap().success());
        assert_eq!(
            fs::read_to_string(odd.join("opened")).unwrap(),
            "http://127.0.0.1:7341\n"
        );
        assert!(!odd.join("pwned").exists());
    }

    #[test]
    fn a_missing_opener_is_an_error_naming_it() {
        let opener = Opener {
            program: "/nonexistent/team-watch-browser".into(),
            args: vec![],
        };
        let error = open(&opener).unwrap_err().to_string();
        assert!(error.contains("/nonexistent/team-watch-browser"), "{error}");
    }
}
