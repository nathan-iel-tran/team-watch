use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::io::{BufReader, Read, Write};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use team_watch::chat::{self, Chat};
use team_watch::runner::Runner;

use crate::common::fake;
use crate::server::{config, connect, raw, read_head, start_with, Reply, Running};

pub(crate) const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
pub(crate) const LINK: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

pub(crate) fn cookie_named(session: &str, value: &str) -> String {
    format!("{}_{}={value}", chat::COOKIE, &session[..8])
}

pub(crate) fn cookie(value: &str) -> String {
    cookie_named(TOKEN, value)
}

pub(crate) const STREAM: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/claude-stream.jsonl"
);

pub(crate) const REPLAY: &str = r#"dir="$(dirname "$0")"
{ echo "ARGS: $*"; echo "CWD: $(pwd -P)"; echo "STDIN: $(cat)"; } >> "$dir/calls.log"
cat "$STREAM""#;

pub(crate) struct Chatty {
    pub(crate) run: Running,
    pub(crate) root: PathBuf,
    pub(crate) outside: PathBuf,
    pub(crate) bin: tempfile::TempDir,
    _dirs: (tempfile::TempDir, tempfile::TempDir),
}

impl Drop for Chatty {
    fn drop(&mut self) {
        self.run.server.turns().stop_all();
    }
}

impl Chatty {
    pub(crate) fn claude(&self, body: &str) {
        fake(self.bin.path(), "claude", body);
    }

    pub(crate) fn idle(&self) {
        let turns = self.run.server.turns();
        for _ in 0..500 {
            if turns.present() == 0 {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("a turn is still running");
    }
}

pub(crate) fn chatty_with(tune: impl FnOnce(&mut team_watch::server::Config)) -> Chatty {
    let (root_dir, outside_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let bin = tempfile::tempdir().unwrap();
    fake(
        bin.path(),
        "claude",
        &format!("STREAM={STREAM:?}\n{REPLAY}"),
    );
    let root = root_dir.path().canonicalize().unwrap();
    let outside = outside_dir.path().canonicalize().unwrap();
    fs::create_dir(root.join("app")).unwrap();
    fs::create_dir(outside.join("secret")).unwrap();
    let mut config = config();
    config.chat = Some(Chat::new(root.clone(), LINK.to_string(), TOKEN.to_string()));
    config.runner = Runner::new().with_path_prefix(bin.path()).unwrap();
    tune(&mut config);
    Chatty {
        run: start_with(config),
        root,
        outside,
        bin,
        _dirs: (root_dir, outside_dir),
    }
}

pub(crate) fn chatty() -> Chatty {
    chatty_with(|_| {})
}

pub(crate) struct Req {
    method: &'static str,
    target: &'static str,
    headers: Vec<(String, String)>,
    pub(crate) body: String,
    length: Option<String>,
}

impl Req {
    pub(crate) fn to(c: &Chatty, target: &'static str, body: &str) -> Self {
        Self::at(c.run.port, target, body)
    }

    pub(crate) fn at(port: u16, target: &'static str, body: &str) -> Self {
        Self {
            method: "POST",
            target,
            headers: vec![
                ("Host".into(), format!("127.0.0.1:{port}")),
                ("Origin".into(), format!("http://127.0.0.1:{port}")),
                ("Cookie".into(), cookie(TOKEN)),
                ("Content-Type".into(), "application/json".into()),
            ],
            body: body.to_string(),
            length: None,
        }
    }

    pub(crate) fn start(c: &Chatty, body: &str) -> Self {
        Self::to(c, "/chat", body)
    }

    pub(crate) fn stop(c: &Chatty, body: &str) -> Self {
        Self::to(c, "/chat/stop", body)
    }

    pub(crate) fn without(mut self, name: &str) -> Self {
        self.headers.retain(|(k, _)| !k.eq_ignore_ascii_case(name));
        self
    }

    pub(crate) fn with(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub(crate) fn set(self, name: &str, value: &str) -> Self {
        self.without(name).with(name, value)
    }

    pub(crate) fn length(mut self, length: &str) -> Self {
        self.length = Some(length.into());
        self
    }

    pub(crate) fn head(&self) -> String {
        let mut out = format!("{} {} HTTP/1.1\r\n", self.method, self.target);
        for (name, value) in &self.headers {
            out.push_str(&format!("{name}: {value}\r\n"));
        }
        let length = self
            .length
            .clone()
            .unwrap_or_else(|| self.body.len().to_string());
        if length != "none" {
            out.push_str(&format!("Content-Length: {length}\r\n"));
        }
        out.push_str("Connection: close\r\n\r\n");
        out
    }

    pub(crate) fn send(&self, port: u16) -> Reply {
        let sends_body = self.length.is_none() || self.length.as_deref() == Some("none");
        let mut bytes = self.head().into_bytes();
        if sends_body {
            bytes.extend_from_slice(self.body.as_bytes());
        }
        raw(port, &bytes)
    }
}

pub(crate) fn body(path: &Path) -> String {
    serde_json::json!({"path": path, "prompt": "hello"}).to_string()
}

pub(crate) fn refused(reply: &Reply, status: u16, what: &str) {
    assert_eq!(reply.status, status, "{what}: {}", reply.body);
    reply.assert_hardened(what);
}

#[test]
fn a_valid_start_passes_every_check_and_starts_a_turn() {
    let c = chatty();
    let reply = Req::start(&c, &body(&c.root.join("app"))).send(c.run.port);
    refused(&reply, 200, "valid start");
}

#[test]
fn a_valid_stop_for_a_session_that_is_not_running_is_404() {
    let c = chatty();
    let reply = Req::stop(&c, r#"{"session_id":"abc-123_X"}"#).send(c.run.port);
    refused(&reply, 404, "valid stop");
}

#[test]
fn without_the_flag_every_post_is_405_with_allow_get_and_the_page_has_no_token() {
    let run = start_with(config());
    let port = run.port;
    let page = crate::server::get(port, "/");
    assert_eq!(page.status, 200);
    assert!(!page.body.contains("team-watch-chat"));
    let reference = Req::at(port, "/nothing", "{}").send(port);
    for target in ["/chat", "/chat/stop"] {
        let reply = Req::at(port, target, r#"{"session_id":"a"}"#).send(port);
        refused(&reply, 405, target);
        assert_eq!(reply.header("Allow"), Some("GET"), "{target}");
        assert_eq!(reply.headers, reference.headers, "{target}");
        assert_eq!(reply.body, reference.body, "{target}");
    }
    assert_eq!(crate::server::get(port, "/chat").status, 404);
}

#[test]
fn with_the_flag_a_get_or_other_method_on_a_chat_route_is_405_allow_post() {
    let c = chatty();
    for target in ["/chat", "/chat/stop"] {
        for method in ["GET", "PUT", "DELETE", "PATCH"] {
            let mut req = Req::to(&c, target, "");
            req.method = method;
            req.length = Some("none".into());
            let reply = req.send(c.run.port);
            refused(&reply, 405, &format!("{method} {target}"));
            assert_eq!(reply.header("Allow"), Some("POST"), "{method} {target}");
        }
    }
}

#[test]
fn a_post_to_any_other_path_is_still_405_allow_get_with_the_flag() {
    let c = chatty();
    for target in ["/", "/model", "/events", "/chat/other", "/chat/"] {
        let reply = Req::to(&c, target, "{}").send(c.run.port);
        refused(&reply, 405, target);
        assert_eq!(reply.header("Allow"), Some("GET"), "{target}");
    }
}

#[test]
fn the_host_check_comes_first() {
    let c = chatty();
    let good = body(&c.root.join("app"));
    for host in ["evil.example", "127.0.0.1:1"] {
        let reply = Req::start(&c, &good).set("Host", host).send(c.run.port);
        refused(&reply, 421, host);
    }
    let reply = Req::start(&c, &good).without("Host").send(c.run.port);
    refused(&reply, 421, "no host");
    let reply = Req::start(&c, &good)
        .with("Host", &format!("127.0.0.1:{}", c.run.port))
        .send(c.run.port);
    refused(&reply, 421, "two hosts");
}

#[test]
fn localhost_is_an_accepted_host_and_origin() {
    let c = chatty();
    let port = c.run.port;
    let reply = Req::start(&c, &body(&c.root))
        .set("Host", &format!("localhost:{port}"))
        .set("Origin", &format!("http://localhost:{port}"))
        .send(port);
    refused(&reply, 200, "localhost");
}

#[test]
fn a_bad_origin_is_403() {
    let c = chatty();
    let port = c.run.port;
    let good = body(&c.root.join("app"));
    let other = port.wrapping_add(1);
    let bad = [
        "null".to_string(),
        "https://attacker.example".to_string(),
        format!("https://127.0.0.1:{port}"),
        format!("http://127.0.0.1:{other}"),
        format!("http://127.0.0.1:{port}/"),
        format!("http://127.0.0.1:{port}.evil.example"),
        format!("http://evil.example:{port}"),
        format!("HTTP://127.0.0.1:{port}"),
        "http://127.0.0.1".to_string(),
        String::new(),
    ];
    for origin in bad {
        let reply = Req::start(&c, &good).set("Origin", &origin).send(port);
        refused(&reply, 403, &format!("origin {origin:?}"));
    }
    let missing = Req::start(&c, &good).without("Origin").send(port);
    refused(&missing, 403, "no origin");
    let twice = Req::start(&c, &good)
        .with("Origin", &format!("http://127.0.0.1:{port}"))
        .send(port);
    refused(&twice, 403, "two origins");
}

#[test]
fn a_bad_cookie_is_401() {
    let c = chatty();
    let good = body(&c.root.join("app"));
    let longer = format!("{TOKEN}0");
    let shouted = TOKEN.to_uppercase();
    let bad = [&TOKEN[..63], &TOKEN[..32], "", "x", &longer, &shouted, LINK];
    for value in bad {
        let reply = Req::start(&c, &good)
            .set("Cookie", &cookie(value))
            .send(c.run.port);
        refused(&reply, 401, &format!("cookie {value:?}"));
    }
    let missing = Req::start(&c, &good).without("Cookie").send(c.run.port);
    refused(&missing, 401, "no cookie");
    let other_name = Req::start(&c, &good)
        .set("Cookie", &format!("other={TOKEN}"))
        .send(c.run.port);
    refused(&other_name, 401, "another cookie name");
    let twice = Req::start(&c, &good)
        .set("Cookie", &format!("{}; {}", cookie(TOKEN), cookie(TOKEN)))
        .send(c.run.port);
    refused(&twice, 401, "two cookies of the name");
    let old_header = Req::start(&c, &good)
        .without("Cookie")
        .with("X-Team-Watch-Token", TOKEN)
        .send(c.run.port);
    refused(&old_header, 401, "the old header is not read");
    let among_others = Req::start(&c, &good)
        .set("Cookie", &format!("a=b; {}; c=d", cookie(TOKEN)))
        .send(c.run.port);
    refused(&among_others, 200, "other cookies beside ours");
    c.idle();
    let split = Req::start(&c, &good)
        .set("Cookie", "a=b")
        .with("Cookie", &cookie(TOKEN))
        .send(c.run.port);
    refused(&split, 200, "cookie headers are joined");
}

#[test]
fn a_content_type_other_than_json_is_415() {
    let c = chatty();
    let good = body(&c.root.join("app"));
    for kind in [
        "text/plain",
        "application/x-www-form-urlencoded",
        "multipart/form-data; boundary=x",
        "application/jsonx",
        "application/json; charset=latin1",
        "application/json; boundary=x",
        "text/json",
        "",
    ] {
        let reply = Req::start(&c, &good)
            .set("Content-Type", kind)
            .send(c.run.port);
        refused(&reply, 415, &format!("type {kind:?}"));
    }
    let missing = Req::start(&c, &good)
        .without("Content-Type")
        .send(c.run.port);
    refused(&missing, 415, "no type");
    let twice = Req::start(&c, &good)
        .with("Content-Type", "application/json")
        .send(c.run.port);
    refused(&twice, 415, "two types");
    for kind in [
        "application/json; charset=utf-8",
        "Application/JSON",
        "application/json;charset=UTF-8",
    ] {
        let reply = Req::start(&c, &good)
            .set("Content-Type", kind)
            .send(c.run.port);
        refused(&reply, 200, kind);
        c.idle();
    }
}

#[test]
fn origin_is_checked_before_token_before_type_before_length() {
    let c = chatty();
    let port = c.run.port;
    let worst = Req::start(&c, "x")
        .set("Origin", "null")
        .set("Cookie", "none")
        .set("Content-Type", "text/plain")
        .length("99999");
    refused(&worst.send(port), 403, "origin first");
    let worst = Req::start(&c, "x")
        .set("Cookie", "none")
        .set("Content-Type", "text/plain")
        .length("99999");
    refused(&worst.send(port), 401, "cookie second");
    let worst = Req::start(&c, "x")
        .set("Content-Type", "text/plain")
        .length("99999");
    refused(&worst.send(port), 415, "type third");
}

#[test]
fn a_missing_or_empty_body_is_400() {
    let c = chatty();
    let missing = Req::start(&c, "").length("none").send(c.run.port);
    refused(&missing, 400, "no length");
    let empty = Req::start(&c, "").send(c.run.port);
    refused(&empty, 400, "length 0");
}

#[test]
fn a_body_over_64_kib_is_413_and_never_read() {
    let c = chatty();
    for length in ["65537", "1000000", "99999999999999999"] {
        let reply = Req::start(&c, "").length(length).send(c.run.port);
        refused(&reply, 413, length);
    }
}

#[test]
fn an_over_cap_body_that_is_a_valid_start_is_413_and_starts_nothing() {
    let c = chatty();
    let path = c.root.join("app");
    let head = serde_json::json!({"path": path, "prompt": "go"}).to_string();
    let padded = format!("{head}{}", " ".repeat(chat::MAX_BODY + 1 - head.len()));
    assert_eq!(padded.len(), chat::MAX_BODY + 1);
    let reply = Req::start(&c, &padded).send(c.run.port);
    refused(&reply, 413, "over-cap body");
    thread::sleep(Duration::from_millis(300));
    assert_eq!(c.run.server.turns().running(), 0);
    assert_eq!(c.run.shared.chat_since(None).1, 0);
    assert!(!c.bin.path().join("calls.log").exists());
}

#[test]
fn the_body_read_shares_the_heads_deadline() {
    let c = chatty_with(|config| config.head_deadline = Duration::from_millis(800));
    let req = Req::start(&c, &body(&c.root.join("app")));
    let head = req.head();
    let (first, second) = head.split_at(20);
    let mut stream = connect(c.run.port);
    let begun = std::time::Instant::now();
    stream.write_all(first.as_bytes()).unwrap();
    thread::sleep(Duration::from_millis(500));
    stream.write_all(second.as_bytes()).unwrap();
    stream.write_all(&req.body.as_bytes()[..10]).unwrap();
    let mut reader = BufReader::new(stream);
    let mut reply = read_head(&mut reader);
    reader.read_to_string(&mut reply.body).unwrap();
    refused(&reply, 408, "stalled body");
    assert!(
        begun.elapsed() < Duration::from_millis(1150),
        "{:?}",
        begun.elapsed()
    );
}

#[test]
fn a_body_of_exactly_64_kib_is_accepted() {
    let c = chatty();
    let path = c.root.join("app");
    let head = serde_json::json!({"path": path, "prompt": ""}).to_string();
    let fill = chat::MAX_BODY - head.len();
    let text = serde_json::json!({"path": path, "prompt": "p".repeat(fill)}).to_string();
    assert_eq!(text.len(), chat::MAX_BODY);
    let reply = Req::start(&c, &text).send(c.run.port);
    refused(&reply, 200, "exactly 64 KiB");
}

#[test]
fn a_body_arriving_in_pieces_is_assembled() {
    let c = chatty();
    let req = Req::start(&c, &body(&c.root.join("app")));
    let mut stream = connect(c.run.port);
    stream.write_all(req.head().as_bytes()).unwrap();
    thread::sleep(Duration::from_millis(60));
    let (first, second) = req.body.split_at(10);
    stream.write_all(first.as_bytes()).unwrap();
    thread::sleep(Duration::from_millis(60));
    stream.write_all(second.as_bytes()).unwrap();
    let mut reader = BufReader::new(stream);
    let reply = read_head(&mut reader);
    assert_eq!(reply.status, 200);
}

#[test]
fn a_body_that_stops_short_is_400_when_the_client_leaves() {
    let c = chatty();
    let req = Req::start(&c, &body(&c.root.join("app")));
    let mut stream = connect(c.run.port);
    stream.write_all(req.head().as_bytes()).unwrap();
    stream.write_all(&req.body.as_bytes()[..10]).unwrap();
    stream.shutdown(std::net::Shutdown::Write).unwrap();
    let mut reader = BufReader::new(stream);
    let mut reply = read_head(&mut reader);
    reader.read_to_string(&mut reply.body).unwrap();
    refused(&reply, 400, "short body");
}

#[test]
fn a_body_that_stalls_is_408() {
    let c = chatty_with(|config| config.head_deadline = Duration::from_millis(200));
    let req = Req::start(&c, &body(&c.root.join("app")));
    let mut stream = connect(c.run.port);
    stream.write_all(req.head().as_bytes()).unwrap();
    stream.write_all(&req.body.as_bytes()[..10]).unwrap();
    let mut reader = BufReader::new(stream);
    let mut reply = read_head(&mut reader);
    reader.read_to_string(&mut reply.body).unwrap();
    refused(&reply, 408, "stalled body");
}

#[test]
fn bytes_after_the_announced_body_are_ignored() {
    let c = chatty();
    let mut req = Req::start(&c, &body(&c.root.join("app")));
    let announced = req.body.len();
    req.body.push_str("{\"path\":\"/\"}");
    req.length = Some(announced.to_string());
    let mut bytes = req.head().into_bytes();
    bytes.extend_from_slice(req.body.as_bytes());
    let reply = raw(c.run.port, &bytes);
    refused(&reply, 200, "trailing bytes");
}

#[test]
fn a_bad_body_is_400() {
    let c = chatty();
    let app = c.root.join("app");
    let ok = serde_json::json!({"path": app, "prompt": "hi"});
    let with = |key: &str, value: serde_json::Value| {
        let mut v = ok.clone();
        v[key] = value;
        v.to_string()
    };
    let without = |key: &str| {
        let mut v = ok.clone();
        v.as_object_mut().unwrap().remove(key);
        v.to_string()
    };
    let cases = [
        "not json".to_string(),
        "[]".to_string(),
        "null".to_string(),
        "\"text\"".to_string(),
        "{".to_string(),
        "{}".to_string(),
        without("path"),
        without("prompt"),
        with("prompt", serde_json::json!("")),
        with("prompt", serde_json::json!("  \n\t ")),
        with("prompt", serde_json::json!(5)),
        with("path", serde_json::json!(5)),
        with("path", serde_json::json!("")),
        with("path", serde_json::json!("a\u{0}b")),
        with("extra", serde_json::json!(true)),
        with("session_id", serde_json::json!("")),
        with("session_id", serde_json::json!(5)),
        with("session_id", serde_json::json!("has space")),
        with("session_id", serde_json::json!("semi;colon")),
        with("session_id", serde_json::json!("-r evil")),
        with(
            "session_id",
            serde_json::json!("--dangerously-skip-permissions"),
        ),
        with("session_id", serde_json::json!("-continue")),
        with("session_id", serde_json::json!("_lead")),
        with("session_id", serde_json::json!("x".repeat(129))),
        with("session_id", serde_json::json!("\u{e9}")),
        "{\"path\":\"/\",\"path\":\"/\",\"prompt\":\"x\"}".to_string(),
    ];
    for text in cases {
        let reply = Req::start(&c, &text).send(c.run.port);
        refused(&reply, 400, &text.chars().take(60).collect::<String>());
    }
    let longest = "y".repeat(128);
    for id in ["a", "abc-123_X", longest.as_str()] {
        let reply = Req::start(&c, &with("session_id", serde_json::json!(id))).send(c.run.port);
        refused(&reply, 200, id);
        c.idle();
    }
}

#[test]
fn a_bad_stop_body_is_400() {
    let c = chatty();
    for text in [
        "{}",
        r#"{"session_id":""}"#,
        r#"{"session_id":5}"#,
        r#"{"session_id":"a b"}"#,
        r#"{"session_id":"a","path":"/"}"#,
        r#"{"path":"/"}"#,
        "[]",
        "nope",
    ] {
        let reply = Req::stop(&c, text).send(c.run.port);
        refused(&reply, 400, text);
    }
}

#[test]
fn a_stop_turn_id_must_be_t_and_digits() {
    let c = chatty();
    let long = format!(r#"{{"turn":"t{}"}}"#, "1".repeat(21));
    for text in [
        r#"{"turn":"x"}"#,
        r#"{"turn":"t"}"#,
        r#"{"turn":"t1a"}"#,
        r#"{"turn":"T1"}"#,
        r#"{"turn":""}"#,
        r#"{"turn":"t-1"}"#,
        long.as_str(),
        r#"{"turn":"t1","session_id":"a"}"#,
        r#"{"turn":null,"session_id":null}"#,
    ] {
        refused(&Req::stop(&c, text).send(c.run.port), 400, text);
    }
    refused(
        &Req::stop(&c, r#"{"turn":"t99"}"#).send(c.run.port),
        404,
        "well formed, not running",
    );
    let longest = format!(r#"{{"turn":"t{}"}}"#, "1".repeat(20));
    refused(&Req::stop(&c, &longest).send(c.run.port), 404, "20 digits");
}

#[test]
fn two_servers_sharing_one_cookie_jar_each_accept_their_own_cookie_only() {
    let other = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";
    let a = chatty();
    let root = a.root.clone();
    let b = chatty_with(move |config| {
        config.chat = Some(Chat::new(root.clone(), "1".repeat(64), other.to_string()));
    });
    let jar = format!("{}; {}", cookie(TOKEN), cookie_named(other, other));
    let body_a = body(&a.root.join("app"));
    refused(
        &Req::start(&a, &body_a).set("Cookie", &jar).send(a.run.port),
        200,
        "a with both cookies",
    );
    let body_b = body_a.clone();
    refused(
        &Req::start(&b, &body_b).set("Cookie", &jar).send(b.run.port),
        200,
        "b with both cookies",
    );
    let only_a = cookie(TOKEN);
    refused(
        &Req::start(&b, &body_b)
            .set("Cookie", &only_a)
            .send(b.run.port),
        401,
        "b with a's cookie",
    );
    assert_ne!(
        Chat::new(a.root.clone(), "x".into(), TOKEN.into()).cookie_name(),
        Chat::new(a.root.clone(), "x".into(), other.into()).cookie_name()
    );
}

#[test]
fn a_path_inside_the_root_is_accepted() {
    let c = chatty();
    fs::create_dir_all(c.root.join("app/deep/er")).unwrap();
    symlink(c.root.join("app"), c.root.join("alias")).unwrap();
    for path in [
        c.root.clone(),
        c.root.join("app"),
        c.root.join("app/deep/er"),
        c.root.join("app/../app"),
        c.root.join("alias"),
        PathBuf::from(format!("{}/", c.root.join("app").display())),
    ] {
        let reply = Req::start(&c, &body(&path)).send(c.run.port);
        refused(&reply, 200, &path.display().to_string());
        c.idle();
    }
}

#[test]
fn a_path_outside_the_root_is_403() {
    let c = chatty();
    let sibling_prefix = PathBuf::from(format!("{}-sibling", c.root.display()));
    fs::create_dir(&sibling_prefix).unwrap();
    let escapes = [
        c.outside.clone(),
        c.outside.join("secret"),
        c.root.join("../"),
        c.root.join("app/../.."),
        c.root.join("app/../../.."),
        PathBuf::from("/"),
        PathBuf::from("/tmp"),
        sibling_prefix.clone(),
    ];
    for path in escapes {
        let reply = Req::start(&c, &body(&path)).send(c.run.port);
        refused(&reply, 403, &path.display().to_string());
    }
    fs::remove_dir(sibling_prefix).unwrap();
}

#[test]
fn a_path_outside_the_root_is_403_whether_or_not_it_exists() {
    let c = chatty();
    fs::write(c.outside.join("file.txt"), "x").unwrap();
    symlink(c.outside.join("nowhere"), c.root.join("dangling-out")).unwrap();
    let sibling = format!("{}-missing", c.root.display());
    symlink("/no-such-top-level-dir/x", c.root.join("dangling-abs")).unwrap();
    symlink("../no-such-sibling", c.root.join("dangling-rel")).unwrap();
    symlink("dangling-out", c.root.join("dangling-chain")).unwrap();
    let paths = [
        c.root.join("dangling-out"),
        c.root.join("dangling-abs"),
        c.root.join("dangling-rel"),
        c.root.join("dangling-chain"),
        c.root.join("dangling-out/deeper"),
        c.outside.join("secret"),
        c.outside.join("no-such-dir"),
        c.outside.join("no-such-dir/deeper/still"),
        c.outside.join("no-such-dir/.."),
        c.outside.join("file.txt"),
        c.outside.join("file.txt/sub"),
        c.root.join("app/../../no-such-sibling"),
        c.root.join("missing/../../no-such-sibling"),
        PathBuf::from(sibling),
        PathBuf::from("/no-such-top-level-dir"),
        PathBuf::from("/tmp/no-such-dir-for-team-watch"),
    ];
    for path in paths {
        let reply = Req::start(&c, &body(&path)).send(c.run.port);
        refused(&reply, 403, &path.display().to_string());
    }
    let inside_missing = Req::start(&c, &body(&c.root.join("no-such-dir"))).send(c.run.port);
    refused(&inside_missing, 400, "missing inside the root");
}

#[test]
fn a_symlink_inside_the_root_that_points_outside_is_403() {
    let c = chatty();
    symlink(&c.outside, c.root.join("escape")).unwrap();
    symlink(c.outside.join("secret"), c.root.join("app/escape-deep")).unwrap();
    symlink(c.root.join("escape"), c.root.join("chain")).unwrap();
    for path in [
        c.root.join("escape"),
        c.root.join("escape/secret"),
        c.root.join("app/escape-deep"),
        c.root.join("chain"),
    ] {
        let reply = Req::start(&c, &body(&path)).send(c.run.port);
        refused(&reply, 403, &path.display().to_string());
    }
}

#[test]
fn a_path_that_is_not_a_directory_is_400() {
    let c = chatty();
    fs::write(c.root.join("file.txt"), "x").unwrap();
    symlink(c.root.join("file.txt"), c.root.join("filelink")).unwrap();
    symlink(c.root.join("nowhere"), c.root.join("dangling")).unwrap();
    for path in [
        "relative/dir".to_string(),
        ".".to_string(),
        "~".to_string(),
        c.root.join("missing").display().to_string(),
        c.root.join("file.txt").display().to_string(),
        c.root.join("filelink").display().to_string(),
        c.root.join("dangling").display().to_string(),
        c.root.join("file.txt/sub").display().to_string(),
    ] {
        let text = serde_json::json!({"path": path, "prompt": "hi"}).to_string();
        let reply = Req::start(&c, &text).send(c.run.port);
        refused(&reply, 400, &path);
    }
}

#[test]
fn a_stop_never_looks_at_a_path() {
    let c = chatty();
    let reply = Req::stop(&c, r#"{"session_id":"a"}"#).send(c.run.port);
    refused(&reply, 404, "stop");
}

#[test]
fn no_response_holds_the_link_or_the_session_value() {
    let c = chatty();
    let port = c.run.port;
    let page = crate::server::get(port, "/");
    assert_eq!(page.status, 200);
    for path in [
        "/",
        "/model",
        "/app.js",
        "/app.css",
        "/icon.svg",
        "/chat.js",
        "/chat.css",
        "/nope",
    ] {
        let reply = crate::server::get(port, path);
        for secret in [TOKEN, LINK] {
            assert!(!reply.body.contains(secret), "{path}");
        }
        assert!(
            !reply.body.contains("team-watch-chat"),
            "{path}: no meta tag"
        );
        assert!(reply.header("Set-Cookie").is_none(), "{path}");
    }
    let plain = start_with(config());
    let plain_page = crate::server::get(plain.port, "/");
    let without_chat = page
        .body
        .replace("\n<link rel=\"stylesheet\" href=\"/chat.css\">", "")
        .replace("<script src=\"/chat.js\"></script>\n", "");
    assert_eq!(plain_page.body, without_chat);
}

#[test]
fn the_link_is_exchanged_once_for_an_http_only_strict_cookie() {
    let c = chatty();
    let port = c.run.port;
    let exchange = |value: &str| crate::server::get(port, &format!("/?chat={value}"));
    let wrong = exchange(&format!("{}0", LINK));
    refused(&wrong, 403, "wrong link");
    assert!(wrong.header("Set-Cookie").is_none());
    let first = exchange(LINK);
    refused(&first, 302, "first use");
    assert_eq!(first.header("Location"), Some("/"));
    let set = first.header("Set-Cookie").unwrap();
    assert_eq!(
        set,
        format!("{}; HttpOnly; SameSite=Strict; Path=/", cookie(TOKEN))
    );
    assert!(!first.body.contains(TOKEN));
    let second = exchange(LINK);
    refused(&second, 403, "second use");
    assert!(second.header("Set-Cookie").is_none());
}

#[test]
fn a_link_on_a_server_without_chat_is_ignored_and_a_foreign_host_cannot_use_it() {
    let plain = start_with(config());
    let page = crate::server::get(plain.port, &format!("/?chat={LINK}"));
    refused(&page, 200, "no chat");
    assert!(page.header("Set-Cookie").is_none());
    let c = chatty();
    let foreign = crate::server::raw(
        c.run.port,
        format!(
            "GET /?chat={LINK} HTTP/1.1\r\nHost: attacker.example\r\nConnection: close\r\n\r\n"
        )
        .as_bytes(),
    );
    refused(&foreign, 421, "foreign host");
    refused(
        &crate::server::get(c.run.port, &format!("/?chat={LINK}")),
        302,
        "the foreign try did not use the link",
    );
}

#[test]
fn a_rejected_request_has_no_cors_header() {
    let c = chatty();
    let reply = Req::start(&c, "{}")
        .set("Origin", "https://attacker.example")
        .send(c.run.port);
    refused(&reply, 403, "cross origin");
}

#[test]
fn tokens_are_256_bits_of_hex_and_differ() {
    let (a, b) = (chat::random_token().unwrap(), chat::random_token().unwrap());
    for token in [&a, &b] {
        assert_eq!(token.len(), 64);
        assert!(token
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
    }
    assert_ne!(a, b);
}

fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let map: HashMap<String, OsString> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), OsString::from(v)))
        .collect();
    move |name| map.get(name).cloned()
}

struct Roots {
    config: tempfile::TempDir,
    home: tempfile::TempDir,
    other: tempfile::TempDir,
}

fn roots() -> Roots {
    let roots = Roots {
        config: tempfile::tempdir().unwrap(),
        home: tempfile::tempdir().unwrap(),
        other: tempfile::tempdir().unwrap(),
    };
    fs::create_dir(roots.home.path().join("Github")).unwrap();
    roots
}

fn canon(path: &Path) -> PathBuf {
    path.canonicalize().unwrap()
}

fn write_config(roots: &Roots, text: &str) {
    fs::write(roots.config.path().join("config.json"), text).unwrap();
}

#[test]
fn the_root_defaults_to_github_under_home() {
    let r = roots();
    let home = r.home.path().to_str().unwrap();
    let got = chat::root(env(&[("HOME", home)]), Ok(r.config.path())).unwrap();
    assert_eq!(got, canon(&r.home.path().join("Github")));
}

#[test]
fn the_environment_beats_config_beats_home() {
    let r = roots();
    let home = r.home.path().to_str().unwrap();
    let other = r.other.path().to_str().unwrap();
    write_config(&r, &format!(r#"{{"chat":{{"root":{other:?}}}}}"#));
    let from_config = chat::root(env(&[("HOME", home)]), Ok(r.config.path())).unwrap();
    assert_eq!(from_config, canon(r.other.path()));
    let elsewhere = tempfile::tempdir().unwrap();
    let wanted = elsewhere.path().to_str().unwrap();
    let from_env = chat::root(
        env(&[("HOME", home), ("TEAM_WATCH_CHAT_ROOT", wanted)]),
        Ok(r.config.path()),
    )
    .unwrap();
    assert_eq!(from_env, canon(elsewhere.path()));
}

#[test]
fn an_empty_variable_counts_as_unset() {
    let r = roots();
    let home = r.home.path().to_str().unwrap();
    let got = chat::root(
        env(&[("HOME", home), ("TEAM_WATCH_CHAT_ROOT", "")]),
        Ok(r.config.path()),
    )
    .unwrap();
    assert_eq!(got, canon(&r.home.path().join("Github")));
}

#[test]
fn a_config_without_a_chat_key_leaves_the_default() {
    let r = roots();
    let home = r.home.path().to_str().unwrap();
    write_config(&r, r#"{"owners":["example-owner"]}"#);
    let got = chat::root(env(&[("HOME", home)]), Ok(r.config.path())).unwrap();
    assert_eq!(got, canon(&r.home.path().join("Github")));
}

#[test]
fn a_bad_root_is_an_error_naming_it() {
    let r = roots();
    let home = r.home.path().to_str().unwrap();
    let missing = r.other.path().join("missing");
    let file = r.other.path().join("file");
    fs::write(&file, "x").unwrap();
    for wanted in [
        "relative/root",
        missing.to_str().unwrap(),
        file.to_str().unwrap(),
    ] {
        let err = chat::root(
            env(&[("HOME", home), ("TEAM_WATCH_CHAT_ROOT", wanted)]),
            Ok(r.config.path()),
        )
        .unwrap_err();
        assert!(err.contains(wanted), "{err}");
    }
    write_config(&r, r#"{"chat":{"root":"relative"}}"#);
    let err = chat::root(env(&[("HOME", home)]), Ok(r.config.path())).unwrap_err();
    assert!(err.contains("relative"), "{err}");
}

#[test]
fn an_unreadable_config_is_an_error_unless_the_environment_decides() {
    let r = roots();
    let home = r.home.path().to_str().unwrap();
    write_config(&r, "{ not json");
    let err = chat::root(env(&[("HOME", home)]), Ok(r.config.path())).unwrap_err();
    assert!(err.contains("config.json"), "{err}");
    let other = r.other.path().to_str().unwrap();
    let got = chat::root(
        env(&[("HOME", home), ("TEAM_WATCH_CHAT_ROOT", other)]),
        Ok(r.config.path()),
    )
    .unwrap();
    assert_eq!(got, canon(r.other.path()));
}

#[test]
fn claude_is_found_only_as_an_executable_file_on_the_path() {
    let (with, without, plain) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    fake(with.path(), "claude", "true");
    fs::write(plain.path().join("claude"), "x").unwrap();
    let joined = |dirs: &[&Path]| std::env::join_paths(dirs).unwrap();
    let found = chat::find_on_path("claude", Some(joined(&[without.path(), with.path()])));
    assert_eq!(found.unwrap(), with.path().join("claude"));
    for path in [
        Some(joined(&[without.path()])),
        Some(joined(&[plain.path()])),
        Some(OsString::new()),
        None,
    ] {
        let err = chat::find_on_path("claude", path).unwrap_err();
        assert!(err.contains("claude") && err.contains("PATH"), "{err}");
    }
}

#[test]
fn the_turn_timeout_is_a_positive_whole_number_of_seconds_and_defaults_to_30_minutes() {
    let timeout = |value: Option<&str>| {
        let pairs: Vec<(&str, &str)> = value
            .map(|v| ("TEAM_WATCH_CHAT_TURN_TIMEOUT", v))
            .into_iter()
            .collect();
        chat::turn_timeout(env(&pairs))
    };
    assert_eq!(timeout(None).unwrap(), Duration::from_secs(1800));
    assert_eq!(timeout(Some("")).unwrap(), Duration::from_secs(1800));
    assert_eq!(timeout(Some("90")).unwrap(), Duration::from_secs(90));
    assert_eq!(
        timeout(Some("31536000")).unwrap(),
        Duration::from_secs(31_536_000)
    );
    for bad in [
        "0",
        "-5",
        "soon",
        "1.5",
        " 7",
        "31536001",
        "9999999999999999999",
        "99999999999999999999",
    ] {
        let err = timeout(Some(bad)).unwrap_err();
        assert!(err.contains("TEAM_WATCH_CHAT_TURN_TIMEOUT"), "{bad}: {err}");
    }
}

#[test]
fn no_home_and_no_setting_is_an_error() {
    let r = roots();
    let err = chat::root(env(&[]), Ok(r.config.path())).unwrap_err();
    assert!(err.contains("HOME"), "{err}");
}

#[test]
fn the_variable_decides_without_home_or_a_config_directory() {
    let r = roots();
    let other = r.other.path().to_str().unwrap();
    let got = chat::root(
        env(&[("TEAM_WATCH_CHAT_ROOT", other)]),
        Err("no config directory".into()),
    )
    .unwrap();
    assert_eq!(got, canon(r.other.path()));
}

#[test]
fn without_the_variable_a_missing_config_directory_is_the_error() {
    let err = chat::root(env(&[]), Err("no config directory".into())).unwrap_err();
    assert!(err.contains("no config directory"), "{err}");
}

#[test]
fn a_default_root_that_does_not_exist_is_an_error() {
    let r = roots();
    let elsewhere = tempfile::tempdir().unwrap();
    let home = elsewhere.path().to_str().unwrap();
    let err = chat::root(env(&[("HOME", home)]), Ok(r.config.path())).unwrap_err();
    assert!(err.contains("Github"), "{err}");
}
