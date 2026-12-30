use std::fs;
#[cfg(target_os = "linux")]
use std::os::unix::ffi::OsStrExt;

#[cfg(target_os = "linux")]
use crate::chat::chatty_with;
#[cfg(target_os = "linux")]
use crate::chat::LINK;
use crate::chat::{chatty, cookie, refused, Chatty, TOKEN};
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
    dirs_request(c.run.port, &[("Cookie", &cookie(TOKEN))])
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
        config.chat = Some(team_watch::chat::Chat::new(
            wanted,
            LINK.to_string(),
            TOKEN.to_string(),
        ));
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
fn dirs_needs_exactly_one_right_cookie_and_a_right_host() {
    let c = chatty();
    let port = c.run.port;
    let wrong = cookie(&"f".repeat(64));
    let prefix = cookie(&TOKEN[..63]);
    let twice = format!("{}; {}", cookie(TOKEN), cookie(TOKEN));
    let old = [("X-Team-Watch-Token", TOKEN)];
    let cases: [(&str, Vec<(&str, &str)>); 5] = [
        ("missing", vec![]),
        ("wrong", vec![("Cookie", wrong.as_str())]),
        ("prefix", vec![("Cookie", prefix.as_str())]),
        ("repeated", vec![("Cookie", twice.as_str())]),
        ("the old header", old.to_vec()),
    ];
    for (what, headers) in cases {
        let reply = dirs_request(port, &headers);
        refused(&reply, 401, what);
        assert!(!reply.body.contains("app"), "{what}: {}", reply.body);
    }
    let foreign = raw(
        port,
        format!("GET /chat/dirs HTTP/1.1\r\nHost: attacker.example\r\nCookie: {}\r\nConnection: close\r\n\r\n", cookie(TOKEN)).as_bytes(),
    );
    refused(&foreign, 421, "foreign host");
}

#[test]
fn dirs_leaves_out_a_symlink_that_leaves_the_root_and_lists_one_that_stays() {
    let c = chatty();
    std::os::unix::fs::symlink(&c.outside, c.root.join("escape")).unwrap();
    std::os::unix::fs::symlink(c.outside.join("secret"), c.root.join("escape-deep")).unwrap();
    std::os::unix::fs::symlink(c.root.join("app"), c.root.join("inside")).unwrap();
    std::os::unix::fs::symlink(c.root.join("gone"), c.root.join("dangling")).unwrap();
    std::os::unix::fs::symlink(c.root.join("loop-b"), c.root.join("loop-a")).unwrap();
    std::os::unix::fs::symlink(c.root.join("loop-a"), c.root.join("loop-b")).unwrap();
    fs::write(c.root.join("plain.txt"), "x").unwrap();
    std::os::unix::fs::symlink(c.root.join("plain.txt"), c.root.join("to-file")).unwrap();
    std::os::unix::fs::symlink(c.root.join("plain.txt/sub"), c.root.join("through-file")).unwrap();
    let body: serde_json::Value = serde_json::from_str(&listed(&c).body).unwrap();
    assert_eq!(body["dirs"], serde_json::json!(["app", "inside"]));
}

#[cfg(target_os = "linux")]
#[test]
fn dirs_is_a_500_naming_an_entry_it_cannot_examine() {
    use std::os::unix::fs::PermissionsExt;
    let c = chatty();
    let shut = c.root.join("shut");
    fs::create_dir(&shut).unwrap();
    fs::create_dir(shut.join("inner")).unwrap();
    std::os::unix::fs::symlink(shut.join("inner"), c.root.join("through")).unwrap();
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o000)).unwrap();
    let reply = listed(&c);
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o755)).unwrap();
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    refused(&reply, 500, "unreadable entry");
    assert!(reply.body.contains("through"), "{}", reply.body);
}

#[test]
fn the_chat_routes_and_the_event_stream_refuse_a_client_without_the_cookie() {
    let c = chatty();
    let port = c.run.port;
    let origin = format!("Origin: http://127.0.0.1:{port}\r\n");
    let post = |target: &str, body: &str| {
        raw(
            port,
            format!(
                "POST {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{origin}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .as_bytes(),
        )
    };
    let start = serde_json::json!({"path": c.root.join("app"), "prompt": "hi"}).to_string();
    for (target, body) in [
        ("/chat", start.as_str()),
        ("/chat/stop", r#"{"turn":"t1"}"#),
    ] {
        refused(&post(target, body), 401, target);
    }
    refused(&dirs_request(port, &[]), 401, "/chat/dirs");
    refused(
        &dirs_request_to(port, "/chat/turns", &[]),
        401,
        "/chat/turns",
    );
    assert!(!c.bin.path().join("calls.log").exists());
    assert_eq!(c.run.server.turns().running(), 0);
}

pub(crate) fn dirs_request_to(port: u16, target: &str, headers: &[(&str, &str)]) -> Reply {
    let mut text = format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n");
    for (name, value) in headers {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    text.push_str("Connection: close\r\n\r\n");
    raw(port, text.as_bytes())
}

#[test]
fn an_event_stream_without_the_cookie_gets_the_board_and_no_chat_frame() {
    use std::io::{Read, Write};
    let c = chatty();
    refused(&start(&c, None), 200, "start");
    Events::open(c.run.port, "/events", "").until_exits(1);
    let read_all = |cookie_line: &str| {
        let mut stream = crate::server::connect(c.run.port);
        stream
            .set_read_timeout(Some(std::time::Duration::from_millis(500)))
            .unwrap();
        let request = format!(
            "GET /events HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{cookie_line}Connection: close\r\n\r\n",
            c.run.port
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut seen = Vec::new();
        let mut chunk = [0u8; 4096];
        let until = std::time::Instant::now() + std::time::Duration::from_millis(500);
        while std::time::Instant::now() < until {
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => seen.extend_from_slice(&chunk[..n]),
            }
        }
        String::from_utf8_lossy(&seen).into_owned()
    };
    let bare = read_all("");
    assert!(bare.contains("event: model"), "{bare}");
    assert!(!bare.contains("event: chat"), "{bare}");
    assert!(!bare.contains("sess-abc"), "{bare}");
    let wrong = read_all(&format!("Cookie: {}\r\n", cookie(&"0".repeat(64))));
    assert!(!wrong.contains("event: chat"), "{wrong}");
    let right = read_all(&format!("Cookie: {}\r\n", cookie(TOKEN)));
    assert!(right.contains("event: chat"), "{right}");
}

#[test]
fn a_stream_that_gains_the_cookie_later_replays_what_it_missed() {
    let c = chatty();
    refused(&start(&c, None), 200, "start");
    c.idle();
    let mut events = Events::open(c.run.port, "/events", "Last-Event-ID: 3\r\n");
    let frames = events.until_exits(1);
    let ids: Vec<u64> = frames
        .iter()
        .filter(|f| f.kind() != "model")
        .map(|f| f.id())
        .collect();
    assert_eq!(ids, [4, 5, 6, 7]);
}

#[test]
fn without_the_flag_the_chat_page_files_and_dirs_are_404_and_the_page_links_none() {
    let run = start_with(config());
    for path in ["/chat/dirs", "/chat/turns", "/chat.js", "/chat.css"] {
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
