use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::Value;
use team_watch::live::Shared;
use team_watch::model::{self, Clock};
use team_watch::server::{serve_events, Config, Server};

const NOW: &str = "2026-12-16T21:00:00Z";
const LONG: Duration = Duration::from_secs(30);
const CSP: &str = "default-src 'self'; style-src 'self'; script-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'";

fn config() -> Config {
    let mut config = Config::new(
        Arc::new(|| NOW.parse::<Timestamp>().unwrap()),
        TimeZone::UTC,
    );
    config.heartbeat = Duration::from_millis(20);
    config.stall = Duration::from_millis(300);
    config
}

struct Running {
    port: u16,
    shared: Arc<Shared>,
    server: Server,
}

fn start() -> Running {
    start_with(config())
}

fn start_with(config: Config) -> Running {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let shared = Shared::new();
    let server = Server::start(listener, &shared, config).unwrap();
    Running {
        port,
        shared,
        server,
    }
}

#[derive(Debug)]
struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Reply {
    fn header(&self, name: &str) -> Option<&str> {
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

    fn assert_hardened(&self, what: &str) {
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
        assert!(
            self.headers
                .iter()
                .all(|(k, _)| !k.to_ascii_lowercase().starts_with("access-control-")),
            "{what}: {:?}",
            self.headers
        );
    }
}

fn read_head<R: BufRead>(reader: &mut R) -> Reply {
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

fn connect(port: u16) -> TcpStream {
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

fn get(port: u16, path: &str) -> Reply {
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
    assert!(page
        .matches("<script")
        .all(|_| page.contains("src=\"/app.js\"")));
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
        String::new(),
    ] {
        let reply = send(
            run.port,
            &format!("GET /model HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"),
        );
        assert_eq!(reply.status, 421, "{host:?}");
        assert!(!reply.body.contains("header"), "{host:?}");
        assert!(!reply.body.contains("stations"), "{host:?}");
        reply.assert_hardened(&format!("421 for {host:?}"));
    }
}

#[test]
fn a_missing_host_is_421() {
    let run = start();
    let reply = send(run.port, "GET /model HTTP/1.0\r\n\r\n");
    assert_eq!(reply.status, 421);
    reply.assert_hardened("missing host");
    let reply = send(
        run.port,
        "GET /model HTTP/1.1\r\nAccept: */*\r\nConnection: close\r\n\r\n",
    );
    assert_eq!(reply.status, 421);
}

#[test]
fn a_repeated_host_is_421_even_when_both_are_good() {
    let run = start();
    let port = run.port;
    for raw in [
        format!("GET /model HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"),
        format!("GET /model HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nHost: attacker.example\r\nConnection: close\r\n\r\n"),
        format!("GET /model HTTP/1.1\r\nhost: attacker.example\r\nHOST: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"),
    ] {
        let reply = send(port, &raw);
        assert_eq!(reply.status, 421, "{raw:?}");
        reply.assert_hardened("repeated host");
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

#[test]
fn stopping_does_not_wait_for_open_streams() {
    let mut config = config();
    config.heartbeat = Duration::from_secs(3600);
    let run = start_with(config);
    let streams = open_streams(run.port, 2);
    let (done, stopped) = mpsc::channel();
    let shared = run.shared.clone();
    let stopper = thread::spawn(move || {
        run.server.stop();
        done.send(()).unwrap();
    });
    stopped.recv_timeout(LONG).unwrap();
    stopper.join().unwrap();
    assert!(shared.is_stopped());
    drop(streams);
}

struct Stuck {
    entered: mpsc::Sender<()>,
    release: mpsc::Receiver<()>,
}

impl Write for Stuck {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.entered.send(()).unwrap();
        let _ = self.release.recv();
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_client_that_stops_reading_is_dropped_after_the_stall_window() {
    let shared = Shared::new();
    let (entered, writing) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    let (done, finished) = mpsc::channel();
    let handle = {
        let shared = shared.clone();
        thread::spawn(move || {
            serve_events(
                &shared,
                &config(),
                Stuck {
                    entered,
                    release: blocked,
                },
            );
            done.send(()).unwrap();
        })
    };
    writing.recv_timeout(LONG).unwrap();
    finished.recv_timeout(LONG).unwrap();
    handle.join().unwrap();
    drop(release);
}

struct Broken;

impl Write for Broken {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_client_that_has_gone_ends_its_stream() {
    serve_events(&Shared::new(), &config(), Broken);
}
