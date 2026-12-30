use std::collections::BTreeMap;

use team_watch::launch::{plan, Opener, Plan};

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
fn the_chat_link_is_printed_even_with_no_opener_and_writes_nothing() {
    let mut quiet = plan_with(&[], true);
    let chat = quiet.chat_link("abc");
    assert_eq!(
        chat.line,
        format!("chat link (works once): {URL}/?chat=abc")
    );
    assert!(chat.failure.is_none());
    assert!(quiet.open.is_none());
    assert!(quiet.page_dir().is_none());
    assert_eq!(quiet.lines, [format!("team-watch on {URL}")]);
}

#[cfg(not(unix))]
#[test]
fn without_unix_the_opener_is_dropped_and_the_failure_says_unsupported() {
    let mut plan = plan_with(&[("BROWSER", "my-browser")], false);
    let chat = plan.chat_link("abc");
    assert_eq!(
        chat.failure.unwrap().kind(),
        std::io::ErrorKind::Unsupported
    );
    assert!(plan.open.is_none());
    assert_eq!(
        chat.line,
        format!("chat link (works once): {URL}/?chat=abc")
    );
}

#[cfg(unix)]
mod page {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use team_watch::launch::Opener;

    use super::{plan_with, URL};

    const LINK: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn the_opener_gets_a_private_page_that_redirects_and_never_the_link() {
        let runtime = tempfile::tempdir().unwrap();
        let env = [
            ("BROWSER", "my-browser"),
            ("XDG_RUNTIME_DIR", runtime.path().to_str().unwrap()),
        ];
        let mut plain = plan_with(&env, false);
        let plain_args = plain.open.take().unwrap().args;
        let mut plan = plan_with(&env, false);
        let chat = plan.chat_link(LINK);
        assert!(chat.failure.is_none(), "{:?}", chat.failure);
        let opener = plan.open.as_ref().unwrap();
        assert_eq!(opener.program, "my-browser");
        assert_eq!(opener.args.len(), 1);
        assert!(!opener.args[0].contains(LINK), "{:?}", opener.args);
        assert!(!opener.args[0].contains("chat="), "{:?}", opener.args);
        let file = PathBuf::from(&opener.args[0]);
        assert!(file.is_absolute());
        assert_eq!(file.file_name().unwrap(), "open.html");
        assert_eq!(mode(&file), 0o600);
        let dir = file.parent().unwrap();
        assert_eq!(mode(dir), 0o700);
        assert_eq!(dir.parent().unwrap(), runtime.path());
        assert_eq!(Some(dir), plan.page_dir());
        let name = dir.file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("team-watch-") && name.len() == "team-watch-".len() + 64);
        let body = fs::read_to_string(&file).unwrap();
        assert!(
            body.contains(&format!(
                "<meta http-equiv=\"refresh\" content=\"0;url={URL}/?chat={LINK}\">"
            )),
            "{body}"
        );
        assert!(!body.to_lowercase().contains("<script"), "{body}");
        assert_eq!(plain_args, [URL]);
        assert_eq!(
            chat.line,
            format!("chat link (works once): {URL}/?chat={LINK}")
        );
    }

    #[test]
    fn the_default_opener_keeps_its_leading_arguments_and_swaps_only_the_url() {
        let runtime = tempfile::tempdir().unwrap();
        let env = [("XDG_RUNTIME_DIR", runtime.path().to_str().unwrap())];
        let plain = plan_with(&env, false).open.unwrap();
        let mut plan = plan_with(&env, false);
        assert!(plan.chat_link(LINK).failure.is_none());
        let chat = plan.open.unwrap();
        assert_eq!(chat.program, plain.program);
        let last = plain.args.len() - 1;
        assert_eq!(chat.args[..last], plain.args[..last]);
        assert_eq!(chat.args.len(), plain.args.len());
        assert_ne!(chat.args[last], plain.args[last]);
    }

    #[test]
    fn two_launches_never_share_a_directory() {
        let runtime = tempfile::tempdir().unwrap();
        let env = [("XDG_RUNTIME_DIR", runtime.path().to_str().unwrap())];
        let mut first = plan_with(&env, false);
        let mut second = plan_with(&env, false);
        assert!(first.chat_link(LINK).failure.is_none());
        assert!(second.chat_link(LINK).failure.is_none());
        assert_ne!(first.page_dir(), second.page_dir());
    }

    #[test]
    fn without_a_runtime_directory_the_page_goes_under_tmpdir() {
        let tmp = tempfile::tempdir().unwrap();
        let tmp_text = tmp.path().to_str().unwrap();
        for env in [
            vec![("TMPDIR", tmp_text)],
            vec![("TMPDIR", tmp_text), ("XDG_RUNTIME_DIR", "")],
            vec![("TMPDIR", tmp_text), ("XDG_RUNTIME_DIR", "relative/run")],
        ] {
            let mut plan = plan_with(&env, false);
            assert!(plan.chat_link(LINK).failure.is_none(), "{env:?}");
            assert_eq!(
                plan.page_dir().unwrap().parent().unwrap(),
                tmp.path(),
                "{env:?}"
            );
        }
    }

    #[test]
    fn an_opener_with_no_arguments_gets_the_page_as_its_only_one() {
        let runtime = tempfile::tempdir().unwrap();
        let env = [("XDG_RUNTIME_DIR", runtime.path().to_str().unwrap())];
        let mut plan = plan_with(&env, false);
        plan.open = Some(Opener {
            program: "my-browser".to_string(),
            args: Vec::new(),
        });
        assert!(plan.chat_link(LINK).failure.is_none());
        let page = plan.page_dir().unwrap().join("open.html");
        assert_eq!(plan.open.unwrap().args, [page.to_str().unwrap()]);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_page_file_that_cannot_be_made_drops_the_opener_and_names_the_directory() {
        const DIR_NAME: usize = "/team-watch-".len() + 64;
        let base = tempfile::tempdir().unwrap();
        let mut runtime = base.path().to_path_buf();
        let wanted = libc::PATH_MAX as usize - DIR_NAME - "/open".len();
        let mut left = wanted - runtime.as_os_str().len();
        while left > 0 {
            let name = if left >= 202 { 100 } else { left - 1 };
            runtime.push("d".repeat(name));
            left -= name + 1;
        }
        fs::create_dir_all(&runtime).unwrap();
        let env = [
            ("BROWSER", "my-browser"),
            ("XDG_RUNTIME_DIR", runtime.to_str().unwrap()),
        ];
        let mut plan = plan_with(&env, false);
        let chat = plan.chat_link(LINK);
        let failure = chat.failure.unwrap().to_string();
        let made: Vec<PathBuf> = fs::read_dir(&runtime)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(made.len(), 1, "{made:?}");
        assert_eq!(mode(&made[0]), 0o700);
        assert_eq!(fs::read_dir(&made[0]).unwrap().count(), 0);
        assert!(
            failure.starts_with(&format!("cannot write a page into {}: ", made[0].display())),
            "{failure}"
        );
        assert!(!failure.contains(LINK), "{failure}");
        assert!(plan.open.is_none());
        assert!(plan.page_dir().is_none());
        assert_eq!(
            chat.line,
            format!("chat link (works once): {URL}/?chat={LINK}")
        );
    }

    #[test]
    fn a_relative_tmpdir_is_ignored_for_tmp() {
        let mut plan = plan_with(&[("TMPDIR", "relative/tmp")], false);
        assert!(plan.chat_link(LINK).failure.is_none());
        let dir = plan.page_dir().unwrap().to_path_buf();
        let parent = dir.parent().unwrap().to_path_buf();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(parent, Path::new("/tmp"));
    }

    #[test]
    fn a_page_that_cannot_be_written_drops_the_opener_and_keeps_the_link_line() {
        let runtime = tempfile::tempdir().unwrap();
        let missing = runtime.path().join("missing");
        let env = [
            ("BROWSER", "my-browser"),
            ("XDG_RUNTIME_DIR", missing.to_str().unwrap()),
        ];
        let mut plan = plan_with(&env, false);
        let chat = plan.chat_link(LINK);
        let failure = chat.failure.unwrap().to_string();
        assert!(
            failure.starts_with(&format!("cannot create {}/team-watch-", missing.display())),
            "{failure}"
        );
        assert!(!failure.contains(LINK), "{failure}");
        assert!(plan.open.is_none());
        assert!(plan.page_dir().is_none());
        assert_eq!(
            chat.line,
            format!("chat link (works once): {URL}/?chat={LINK}")
        );
        assert_eq!(fs::read_dir(runtime.path()).unwrap().count(), 0);
    }
}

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
fn the_default_opener_is_the_platform_program_run_directly_with_the_url_as_its_own_argument() {
    let expected = if cfg!(windows) {
        Opener {
            program: "rundll32".to_string(),
            args: vec!["url.dll,FileProtocolHandler".to_string(), URL.to_string()],
        }
    } else if cfg!(target_os = "macos") {
        Opener {
            program: "open".to_string(),
            args: vec![URL.to_string()],
        }
    } else {
        Opener {
            program: "xdg-open".to_string(),
            args: vec![URL.to_string()],
        }
    };
    let opener = plan_with(&[], false).open.unwrap();
    assert_eq!(opener, expected);
    for shell in ["sh", "bash", "cmd", "powershell"] {
        assert_ne!(opener.program, shell);
    }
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
    use std::path::Path;
    use std::process::Child;

    use team_watch::launch::{finish, open, Opener};

    use crate::common::fake;

    fn start(dir: &Path, name: &str, body: &str) -> (Opener, Child) {
        fake(dir, name, body);
        let opener = Opener {
            program: dir.join(name).to_string_lossy().into_owned(),
            args: vec!["http://127.0.0.1:7341".into()],
        };
        let child = open(&opener).unwrap();
        (opener, child)
    }

    #[test]
    fn the_opener_runs_with_the_url_and_never_through_a_shell() {
        let dir = tempfile::tempdir().unwrap();
        let odd = dir.path().join("my browser; touch pwned $(touch pwned)");
        fs::create_dir(&odd).unwrap();
        let marker = odd.join("opened");
        let (_, mut child) = start(
            &odd,
            "open it",
            &format!("echo \"$1\" > '{}'", marker.display()),
        );
        assert!(child.wait().unwrap().success());
        assert_eq!(
            fs::read_to_string(&marker).unwrap(),
            "http://127.0.0.1:7341\n"
        );
        assert!(!odd.join("pwned").exists());
    }

    #[test]
    fn the_opener_runs_in_its_own_process_group() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("pgid");
        let (_, mut child) = start(
            dir.path(),
            "record-group",
            &format!("ps -o pgid= -p $$ | tr -d ' ' > '{}'", marker.display()),
        );
        let pid = child.id();
        assert!(child.wait().unwrap().success());
        let recorded: u32 = fs::read_to_string(&marker).unwrap().trim().parse().unwrap();
        let ours = unsafe { libc::getpgrp() } as u32;
        assert_ne!(recorded, ours);
        assert_eq!(recorded, pid);
    }

    #[test]
    fn an_opener_that_exits_zero_reports_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (opener, child) = start(dir.path(), "fine", "exit 0");
        assert_eq!(finish(&opener.program, child), None);
    }

    #[test]
    fn an_opener_that_exits_non_zero_is_reported_with_its_name_and_status() {
        let dir = tempfile::tempdir().unwrap();
        let (opener, child) = start(dir.path(), "broken-browser", "exit 3");
        let report = finish(&opener.program, child).unwrap();
        assert!(report.contains("broken-browser"), "{report}");
        assert!(report.contains("exit status: 3"), "{report}");
        assert!(!report.contains("127.0.0.1"), "{report}");
    }

    #[test]
    fn an_opener_killed_by_a_signal_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let (opener, child) = start(dir.path(), "killed-browser", "kill -9 $$");
        let report = finish(&opener.program, child).unwrap();
        assert!(report.contains("killed-browser"), "{report}");
        assert!(report.contains("signal: 9"), "{report}");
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
