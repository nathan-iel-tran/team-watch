use std::fs;
#[cfg(target_os = "linux")]
use std::os::unix::ffi::OsStrExt;

#[cfg(target_os = "linux")]
use crate::chat::chatty_with;
use crate::chat::{chatty, refused, Chatty, TOKEN};
use crate::chat_runner::{start, Events};
use crate::server::{config, get, raw, start_with, Reply};

fn dirs_request(port: u16, headers: &[(&str, &str)]) -> Reply {
    let mut text = format!("GET /chat/dirs HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n");
    for (name, value) in headers {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    text.push_str("Connection: close\r\n\r\n");
    raw(port, text.as_bytes())
}

fn listed(c: &Chatty) -> Reply {
    dirs_request(c.run.port, &[("X-Team-Watch-Token", TOKEN)])
}

#[test]
fn dirs_lists_the_roots_subdirectories_sorted_without_files_or_dot_names() {
    let c = chatty();
    fs::create_dir(c.root.join("web")).unwrap();
    fs::create_dir(c.root.join(".cache")).unwrap();
    fs::write(c.root.join("notes.txt"), "x").unwrap();
    std::os::unix::fs::symlink(c.root.join("web"), c.root.join("alias")).unwrap();
    let reply = listed(&c);
    refused(&reply, 200, "dirs");
    let body: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(body["root"], c.root.to_str().unwrap());
    assert_eq!(body["dirs"], serde_json::json!(["alias", "app", "web"]));
    assert_eq!(body["truncated"], false);
}

#[test]
fn dirs_is_a_500_that_names_the_root_when_the_root_cannot_be_read() {
    let c = chatty();
    fs::remove_dir_all(&c.root).unwrap();
    let reply = listed(&c);
    refused(&reply, 500, "root gone");
    assert!(
        reply.body.contains("reading the chat root")
            && reply.body.contains(c.root.to_str().unwrap()),
        "{}",
        reply.body
    );
}

#[cfg(target_os = "linux")]
#[test]
fn dirs_leaves_out_a_directory_whose_name_is_not_utf8() {
    let c = chatty();
    let odd = std::ffi::OsStr::from_bytes(b"caf\xe9");
    fs::create_dir(c.root.join(odd)).unwrap();
    let reply = listed(&c);
    refused(&reply, 200, "dirs");
    let body: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(body["dirs"], serde_json::json!(["app"]));
}

#[cfg(target_os = "linux")]
#[test]
fn dirs_is_a_500_when_the_root_path_is_not_utf8() {
    let parent = tempfile::tempdir().unwrap();
    let odd = parent
        .path()
        .canonicalize()
        .unwrap()
        .join(std::ffi::OsStr::from_bytes(b"root\xe9"));
    fs::create_dir(&odd).unwrap();
    let wanted = odd.clone();
    let c = chatty_with(move |config| {
        config.chat = Some(team_watch::chat::Chat {
            token: TOKEN.to_string(),
            root: wanted,
        });
    });
    let reply = listed(&c);
    refused(&reply, 500, "root not utf-8");
    assert!(
        reply.body.contains("listing the chat root"),
        "{}",
        reply.body
    );
}

#[test]
fn dirs_stops_at_500_names_and_says_so() {
    let c = chatty();
    for n in 0..501 {
        fs::create_dir(c.root.join(format!("d{n:03}"))).unwrap();
    }
    let body: serde_json::Value = serde_json::from_str(&listed(&c).body).unwrap();
    assert_eq!(body["dirs"].as_array().unwrap().len(), 500);
    assert_eq!(body["truncated"], true);
}

#[test]
fn dirs_needs_exactly_one_right_token_and_a_right_host() {
    let c = chatty();
    let port = c.run.port;
    let wrong = "f".repeat(64);
    let cases: [(&str, Vec<(&str, &str)>); 4] = [
        ("missing", vec![]),
        ("wrong", vec![("X-Team-Watch-Token", wrong.as_str())]),
        ("prefix", vec![("X-Team-Watch-Token", &TOKEN[..63])]),
        (
            "repeated",
            vec![("X-Team-Watch-Token", TOKEN), ("X-Team-Watch-Token", TOKEN)],
        ),
    ];
    for (what, headers) in cases {
        let reply = dirs_request(port, &headers);
        refused(&reply, 403, what);
        assert!(!reply.body.contains("app"), "{what}: {}", reply.body);
    }
    let foreign = raw(
        port,
        format!("GET /chat/dirs HTTP/1.1\r\nHost: attacker.example\r\nX-Team-Watch-Token: {TOKEN}\r\nConnection: close\r\n\r\n").as_bytes(),
    );
    refused(&foreign, 421, "foreign host");
}

#[test]
fn without_the_flag_the_chat_page_files_and_dirs_are_404_and_the_page_links_none() {
    let run = start_with(config());
    for path in ["/chat/dirs", "/chat.js", "/chat.css"] {
        refused(&get(run.port, path), 404, path);
    }
    let page = get(run.port, "/");
    assert!(!page.body.contains("chat.js") && !page.body.contains("chat.css"));
}

#[test]
fn with_the_flag_the_page_links_its_chat_files_and_serves_them() {
    let c = chatty();
    let page = get(c.run.port, "/");
    let css = page
        .body
        .find(r#"<link rel="stylesheet" href="/chat.css">"#);
    let chat = page.body.find(r#"<script src="/chat.js"></script>"#);
    let app = page.body.find(r#"<script src="/app.js"></script>"#);
    assert!(
        css.is_some() && chat.is_some() && app.is_some(),
        "{}",
        page.body
    );
    assert!(chat < app, "chat.js must load before app.js");
    let js = get(c.run.port, "/chat.js");
    refused(&js, 200, "chat.js");
    assert_eq!(
        js.header("Content-Type"),
        Some("text/javascript; charset=utf-8")
    );
    let style = get(c.run.port, "/chat.css");
    refused(&style, 200, "chat.css");
    assert_eq!(
        style.header("Content-Type"),
        Some("text/css; charset=utf-8")
    );
    assert!(!js.body.contains(TOKEN) && !style.body.contains(TOKEN));
}

#[test]
fn after_stop_all_a_start_is_503_and_no_child_runs() {
    let c = chatty();
    c.run.server.turns().stop_all();
    let reply = start(&c, None);
    refused(&reply, 503, "start during shutdown");
    assert!(!c.bin.path().join("calls.log").exists());
}

#[test]
fn a_turn_no_longer_counts_once_its_exit_event_is_out() {
    let c = chatty();
    let turns = c.run.server.turns();
    let mut events = Events::open(c.run.port, "/events", "");
    for round in 0..40 {
        refused(&start(&c, None), 200, "start");
        events.until_exits(1);
        assert_eq!(turns.running(), 0, "round {round}");
    }
}
