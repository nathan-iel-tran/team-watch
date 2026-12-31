use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::Value;
use team_watch::live::Shared;
use team_watch::model::{self, Clock};
use team_watch::server::{self, Config, Server};

pub(crate) const NOW: &str = "2026-12-16T21:00:00Z";
pub(crate) const LONG: Duration = Duration::from_secs(30);
const CSP: &str = "default-src 'self'; style-src 'self'; script-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'";

pub(crate) fn config() -> Config {
    let mut config = Config::new(
        Arc::new(|| NOW.parse::<Timestamp>().unwrap()),
        TimeZone::UTC,
    );
    config.heartbeat = Duration::from_millis(20);
    config.stall = Duration::from_millis(300);
    config
}

pub(crate) struct Running {
    pub(crate) port: u16,
    pub(crate) shared: Arc<Shared>,
    pub(crate) server: Server,
}

fn start() -> Running {
    start_with(config())
}

pub(crate) fn start_with(config: Config) -> Running {
    start_shared(Shared::new(), config)
}

fn start_shared(shared: Arc<Shared>, config: Config) -> Running {
    let listener = server::bind(0).unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = Server::start(listener, &shared, config).unwrap();
    Running {
        port,
        shared,
        server,
    }
}

#[derive(Debug)]
pub(crate) struct Reply {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: String,
}

impl Reply {
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    fn headers_named(&self, name: &str) -> usize {
        self.headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case(name))
            .count()
    }

    pub(crate) fn assert_hardened(&self, what: &str) {
        assert_eq!(
            self.header("Content-Security-Policy"),
            Some(CSP),
            "{what}: CSP"
        );
        assert_eq!(
            self.header("X-Content-Type-Options"),
            Some("nosniff"),
            "{what}: nosniff"
        );
        assert_eq!(
            self.header("Cache-Control"),
            Some("no-store"),
            "{what}: no-store"
        );
        assert_eq!(self.headers_named("Content-Security-Policy"), 1, "{what}");
        assert_eq!(self.header("Connection"), Some("close"), "{what}: close");
        assert!(
            self.headers
                .iter()
                .all(|(k, _)| !k.to_ascii_lowercase().starts_with("access-control-")),
            "{what}: {:?}",
            self.headers
        );
    }
}

pub(crate) fn read_head<R: BufRead>(reader: &mut R) -> Reply {
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let status = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    let mut headers = Vec::new();
    loop {
        line.clear();
        reader.read_line(&mut line).unwrap();
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':').unwrap();
        headers.push((name.trim().to_string(), value.trim().to_string()));
    }
    Reply {
        status,
        headers,
        body: String::new(),
    }
}

pub(crate) fn connect(port: u16) -> TcpStream {
    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(LONG)).unwrap();
    stream
}

fn send(port: u16, raw: &str) -> Reply {
    let mut stream = connect(port);
    stream.write_all(raw.as_bytes()).unwrap();
    let mut reader = BufReader::new(stream);
    let mut reply = read_head(&mut reader);
    reader.read_to_string(&mut reply.body).unwrap();
    reply
}

pub(crate) fn get(port: u16, path: &str) -> Reply {
    send(
        port,
        &format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"),
    )
}

fn with_method(port: u16, method: &str, path: &str) -> Reply {
    send(
        port,
        &format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        ),
    )
}

struct Events {
    reader: BufReader<TcpStream>,
    head: Reply,
}

impl Events {
    fn open(port: u16) -> Self {
        let mut stream = connect(port);
        stream
            .write_all(format!("GET /events HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").as_bytes())
            .unwrap();
        let mut reader = BufReader::new(stream);
        let head = read_head(&mut reader);
        Self { reader, head }
    }

    fn block(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        loop {
            let mut line = String::new();
            assert_ne!(self.reader.read_line(&mut line).unwrap(), 0, "stream ended");
            let line = line.trim_end().to_string();
            if line.is_empty() {
                return lines;
            }
            lines.push(line);
        }
    }

    fn model(&mut self) -> Value {
        loop {
            let block = self.block();
            if block.first().map(String::as_str) == Some("event: model") {
                let data = block[1].strip_prefix("data: ").unwrap();
                return serde_json::from_str(data).unwrap();
            }
        }
    }
}

fn open_streams(port: u16, n: usize) -> Vec<Events> {
    (0..n)
        .map(|_| {
            let mut events = Events::open(port);
            assert_eq!(events.head.status, 200);
            events.model();
            events
        })
        .collect()
}

fn expected_model(sources: &team_watch::collect::Sources) -> Value {
    let now: Timestamp = NOW.parse().unwrap();
    let clock = Clock::new(&now.to_zoned(TimeZone::UTC)).unwrap();
    serde_json::to_value(model::build(sources, &clock)).unwrap()
}

fn checkout_build() -> String {
    let head = std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output();
    match head {
        Ok(out) if out.status.success() => String::from_utf8(out.stdout).unwrap().trim().to_owned(),
        _ => "unknown (no git checkout)".to_owned(),
    }
}

#[test]
fn the_served_footer_names_the_commit_the_binary_was_built_from() {
    let running = start();
    let index = get(running.port, "/");
    assert_eq!(index.status, 200);
    let build = team_watch::page::BUILD;
    assert!(build.starts_with(&checkout_build()), "{build}");
    let footer = between(&index.body, "<footer", "</footer>");
    assert!(
        footer.contains(&format!("<span data-foot=\"build\">{build}</span>")),
        "{footer}"
    );
}

fn between<'a>(text: &'a str, from: &str, to: &str) -> &'a str {
    let start = text.find(from).unwrap();
    let end = text[start..].find(to).unwrap() + start;
    &text[start..end]
}

#[test]
fn model_serves_the_built_model_as_json() {
    let run = start();
    let reply = get(run.port, "/model");
    assert_eq!(reply.status, 200);
    assert_eq!(
        reply.header("Content-Type"),
        Some("application/json; charset=utf-8")
    );
    let served: Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(served, expected_model(&run.shared.read()));
    assert_eq!(served["now"], NOW);
}

#[test]
fn the_model_is_built_per_request_from_the_current_clock_and_sources() {
    let ticks = Arc::new(std::sync::atomic::AtomicI64::new(0));
    let clock_ticks = ticks.clone();
    let mut config = config();
    config.now = Arc::new(move || {
        let n = clock_ticks.fetch_add(60, std::sync::atomic::Ordering::SeqCst);
        Timestamp::from_second(NOW.parse::<Timestamp>().unwrap().as_second() + n).unwrap()
    });
    let run = start_with(config);
    let first: Value = serde_json::from_str(&get(run.port, "/model").body).unwrap();
    let second: Value = serde_json::from_str(&get(run.port, "/model").body).unwrap();
    assert_ne!(first["now"], second["now"]);
}

#[test]
fn the_page_and_its_assets_are_served_with_their_types() {
    let run = start();
    for (path, kind) in [
        ("/", "text/html; charset=utf-8"),
        ("/app.js", "text/javascript; charset=utf-8"),
        ("/app.css", "text/css; charset=utf-8"),
    ] {
        let reply = get(run.port, path);
        assert_eq!(reply.status, 200, "{path}");
        assert_eq!(reply.header("Content-Type"), Some(kind), "{path}");
        assert!(!reply.body.is_empty(), "{path}");
    }
    assert!(get(run.port, "/").body.contains("/app.js"));
}

#[test]
fn the_placeholder_page_has_no_inline_script_or_style() {
    let run = start();
    let page = get(run.port, "/").body.to_lowercase();
    assert!(!page.contains("style="));
    assert!(!page.contains("<style"));
    assert!(!page.contains("onclick"));
    let tags: Vec<&str> = page
        .split("<script")
        .skip(1)
        .map(|rest| rest.split('>').next().unwrap_or_default())
        .collect();
    assert!(!tags.is_empty());
    for tag in tags {
        assert!(tag.contains("src=\"/app.js\""), "{tag:?}");
    }
    assert!(!page.contains("<script>"));
}

#[test]
fn unknown_paths_are_404() {
    let run = start();
    for path in ["/nope", "/model/x", "/fonts/missing.woff2", "/events/x"] {
        let reply = get(run.port, path);
        assert_eq!(reply.status, 404, "{path}");
        reply.assert_hardened(path);
    }
}

#[test]
fn a_query_string_does_not_change_the_route() {
    let run = start();
    assert_eq!(get(run.port, "/model?x=1").status, 200);
}

#[test]
fn a_token_method_that_is_not_all_capitals_is_405_not_400() {
    let run = start();
    for method in ["M-SEARCH", "get", "Get", "X.Y_z", "VERSION-CONTROL"] {
        let reply = with_method(run.port, method, "/model");
        assert_eq!(reply.status, 405, "{method}");
        assert_eq!(reply.header("Allow"), Some("GET"), "{method}");
        reply.assert_hardened(method);
    }
}

#[test]
fn any_other_method_is_405_on_every_path() {
    let run = start();
    for method in ["POST", "PUT", "DELETE", "PATCH", "HEAD", "OPTIONS", "TRACE"] {
        for path in ["/", "/model", "/events", "/app.js", "/nope"] {
            let reply = with_method(run.port, method, path);
            assert_eq!(reply.status, 405, "{method} {path}");
            assert_eq!(reply.header("Allow"), Some("GET"), "{method} {path}");
            reply.assert_hardened(&format!("{method} {path}"));
        }
    }
}

const ROUTES: [&str; 6] = ["/", "/app.js", "/app.css", "/model", "/events", "/nope"];

fn misdirected(port: u16, raw: &str) -> Reply {
    let mut reader = BufReader::new({
        let mut stream = connect(port);
        stream.write_all(raw.as_bytes()).unwrap();
        stream.shutdown(std::net::Shutdown::Write).unwrap();
        stream
    });
    let mut reply = read_head(&mut reader);
    assert_eq!(reply.status, 421, "{raw:?}");
    reader.read_to_string(&mut reply.body).unwrap();
    assert!(!reply.body.contains("event: model"), "{raw:?}");
    reply
}

#[test]
fn a_foreign_host_is_421_and_holds_no_model_data() {
    let run = start();
    for host in [
        "attacker.example:7341".to_string(),
        "attacker.example".to_string(),
        format!("attacker.example:{}", run.port),
        format!("127.0.0.1:{}", u32::from(run.port) + 1),
        "127.0.0.1".to_string(),
        format!("127.0.0.1.attacker.example:{}", run.port),
        format!("localhost.attacker.example:{}", run.port),
        format!("[::1]:{}", run.port),
        format!("127.0.0.1:{}evil", run.port),
        format!("localhost:{}.evil.example", run.port),
        format!("127.0.0.1:{}0", run.port),
        String::new(),
    ] {
        for path in ROUTES {
            let reply = misdirected(
                run.port,
                &format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"),
            );
            assert!(!reply.body.contains("header"), "{path} {host:?}");
            assert!(!reply.body.contains("stations"), "{path} {host:?}");
            reply.assert_hardened(&format!("421 for {path} {host:?}"));
        }
    }
}

#[test]
fn a_missing_host_is_421() {
    let run = start();
    for path in ROUTES {
        for raw in [
            format!("GET {path} HTTP/1.0\r\n\r\n"),
            format!("GET {path} HTTP/1.1\r\nAccept: */*\r\nConnection: close\r\n\r\n"),
        ] {
            misdirected(run.port, &raw).assert_hardened(&format!("missing host {path}"));
        }
    }
}

#[test]
fn a_repeated_host_is_421_even_when_both_are_good() {
    let run = start();
    let port = run.port;
    for path in ROUTES {
        for raw in [
            format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"),
            format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nHost: attacker.example\r\nConnection: close\r\n\r\n"),
            format!("GET {path} HTTP/1.1\r\nhost: attacker.example\r\nHOST: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"),
        ] {
            misdirected(port, &raw).assert_hardened(&format!("repeated host {path}"));
        }
    }
}

#[test]
fn the_bound_port_decides_which_host_is_good() {
    let run = start();
    let port = run.port;
    for host in [
        format!("127.0.0.1:{port}"),
        format!("localhost:{port}"),
        format!("LOCALHOST:{port}"),
    ] {
        let reply = send(
            port,
            &format!("GET /model HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"),
        );
        assert_eq!(reply.status, 200, "{host}");
    }
}

#[test]
fn the_host_check_runs_before_the_method_check() {
    let run = start();
    let reply = send(
        run.port,
        "POST /model HTTP/1.1\r\nHost: attacker.example\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    );
    assert_eq!(reply.status, 421);
}

#[test]
fn a_cross_origin_request_gets_no_access_control_header() {
    let run = start();
    let port = run.port;
    for (method, path) in [
        ("GET", "/model"),
        ("GET", "/"),
        ("POST", "/model"),
        ("OPTIONS", "/model"),
    ] {
        let reply = send(
            port,
            &format!(
                "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://attacker.example\r\nAccess-Control-Request-Method: GET\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            ),
        );
        reply.assert_hardened(&format!("{method} {path}"));
    }
}

#[test]
fn every_kind_of_response_carries_the_security_headers() {
    let run = start();
    for path in ["/", "/app.js", "/app.css", "/model", "/nope"] {
        get(run.port, path).assert_hardened(path);
    }
    let events = Events::open(run.port);
    assert_eq!(events.head.status, 200);
    events.head.assert_hardened("event stream");
    assert_eq!(
        events.head.header("Content-Type"),
        Some("text/event-stream; charset=utf-8")
    );
}

#[test]
fn events_sends_a_model_on_connect_and_one_per_generation_change() {
    let run = start();
    let mut events = Events::open(run.port);
    let first = events.model();
    assert_eq!(first["now"], NOW);
    assert_eq!(first["stations"]["miner"]["last"], Value::Null);
    run.shared.update(|sources| {
        sources
            .miner
            .update(Ok(Some("2026-12-15".into())), NOW.parse().unwrap())
    });
    loop {
        let next = events.model();
        if next["stations"]["miner"]["last"] == "2026-12-15" {
            break;
        }
    }
}

#[test]
fn events_sends_a_comment_when_nothing_changes() {
    let run = start();
    let mut events = Events::open(run.port);
    events.model();
    loop {
        let block = events.block();
        if block.first().is_some_and(|l| l.starts_with(':')) {
            break;
        }
    }
}

#[test]
fn open_streams_do_not_block_the_model_or_the_page() {
    let mut config = config();
    config.heartbeat = Duration::from_secs(3600);
    let run = start_with(config);
    let streams = open_streams(run.port, 4);
    let started = Instant::now();
    assert_eq!(get(run.port, "/model").status, 200);
    assert_eq!(get(run.port, "/").status, 200);
    assert!(started.elapsed() < Duration::from_secs(1));
    drop(streams);
}

#[test]
fn a_fifth_stream_gets_503_with_the_security_headers() {
    let mut config = config();
    config.heartbeat = Duration::from_secs(3600);
    let run = start_with(config);
    let streams = open_streams(run.port, 4);
    let reply = get(run.port, "/events");
    assert_eq!(reply.status, 503);
    reply.assert_hardened("503");
    assert_eq!(get(run.port, "/model").status, 200);
    drop(streams);
}

#[test]
fn closed_streams_free_their_slots() {
    let run = start();
    let deadline = Instant::now() + LONG;
    let mut open: Vec<Events> = Vec::new();
    for _ in 0..3 {
        while open.len() < 4 {
            let events = Events::open(run.port);
            if events.head.status == 200 {
                open.push(events);
            } else {
                assert!(Instant::now() < deadline, "slots were never freed");
                thread::yield_now();
            }
        }
        assert_eq!(get(run.port, "/events").status, 503);
        open.clear();
    }
}

fn quiet_config() -> Config {
    let mut config = config();
    config.heartbeat = Duration::from_secs(3600);
    config
}

#[test]
fn a_closed_client_frees_its_slot_without_any_write() {
    let run = start_with(quiet_config());
    let streams = open_streams(run.port, 4);
    assert_eq!(run.server.open_streams(), 4);
    drop(streams);
    eventually("every slot is free", || run.server.open_streams() == 0);
    eventually("every watcher is gone", || run.server.open_watchers() == 0);
}

#[test]
fn a_stream_opened_straight_after_four_closed_ones_is_served() {
    let run = start_with(quiet_config());
    drop(open_streams(run.port, 4));
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let events = Events::open(run.port);
        if events.head.status == 200 {
            return;
        }
        assert!(Instant::now() < deadline, "slots stayed held after close");
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_half_closed_client_frees_its_slot() {
    let run = start_with(quiet_config());
    let streams = open_streams(run.port, 1);
    streams[0]
        .reader
        .get_ref()
        .shutdown(std::net::Shutdown::Write)
        .unwrap();
    eventually("the slot is free", || run.server.open_streams() == 0);
    eventually("the watcher is gone", || run.server.open_watchers() == 0);
}

#[test]
fn a_silent_client_that_is_still_there_keeps_its_slot() {
    let run = start_with(quiet_config());
    let mut streams = open_streams(run.port, 2);
    thread::sleep(Duration::from_millis(300));
    assert_eq!(run.server.open_streams(), 2);
    run.shared.update(|_| {});
    assert!(!streams[0].model().is_null());
}

#[test]
fn a_silent_client_outlives_the_head_deadline() {
    let mut config = quiet_config();
    config.head_deadline = Duration::from_millis(100);
    let run = start_with(config);
    let streams = open_streams(run.port, 1);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(run.server.open_streams(), 1);
    drop(streams);
}

#[test]
fn a_client_that_keeps_sending_keeps_its_slot() {
    let run = start_with(quiet_config());
    let mut streams = open_streams(run.port, 1);
    streams[0]
        .reader
        .get_mut()
        .write_all(b"extra bytes after the head")
        .unwrap();
    thread::sleep(Duration::from_millis(300));
    assert_eq!(run.server.open_streams(), 1);
    run.shared.update(|_| {});
    assert!(!streams[0].model().is_null());
}

#[test]
fn a_reset_client_frees_its_slot() {
    let mut config = quiet_config();
    config.stall = Duration::from_secs(3600);
    let run = start_with(config);
    let streams = open_streams(run.port, 1);
    huge_model(&run.shared, 8 << 20);
    let unread = streams[0].reader.get_ref().peek(&mut [0u8; 1]).unwrap();
    assert_eq!(unread, 1, "closing with an event unread is what resets");
    drop(streams);
    eventually("the slot is free", || run.server.open_streams() == 0);
    eventually("the watcher is gone", || run.server.open_watchers() == 0);
}

#[test]
fn a_client_that_leaves_is_not_reported_however_it_leaves() {
    for test in [
        "a_closed_client_frees_its_slot_without_any_write",
        "a_half_closed_client_frees_its_slot",
        "a_reset_client_frees_its_slot",
    ] {
        let stderr = stderr_of(test);
        assert!(!stderr.contains("team-watch:"), "{test}: {stderr}");
    }
}

#[test]
fn stopping_does_not_wait_for_open_streams() {
    let mut config = config();
    config.stall = Duration::from_secs(3600);
    let run = start_with(config);
    huge_model(&run.shared, 8 << 20);
    let streams: Vec<Events> = (0..2).map(|_| Events::open(run.port)).collect();
    for events in &streams {
        assert_eq!(events.head.status, 200);
    }
    eventually("both streams are open", || run.server.open_streams() == 2);
    let (done, stopped) = mpsc::channel();
    let shared = run.shared.clone();
    let stopper = thread::spawn(move || {
        run.server.stop();
        done.send(()).unwrap();
    });
    stopped
        .recv_timeout(Duration::from_secs(5))
        .expect("stop waited for streams that cannot end");
    stopper.join().unwrap();
    assert!(shared.is_stopped());
    drop(streams);
}

fn eventually(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + LONG;
    while !done() {
        assert!(Instant::now() < deadline, "never happened: {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

pub(crate) fn raw(port: u16, bytes: &[u8]) -> Reply {
    let mut stream = connect(port);
    stream.write_all(bytes).unwrap();
    let mut reader = BufReader::new(stream);
    let mut reply = read_head(&mut reader);
    reader.read_to_string(&mut reply.body).unwrap();
    reply
}

fn huge_model(shared: &Shared, bytes: usize) {
    let record = serde_json::from_value(serde_json::json!({
        "repo": "example-owner/app", "issue": 1, "status": "question", "reason": "x".repeat(bytes),
    }))
    .unwrap();
    let records = team_watch::sources::Records {
        records: vec![record],
        skipped: Vec::new(),
    };
    shared.update(|s| s.records.update(Ok(records), NOW.parse().unwrap()));
}

fn finished_reading(stream: &mut TcpStream) -> bool {
    let mut sink = Vec::new();
    match stream.read_to_end(&mut sink) {
        Ok(_) => true,
        Err(e) => !matches!(
            e.kind(),
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
        ),
    }
}

#[test]
fn malformed_requests_are_400_with_the_security_headers_and_a_closed_connection() {
    let run = start();
    let port = run.port;
    let host = format!("Host: 127.0.0.1:{port}\r\n");
    let long_target = "a".repeat(3000);
    let long_head = "x".repeat(9000);
    let many: String = (0..70).map(|n| format!("X-{n}: v\r\n")).collect();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("garbage", b"garbage\r\n\r\n".to_vec()),
        ("no version", format!("GET /\r\n{host}\r\n").into_bytes()),
        (
            "version 9.9",
            format!("GET / HTTP/9.9\r\n{host}\r\n").into_bytes(),
        ),
        (
            "version 2.0",
            format!("GET / HTTP/2.0\r\n{host}\r\n").into_bytes(),
        ),
        ("h2 preface", b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n".to_vec()),
        (
            "method with a space inside",
            format!("GE T / HTTP/1.1\r\n{host}\r\n").into_bytes(),
        ),
        (
            "method that is not a token",
            format!("G@T / HTTP/1.1\r\n{host}\r\n").into_bytes(),
        ),
        (
            "absolute target",
            format!("GET http://127.0.0.1:{port}/ HTTP/1.1\r\n{host}\r\n").into_bytes(),
        ),
        (
            "star target",
            format!("OPTIONS * HTTP/1.1\r\n{host}\r\n").into_bytes(),
        ),
        (
            "scheme-relative",
            format!("GET //x/model HTTP/1.1\r\n{host}\r\n").into_bytes(),
        ),
        (
            "fragment",
            format!("GET /#x HTTP/1.1\r\n{host}\r\n").into_bytes(),
        ),
        (
            "long target",
            format!("GET /{long_target} HTTP/1.1\r\n{host}\r\n").into_bytes(),
        ),
        (
            "no colon",
            format!("GET / HTTP/1.1\r\n{host}nocolon\r\n\r\n").into_bytes(),
        ),
        (
            "space before colon",
            b"GET / HTTP/1.1\r\nHost : x\r\n\r\n".to_vec(),
        ),
        (
            "folded header",
            format!("GET / HTTP/1.1\r\n{host}X-A: b\r\n  folded\r\n\r\n").into_bytes(),
        ),
        (
            "bare LF",
            format!("GET / HTTP/1.1\r\n{host}X-A: b\nX-B: c\r\n\r\n").into_bytes(),
        ),
        (
            "bare CR",
            format!("GET / HTTP/1.1\r\n{host}X-A: b\rc\r\n\r\n").into_bytes(),
        ),
        (
            "non-ASCII",
            b"GET / HTTP/1.1\r\nHost: \xff\r\n\r\n".to_vec(),
        ),
        (
            "control byte",
            format!("GET / HTTP/1.1\r\n{host}X-A: \x01\r\n\r\n").into_bytes(),
        ),
        (
            "chunked",
            format!("GET / HTTP/1.1\r\n{host}Transfer-Encoding: chunked\r\n\r\n").into_bytes(),
        ),
        (
            "repeated length",
            format!("POST / HTTP/1.1\r\n{host}Content-Length: 0\r\nContent-Length: 0\r\n\r\n")
                .into_bytes(),
        ),
        (
            "non-numeric length",
            format!("POST / HTTP/1.1\r\n{host}Content-Length: 1e3\r\n\r\n").into_bytes(),
        ),
        (
            "signed length",
            format!("POST / HTTP/1.1\r\n{host}Content-Length: +5\r\n\r\n").into_bytes(),
        ),
        (
            "huge length",
            b"POST / HTTP/1.1\r\nHost: evil\r\nContent-Length: 4611686018427387904\r\n\r\n"
                .to_vec(),
        ),
        (
            "get with body",
            format!("GET /model HTTP/1.1\r\n{host}Content-Length: 5\r\n\r\nhello").into_bytes(),
        ),
        (
            "long head",
            format!("GET / HTTP/1.1\r\n{host}X-A: {long_head}\r\n\r\n").into_bytes(),
        ),
        ("endless head", vec![b'a'; 20000]),
        (
            "many headers",
            format!("GET / HTTP/1.1\r\n{host}{many}\r\n").into_bytes(),
        ),
    ];
    for (name, bytes) in cases {
        let mut stream = connect(port);
        let _ = stream.write_all(&bytes);
        let mut reader = BufReader::new(stream);
        let mut reply = read_head(&mut reader);
        reader.read_to_string(&mut reply.body).unwrap();
        assert_eq!(reply.status, 400, "{name}");
        reply.assert_hardened(name);
        assert!(!reply.body.contains("stations"), "{name}");
    }
    assert_eq!(get(port, "/model").status, 200);
}

#[test]
fn a_head_over_the_limit_is_400_however_its_bytes_arrive() {
    let run = start();
    let port = run.port;
    let filler = "x".repeat(server::MAX_HEAD + 300);
    let head = format!("GET /model HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-A: {filler}\r\n\r\n");
    let (first, rest) = head.as_bytes().split_at(server::MAX_HEAD - 100);
    let mut writer = connect(port);
    let reader = writer.try_clone().unwrap();
    writer.write_all(first).unwrap();
    thread::sleep(Duration::from_millis(150));
    let _ = writer.write_all(rest);
    let mut reader = BufReader::new(reader);
    let mut reply = read_head(&mut reader);
    reader.read_to_string(&mut reply.body).unwrap();
    assert_eq!(reply.status, 400);
    reply.assert_hardened("long head in pieces");
}

#[test]
fn a_head_of_exactly_the_limit_is_served() {
    let run = start();
    let port = run.port;
    let prefix = format!("GET /model HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-A: ");
    let filler = "x".repeat(server::MAX_HEAD - prefix.len() - 4);
    let head = format!("{prefix}{filler}\r\n\r\n");
    assert_eq!(head.len(), server::MAX_HEAD);
    let (first, rest) = head.as_bytes().split_at(server::MAX_HEAD - 100);
    let mut writer = connect(port);
    let reader = writer.try_clone().unwrap();
    writer.write_all(first).unwrap();
    thread::sleep(Duration::from_millis(150));
    writer.write_all(rest).unwrap();
    let mut reader = BufReader::new(reader);
    let reply = read_head(&mut reader);
    assert_eq!(reply.status, 200);
}

#[test]
fn a_huge_announced_body_is_never_read_or_allocated() {
    let run = start();
    let port = run.port;
    for length in [
        "4611686018427387904",
        "9223372036854775808",
        "99999999999999999",
    ] {
        for host in ["evil", &format!("127.0.0.1:{port}")] {
            let reply = raw(
                port,
                format!("POST /model HTTP/1.1\r\nHost: {host}\r\nContent-Length: {length}\r\n\r\n")
                    .as_bytes(),
            );
            assert!(matches!(reply.status, 400 | 405 | 421), "{length} {host}");
            reply.assert_hardened(length);
        }
    }
    assert_eq!(get(port, "/model").status, 200);
}

#[test]
fn an_announced_body_that_never_comes_does_not_hold_the_request() {
    let run = start();
    let reply = raw(
        run.port,
        format!(
            "POST /model HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: 5000\r\n\r\n",
            run.port
        )
        .as_bytes(),
    );
    assert_eq!(reply.status, 405);
    reply.assert_hardened("405");
}

#[test]
fn pipelined_requests_get_one_answer_and_a_closed_connection() {
    let run = start();
    let one = format!(
        "GET /model HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
        run.port
    );
    let reply = raw(run.port, one.repeat(8).as_bytes());
    assert_eq!(reply.status, 200);
    assert_eq!(reply.body.matches("HTTP/1.1 200").count(), 0);
    assert_eq!(reply.header("Connection"), Some("close"));
}

#[test]
fn a_partial_head_gets_408_and_a_silent_client_is_just_closed() {
    let mut config = config();
    config.head_deadline = Duration::from_millis(200);
    let run = start_with(config);
    let mut partial = connect(run.port);
    partial.write_all(b"GET /mod").unwrap();
    let mut reader = BufReader::new(partial);
    let mut reply = read_head(&mut reader);
    reader.read_to_string(&mut reply.body).unwrap();
    assert_eq!(reply.status, 408);
    reply.assert_hardened("408");
    let mut silent = connect(run.port);
    let mut got = Vec::new();
    silent.read_to_end(&mut got).unwrap();
    assert!(got.is_empty());
}

#[test]
fn a_client_that_trickles_its_head_is_cut_off_at_the_total_deadline() {
    let mut config = config();
    config.head_deadline = Duration::from_millis(200);
    let run = start_with(config);
    let mut writer = connect(run.port);
    let mut reader = writer.try_clone().unwrap();
    let answer = thread::spawn(move || {
        let mut got = Vec::new();
        let _ = reader.read_to_end(&mut got);
        got
    });
    writer.write_all(b"GET /model HTTP/1.1\r\n").unwrap();
    let started = Instant::now();
    let mut written = 0;
    while written < 2 * server::MAX_HEAD && started.elapsed() < Duration::from_secs(15) {
        thread::sleep(Duration::from_millis(5));
        if answer.is_finished() || writer.write_all(b"X: y\r\n").is_err() {
            break;
        }
        written += 6;
    }
    let elapsed = started.elapsed();
    let got = answer.join().unwrap();
    assert!(
        elapsed < Duration::from_secs(3),
        "{elapsed:?} and {written} bytes before the cut-off"
    );
    assert!(
        written < server::MAX_HEAD / 4,
        "{written} bytes before the cut-off, {elapsed:?}"
    );
    assert!(
        String::from_utf8_lossy(&got).starts_with("HTTP/1.1 408"),
        "{:?}",
        String::from_utf8_lossy(&got)
    );
}

#[test]
fn surplus_connections_get_503_and_the_server_recovers_when_the_others_go() {
    let mut config = config();
    config.max_connections = 3;
    config.head_deadline = Duration::from_millis(300);
    let run = start_with(config);
    let mut idle: Vec<TcpStream> = (0..3).map(|_| connect(run.port)).collect();
    eventually("three connections open", || {
        run.server.open_connections() == 3
    });
    let refused = get(run.port, "/model");
    assert_eq!(refused.status, 503);
    refused.assert_hardened("503");
    for stream in &mut idle {
        assert!(finished_reading(stream));
    }
    eventually("the server answers again", || {
        get(run.port, "/model").status == 200
    });
}

#[test]
fn http2_prefaces_leave_nothing_behind() {
    let run = start();
    for _ in 0..150 {
        let reply = raw(run.port, b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n");
        assert_eq!(reply.status, 400);
    }
    eventually("every connection closed", || {
        run.server.open_connections() == 0
    });
}

#[test]
fn a_client_that_never_reads_its_answer_is_dropped_after_the_stall_window() {
    let run = start();
    huge_model(&run.shared, 8 << 20);
    let mut streams: Vec<TcpStream> = (0..4)
        .map(|_| {
            let mut stream = connect(run.port);
            stream
                .write_all(
                    format!(
                        "GET /model HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
                        run.port
                    )
                    .as_bytes(),
                )
                .unwrap();
            stream
        })
        .collect();
    eventually("the stalled answers are dropped", || {
        run.server.open_connections() == 0
    });
    for stream in &mut streams {
        assert!(finished_reading(stream));
    }
}

#[test]
fn a_client_that_reads_slowly_but_steadily_is_cut_off_at_the_total_write_deadline() {
    let mut config = config();
    config.stall = Duration::from_millis(500);
    let run = start_with(config);
    huge_model(&run.shared, 16 << 20);
    let mut stream = connect(run.port);
    stream
        .write_all(
            format!(
                "GET /model HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
                run.port
            )
            .as_bytes(),
        )
        .unwrap();
    let mut reader = BufReader::new(stream);
    let head = read_head(&mut reader);
    let announced: usize = head.header("Content-Length").unwrap().parse().unwrap();
    let started = Instant::now();
    let (mut received, mut cut_off) = (0, false);
    let mut chunk = vec![0u8; 64 * 1024];
    while received < announced && started.elapsed() < Duration::from_secs(30) {
        match reader.read(&mut chunk) {
            Ok(0) | Err(_) => {
                cut_off = true;
                break;
            }
            Ok(n) => received += n,
        }
        thread::sleep(Duration::from_millis(5));
    }
    assert!(
        cut_off && received < announced,
        "{received} of {announced} bytes in {:?}, cut off: {cut_off}",
        started.elapsed()
    );
}

#[test]
fn stalled_streams_free_their_slots_and_their_sockets_again_and_again() {
    let mut config = config();
    config.heartbeat = Duration::from_secs(3600);
    let run = start_with(config);
    huge_model(&run.shared, 8 << 20);
    for _ in 0..3 {
        let mut stalled: Vec<Events> = (0..4).map(|_| Events::open(run.port)).collect();
        for events in &stalled {
            assert_eq!(events.head.status, 200);
        }
        eventually("stalled streams dropped", || run.server.open_streams() == 0);
        for events in &mut stalled {
            assert!(finished_reading(events.reader.get_mut()));
        }
    }
    eventually("no connection left", || run.server.open_connections() == 0);
}

#[test]
fn a_stream_that_ends_has_its_socket_closed_not_left_open() {
    let run = start();
    let mut events = Events::open(run.port);
    events.model();
    run.server.stop();
    assert!(finished_reading(events.reader.get_mut()));
}

#[test]
fn the_first_model_is_followed_by_one_for_a_change_made_while_it_was_built() {
    let shared = Shared::new();
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut config = config();
    config.heartbeat = Duration::from_secs(3600);
    let (during, count) = (shared.clone(), calls.clone());
    config.now = Arc::new(move || {
        if count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            during.update(|s| {
                s.miner
                    .update(Ok(Some("2026-12-01".into())), NOW.parse().unwrap())
            });
        }
        NOW.parse::<Timestamp>().unwrap()
    });
    let run = start_shared(shared, config);
    let mut events = Events::open(run.port);
    events
        .reader
        .get_ref()
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    events.model();
    events.model();
}

#[test]
fn a_change_sends_exactly_one_event_and_the_stream_then_goes_quiet() {
    let run = start();
    let mut events = Events::open(run.port);
    events.model();
    run.shared.update(|s| {
        s.miner
            .update(Ok(Some("2026-12-15".into())), NOW.parse().unwrap())
    });
    loop {
        let block = events.block();
        if block[0] == "event: model" {
            break;
        }
    }
    let next = events.block();
    assert!(next[0].starts_with(':'), "{next:?}");
}

#[test]
fn the_defaults_are_the_documented_ones() {
    let config = Config::new(
        Arc::new(|| NOW.parse::<Timestamp>().unwrap()),
        TimeZone::UTC,
    );
    assert_eq!(server::DEFAULT_PORT, 7341);
    assert_eq!(config.heartbeat, Duration::from_secs(15));
    assert_eq!(config.stall, Duration::from_secs(10));
    assert_eq!(config.head_deadline, Duration::from_secs(10));
    assert_eq!((config.max_connections, config.max_streams), (64, 4));
    assert_eq!(
        (server::MAX_HEAD, server::MAX_TARGET, server::MAX_HEADERS),
        (8192, 2048, 64)
    );
}

#[test]
fn the_server_only_ever_binds_loopback() {
    let listener = server::bind(0).unwrap();
    assert!(listener.local_addr().unwrap().ip().is_loopback());
    assert_eq!(listener.local_addr().unwrap().ip().to_string(), "127.0.0.1");
}

struct Broken(Option<std::io::Error>);

impl server::Incoming for Broken {
    fn accept(&mut self) -> std::io::Result<TcpStream> {
        Err(self
            .0
            .take()
            .unwrap_or_else(|| std::io::Error::other("still broken")))
    }
}

#[test]
fn a_listener_failure_stops_the_program_and_is_reported() {
    let held = server::bind(0).unwrap();
    let port = held.local_addr().unwrap().port();
    let shared = Shared::new();
    let broken = Broken(Some(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "listener is gone",
    )));
    let server = Server::start_with(broken, port, &shared, config());
    let error = server.wait().unwrap_err();
    assert!(error.contains("listener is gone"), "{error}");
    assert!(shared.is_stopped());
    server.stop();
}

struct Panicking;

impl server::Incoming for Panicking {
    fn accept(&mut self) -> std::io::Result<TcpStream> {
        panic!("accept blew up")
    }
}

#[test]
fn an_accept_thread_that_panics_stops_the_program_and_is_reported() {
    let held = server::bind(0).unwrap();
    let port = held.local_addr().unwrap().port();
    let shared = Shared::new();
    let server = Server::start_with(Panicking, port, &shared, config());
    eventually("the program stops", || shared.is_stopped());
    let error = server.wait().unwrap_err();
    assert!(error.contains("accept blew up"), "{error}");
    server.stop();
}

#[test]
fn a_listener_that_failed_is_stopped_quietly() {
    // A connect to a closed loopback port takes 1-2 s on Windows, where the accept thread also always wins.
    let rounds = if cfg!(windows) { 1 } else { 300 };
    for _ in 0..rounds {
        let closed = server::bind(0).unwrap();
        let port = closed.local_addr().unwrap().port();
        drop(closed);
        let shared = Shared::new();
        let broken = Broken(Some(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "listener is gone",
        )));
        let server = Server::start_with(broken, port, &shared, config());
        assert!(server.wait().is_err());
        server.stop();
    }
}

#[test]
fn stopping_after_a_listener_failure_prints_no_wake_up_error() {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "server::a_listener_that_failed_is_stopped_quietly",
            "--nocapture",
            "--test-threads=1",
        ])
        .output()
        .unwrap();
    let (stdout, stderr) = (
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(output.status.success(), "{stdout}{stderr}");
    assert!(stdout.contains("1 passed"), "{stdout}");
    assert!(!stderr.contains("waking the accept thread"), "{stderr}");
}

#[cfg(unix)]
struct Starved {
    inner: TcpListener,
    failures: usize,
}

#[cfg(unix)]
impl server::Incoming for Starved {
    fn accept(&mut self) -> std::io::Result<TcpStream> {
        if self.failures > 0 {
            self.failures -= 1;
            return Err(std::io::Error::from_raw_os_error(libc::EMFILE));
        }
        self.inner.accept().map(|(stream, _)| stream)
    }
}

#[cfg(unix)]
#[test]
fn running_out_of_descriptors_is_survived() {
    let listener = server::bind(0).unwrap();
    let port = listener.local_addr().unwrap().port();
    let shared = Shared::new();
    let starved = Starved {
        inner: listener,
        failures: 2,
    };
    let server = Server::start_with(starved, port, &shared, config());
    assert_eq!(get(port, "/model").status, 200);
    assert!(!shared.is_stopped());
    server.stop();
}

const ABORTS: usize = 20;

struct Aborting {
    inner: TcpListener,
    errors: Vec<io::Error>,
    calls: Arc<Mutex<Vec<Instant>>>,
}

impl server::Incoming for Aborting {
    fn accept(&mut self) -> io::Result<TcpStream> {
        self.calls.lock().unwrap().push(Instant::now());
        match self.errors.pop() {
            Some(error) => Err(error),
            None => self.inner.accept().map(|(stream, _)| stream),
        }
    }
}

#[test]
fn a_client_that_aborted_while_queued_is_skipped_at_once() {
    let listener = server::bind(0).unwrap();
    let port = listener.local_addr().unwrap().port();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let aborting = Aborting {
        inner: listener,
        errors: (0..ABORTS)
            .map(|n| match n % 2 {
                0 => io::ErrorKind::ConnectionReset.into(),
                _ => io::ErrorKind::ConnectionAborted.into(),
            })
            .collect(),
        calls: calls.clone(),
    };
    let shared = Shared::new();
    let server = Server::start_with(aborting, port, &shared, config());
    assert_eq!(get(port, "/model").status, 200);
    let skipping = {
        let calls = calls.lock().unwrap();
        assert!(calls.len() > ABORTS, "{} accept calls", calls.len());
        calls[ABORTS] - calls[0]
    };
    let with_a_pause_each = server::ACCEPT_BACKOFF * ABORTS as u32;
    assert!(
        skipping < with_a_pause_each / 2,
        "{ABORTS} aborts took {skipping:?}, a pause each would take {with_a_pause_each:?}"
    );
    assert!(!shared.is_stopped());
    server.stop();
}

#[test]
fn skipping_an_aborted_client_logs_nothing() {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "server::a_client_that_aborted_while_queued_is_skipped_at_once",
            "--nocapture",
            "--test-threads=1",
        ])
        .output()
        .unwrap();
    let (stdout, stderr) = (
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(output.status.success(), "{stdout}{stderr}");
    assert!(stdout.contains("1 passed"), "{stdout}");
    assert!(!stderr.contains("accept:"), "{stderr}");
}

struct Refusing {
    pending: fn() -> io::Result<Option<io::Error>>,
}

fn refusal() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "Invalid argument (os error 22)",
    )
}

impl server::Wire for Refusing {
    fn set_read_timeout(&self, _: Option<Duration>) -> io::Result<()> {
        Err(refusal())
    }

    fn set_write_timeout(&self, _: Option<Duration>) -> io::Result<()> {
        Err(refusal())
    }

    fn take_error(&self) -> io::Result<Option<io::Error>> {
        (self.pending)()
    }
}

impl Read for Refusing {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        panic!("read from a socket that refused its timeout")
    }
}

impl Write for Refusing {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        panic!("wrote to a socket that refused its timeout")
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn write_to_refusing(pending: fn() -> io::Result<Option<io::Error>>) -> io::Error {
    server::write_within(&mut Refusing { pending }, b"data", Duration::from_secs(1)).unwrap_err()
}

#[test]
fn a_socket_that_refuses_its_timeout_after_a_reset_reports_the_reset_as_a_client_gone() {
    let error = write_to_refusing(|| Ok(Some(io::ErrorKind::ConnectionReset.into())));
    assert_eq!(error.kind(), io::ErrorKind::ConnectionReset);
    assert!(server::client_left(&error), "{error}");
}

#[test]
fn a_socket_that_refuses_its_timeout_with_nothing_pending_reports_the_refusal() {
    let error = write_to_refusing(|| Ok(None));
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert!(!server::client_left(&error), "{error}");
    assert!(error.to_string().contains("Invalid argument"), "{error}");
}

fn read_from_refusing(pending: fn() -> io::Result<Option<io::Error>>) -> io::Error {
    match server::read_head(&mut Refusing { pending }, Duration::from_secs(1)) {
        Err(server::Early::Failed(error)) => error,
        Err(_) => panic!("the head read ended some other way"),
        Ok(head) => panic!("read a head: {head:?}"),
    }
}

#[test]
fn a_head_read_on_a_socket_that_refuses_its_timeout_after_a_reset_reports_a_client_gone() {
    let error = read_from_refusing(|| Ok(Some(io::ErrorKind::ConnectionReset.into())));
    assert_eq!(error.kind(), io::ErrorKind::ConnectionReset);
    assert!(server::client_left(&error), "{error}");
}

#[test]
fn a_head_read_on_a_socket_that_refuses_its_timeout_with_nothing_pending_reports_the_refusal() {
    let error = read_from_refusing(|| Ok(None));
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert!(!server::client_left(&error), "{error}");
    assert!(error.to_string().contains("Invalid argument"), "{error}");
}

#[test]
fn a_pending_error_that_cannot_be_read_is_reported_with_the_refusal() {
    let error = write_to_refusing(|| Err(io::Error::other("getsockopt failed")));
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert!(!server::client_left(&error), "{error}");
    let text = error.to_string();
    assert!(text.contains("Invalid argument"), "{text}");
    assert!(text.contains("getsockopt failed"), "{text}");
}

impl server::Watched for Refusing {
    fn second_handle(&self) -> io::Result<Self> {
        Ok(Self {
            pending: self.pending,
        })
    }
}

fn never_spawned(_: Box<dyn FnOnce() + Send>) -> io::Result<()> {
    panic!("started a watcher on a socket that was not ready")
}

fn never_served<W>(_: &mut W) -> io::Result<()> {
    panic!("served a stream whose watcher never started")
}

fn watch_refusing(pending: fn() -> io::Result<Option<io::Error>>) -> io::Error {
    let mut refusing = Refusing { pending };
    unwatched(&mut refusing)
}

fn unwatched<W: server::Watched>(stream: &mut W) -> io::Error {
    let as_it_is = std::convert::identity;
    let permit = Arc::new(());
    let hung_up = {
        let held = permit.clone();
        move || drop(held)
    };
    let error =
        server::serve_watched(stream, never_spawned, hung_up, as_it_is, never_served).unwrap_err();
    assert_eq!(
        Arc::strong_count(&permit),
        1,
        "the watcher's permit is back"
    );
    error
}

#[test]
fn a_watch_on_a_socket_that_refuses_its_timeout_after_a_reset_reports_a_client_gone() {
    let error = watch_refusing(|| Ok(Some(io::ErrorKind::ConnectionReset.into())));
    assert_eq!(error.kind(), io::ErrorKind::ConnectionReset);
    assert!(server::client_left(&error), "{error}");
}

#[test]
fn a_watch_on_a_socket_that_refuses_its_timeout_with_nothing_pending_reports_the_refusal() {
    let error = watch_refusing(|| Ok(None));
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert!(!server::client_left(&error), "{error}");
    assert!(error.to_string().contains("Invalid argument"), "{error}");
}

struct Single;

impl server::Wire for Single {
    fn set_read_timeout(&self, _: Option<Duration>) -> io::Result<()> {
        panic!("set a timeout on a socket with no second handle")
    }

    fn set_write_timeout(&self, _: Option<Duration>) -> io::Result<()> {
        panic!("set a timeout on a socket with no second handle")
    }

    fn take_error(&self) -> io::Result<Option<io::Error>> {
        panic!("asked a socket with no second handle for its error")
    }
}

impl Read for Single {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        panic!("read from a socket with no second handle")
    }
}

impl server::Watched for Single {
    fn second_handle(&self) -> io::Result<Self> {
        Err(io::Error::other("no descriptors left"))
    }
}

#[test]
fn a_watch_with_no_second_handle_reports_why() {
    let error = unwatched(&mut Single);
    assert_eq!(error.to_string(), "no descriptors left");
    assert!(!server::client_left(&error), "{error}");
}

#[derive(Clone)]
struct Scripted(
    Arc<Mutex<VecDeque<io::Result<usize>>>>,
    Arc<Mutex<Vec<Option<Duration>>>>,
);

impl server::Wire for Scripted {
    fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.1.lock().unwrap().push(timeout);
        Ok(())
    }

    fn set_write_timeout(&self, _: Option<Duration>) -> io::Result<()> {
        Ok(())
    }

    fn take_error(&self) -> io::Result<Option<io::Error>> {
        Ok(None)
    }
}

impl Read for Scripted {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        self.0
            .lock()
            .unwrap()
            .pop_front()
            .expect("read after the watch should have ended")
    }
}

impl server::Watched for Scripted {
    fn second_handle(&self) -> io::Result<Self> {
        Ok(self.clone())
    }
}

struct Watch {
    ended: io::Result<()>,
    served: bool,
    hung_up: bool,
    let_go: bool,
    reads_left: usize,
    read_timeouts: Vec<Option<Duration>>,
}

fn watch_scripted(
    reads: Vec<io::Result<usize>>,
    spawn: fn(Box<dyn FnOnce() + Send>) -> io::Result<()>,
) -> Watch {
    let mut script = Scripted(Arc::new(Mutex::new(reads.into())), Arc::default());
    let hung_up = Arc::new(AtomicBool::new(false));
    let mut served = false;
    let ended = {
        let hung_up = hung_up.clone();
        server::serve_watched(
            &mut script,
            spawn,
            move || hung_up.store(true, Ordering::SeqCst),
            |why| io::Error::other(format!("not watched: {why}")),
            |_| {
                served = true;
                Err(io::Error::other("the stream's own ending"))
            },
        )
    };
    let reads_left = script.0.lock().unwrap().len();
    let read_timeouts = script.1.lock().unwrap().clone();
    Watch {
        read_timeouts,
        ended,
        served,
        hung_up: hung_up.load(Ordering::SeqCst),
        let_go: Arc::strong_count(&hung_up) == 1,
        reads_left,
    }
}

impl Watch {
    fn assert_served_until_the_hang_up(&self) {
        let ending = self.ended.as_ref().unwrap_err().to_string();
        assert_eq!(ending, "the stream's own ending");
        assert!(self.served);
        assert!(self.hung_up);
        assert!(self.let_go);
        assert_eq!(self.reads_left, 0);
    }
}

fn at_once(work: Box<dyn FnOnce() + Send>) -> io::Result<()> {
    work();
    Ok(())
}

#[test]
fn a_watch_with_no_thread_reports_why_and_never_says_the_client_hung_up() {
    let watch = watch_scripted(vec![Ok(0)], |_| Err(io::Error::other("no threads left")));
    assert_eq!(
        watch.ended.unwrap_err().to_string(),
        "not watched: no threads left"
    );
    assert!(!watch.served);
    assert!(!watch.hung_up);
    assert!(watch.let_go);
    assert_eq!(watch.reads_left, 1);
}

#[test]
fn a_watch_reads_through_bytes_and_interruptions_until_the_client_closes() {
    let interrupted = io::ErrorKind::Interrupted.into();
    watch_scripted(vec![Ok(5), Err(interrupted), Ok(7), Ok(0)], at_once)
        .assert_served_until_the_hang_up();
}

#[test]
fn a_watch_reads_again_after_a_wait_only_where_a_shutdown_cannot_end_its_read() {
    assert_eq!(server::WATCH_AGAIN.is_some(), cfg!(windows));
    let waited = || io::ErrorKind::TimedOut.into();
    let watch = watch_scripted(vec![Err(waited()), Err(waited()), Ok(0)], at_once);
    assert_eq!(watch.read_timeouts, [server::WATCH_AGAIN]);
    assert!(watch.hung_up);
    let reads_left_at_the_end = if cfg!(windows) { 0 } else { 2 };
    assert_eq!(watch.reads_left, reads_left_at_the_end);
}

#[test]
fn a_watch_that_waited_is_reported_only_where_it_does_not_read_again() {
    let test = "a_watch_reads_again_after_a_wait_only_where_a_shutdown_cannot_end_its_read";
    let reported = stderr_of(test).contains("team-watch: event stream ended:");
    assert_eq!(reported, !cfg!(windows));
}

#[test]
fn a_watch_ends_on_a_read_that_fails() {
    let broke = io::Error::new(io::ErrorKind::InvalidInput, "watch broke");
    watch_scripted(vec![Ok(3), Err(broke)], at_once).assert_served_until_the_hang_up();
}

#[test]
fn a_watch_ends_on_a_read_that_says_the_client_left() {
    let reset = io::ErrorKind::ConnectionReset.into();
    watch_scripted(vec![Ok(3), Err(reset)], at_once).assert_served_until_the_hang_up();
}

fn stderr_of(test: &str) -> String {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!("server::{test}"),
            "--nocapture",
            "--test-threads=1",
        ])
        .output()
        .unwrap();
    let (stdout, stderr) = (
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(output.status.success(), "{stdout}{stderr}");
    assert!(stdout.contains("1 passed"), "{stdout}");
    stderr.into_owned()
}

#[test]
fn a_watch_read_that_fails_is_reported() {
    let stderr = stderr_of("a_watch_ends_on_a_read_that_fails");
    assert!(
        stderr.contains("team-watch: event stream ended: watch broke"),
        "{stderr}"
    );
}

#[test]
fn a_client_that_left_under_the_watch_is_not_reported() {
    let stderr = stderr_of("a_watch_ends_on_a_read_that_says_the_client_left");
    assert!(!stderr.contains("event stream ended"), "{stderr}");
}

#[test]
fn a_stream_the_server_ends_leaves_no_watcher_behind() {
    let run = start_with(quiet_config());
    let streams = open_streams(run.port, 2);
    assert_eq!(run.server.open_watchers(), 2);
    run.shared.stop();
    eventually("every watcher is gone", || run.server.open_watchers() == 0);
    eventually("every slot is free", || run.server.open_streams() == 0);
    run.server.stop();
    drop(streams);
}

#[test]
fn ending_a_stream_whose_client_stays_reports_nothing() {
    let stderr = stderr_of("a_stream_the_server_ends_leaves_no_watcher_behind");
    assert!(!stderr.contains("team-watch:"), "{stderr}");
}

fn asked_for_events_with(watch: server::Spawn) {
    let mut config = quiet_config();
    config.watch = watch;
    let run = start_with(config);
    let mut stream = connect(run.port);
    stream
        .write_all(
            format!(
                "GET /events HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
                run.port
            )
            .as_bytes(),
        )
        .unwrap();
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).unwrap();
    assert_eq!(answer, b"", "a stream that is not watched is not served");
    eventually("the slot is free", || run.server.open_streams() == 0);
    assert_eq!(run.server.open_watchers(), 0);
}

#[test]
fn a_stream_whose_watcher_cannot_start_is_closed_unserved() {
    asked_for_events_with(|_| Err(io::Error::other("no threads left")));
}

#[test]
fn a_stream_reset_before_its_watcher_starts_is_closed_unserved() {
    asked_for_events_with(|_| Err(io::ErrorKind::ConnectionReset.into()));
}

#[test]
fn a_watcher_that_cannot_start_is_reported_once_with_its_reason() {
    let stderr = stderr_of("a_stream_whose_watcher_cannot_start_is_closed_unserved");
    let reported: Vec<&str> = stderr
        .lines()
        .filter(|line| line.contains("team-watch:"))
        .collect();
    assert_eq!(
        reported,
        ["team-watch: event stream ended: no threads left"],
        "{stderr}"
    );
}

#[test]
fn a_reset_before_the_watcher_starts_is_not_reported() {
    let stderr = stderr_of("a_stream_reset_before_its_watcher_starts_is_closed_unserved");
    assert!(!stderr.contains("team-watch:"), "{stderr}");
}

#[test]
fn a_stalled_stream_leaves_no_watcher_behind() {
    let run = start_with(quiet_config());
    huge_model(&run.shared, 8 << 20);
    let stalled: Vec<Events> = (0..2).map(|_| Events::open(run.port)).collect();
    for events in &stalled {
        assert_eq!(events.head.status, 200);
    }
    eventually("the stalled streams are dropped", || {
        run.server.open_streams() == 0
    });
    eventually("every watcher is gone", || run.server.open_watchers() == 0);
    drop(stalled);
}

#[test]
fn dropping_a_stalled_stream_reports_the_stall_and_nothing_else() {
    let stderr = stderr_of("a_stalled_stream_leaves_no_watcher_behind");
    let reported: Vec<&str> = stderr
        .lines()
        .filter(|line| line.contains("team-watch:"))
        .collect();
    assert_eq!(reported.len(), 2, "one line for each stall: {stderr}");
    for line in reported {
        assert!(
            line.starts_with("team-watch: event stream ended: "),
            "{stderr}"
        );
    }
}

#[test]
fn the_departures_a_client_can_cause_are_not_reported_and_misuse_is() {
    use io::ErrorKind::{
        BrokenPipe, ConnectionAborted, ConnectionReset, InvalidInput, NotConnected, TimedOut,
    };
    for kind in [BrokenPipe, ConnectionAborted, ConnectionReset, NotConnected] {
        assert!(server::client_left(&kind.into()), "{kind:?}");
    }
    for kind in [InvalidInput, TimedOut] {
        assert!(!server::client_left(&kind.into()), "{kind:?}");
    }
    let eprototype = io::Error::from_raw_os_error(41);
    assert_eq!(
        server::client_left(&eprototype),
        cfg!(target_vendor = "apple"),
        "{eprototype}"
    );
}
