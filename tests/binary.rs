#![cfg(unix)]

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};

use common::fake;

const SSH: &str = "198.51.100.7 51234 198.51.100.9 22";

struct Sandbox {
    bin: tempfile::TempDir,
    config: tempfile::TempDir,
    state: tempfile::TempDir,
}

fn sandbox() -> Sandbox {
    let sandbox = Sandbox {
        bin: tempfile::tempdir().unwrap(),
        config: tempfile::tempdir().unwrap(),
        state: tempfile::tempdir().unwrap(),
    };
    for tool in ["gh", "team-status", "team-schedule"] {
        fake(sandbox.bin.path(), tool, "echo 'fixture only' >&2\nexit 1");
    }
    fake(
        sandbox.bin.path(),
        "claude",
        r#"echo '{"type":"result","is_error":false,"result":"ok"}'"#,
    );
    sandbox
}

fn team_watch(sandbox: &Sandbox, args: &[&str]) -> Command {
    let path = std::env::join_paths(
        std::iter::once(sandbox.bin.path().to_path_buf())
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_team-watch"));
    command
        .args(args)
        .env("PATH", path)
        .env("TEAM_CONFIG_DIR", sandbox.config.path())
        .env("TEAM_STATE_DIR", sandbox.state.path())
        .env_remove("SSH_CONNECTION")
        .env_remove("DISPLAY")
        .env_remove("BROWSER")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    unsafe {
        std::os::unix::process::CommandExt::pre_exec(&mut command, || {
            for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP, libc::SIGQUIT] {
                libc::signal(signal, libc::SIG_DFL);
            }
            Ok(())
        });
    }
    command
}

fn model(port: u16) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .write_all(
            format!("GET /model HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
        .unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    reply
}

fn url_port(line: &str) -> u16 {
    line.rsplit(':').next().unwrap().trim().parse().unwrap()
}

fn within_30_s<T: Send + 'static>(what: &str, work: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, received) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(work());
    });
    received
        .recv_timeout(std::time::Duration::from_secs(30))
        .unwrap_or_else(|_| panic!("{what} did not happen within 30 s"))
}

fn next_line(stream: impl Read + Send + 'static) -> String {
    within_30_s("a line on the stream", move || {
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).map(|_| line)
    })
    .unwrap()
}

struct Killed(Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn a_port_in_use_exits_one_naming_the_port_and_the_flag() {
    let held = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = held.local_addr().unwrap().port().to_string();
    let output = team_watch(&sandbox(), &["--port", &port, "--no-open"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains(&format!("port {port} is in use")),
        "{stderr}"
    );
    assert!(stderr.contains("--port"), "{stderr}");
    assert!(output.stdout.is_empty());
}

#[test]
fn an_unreadable_clock_stops_the_server_with_exit_one_before_it_prints_a_url() {
    let output = team_watch(&sandbox(), &["--port", "0", "--no-open"])
        .env("TEAM_WATCH_NOW", "yesterday")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.starts_with("team-watch: TEAM_WATCH_NOW"), "{stderr}");
    assert!(output.stdout.is_empty());
}

#[test]
fn under_ssh_it_prints_the_tunnel_line_and_serves() {
    let sandbox = sandbox();
    let mut command = team_watch(&sandbox, &["--port", "0"]);
    command.env("SSH_CONNECTION", SSH);
    let mut child = Killed(command.spawn().unwrap());
    let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
    let (mut first, mut second) = (String::new(), String::new());
    stdout.read_line(&mut first).unwrap();
    stdout.read_line(&mut second).unwrap();
    let port = url_port(&first);
    assert_eq!(
        first.trim(),
        format!("team-watch on http://127.0.0.1:{port}")
    );
    assert_eq!(
        second.trim(),
        format!("ssh -L {port}:127.0.0.1:{port} 198.51.100.9")
    );
    let reply = model(port);
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    assert!(reply.contains("\"stations\""));
}

#[test]
fn on_a_desktop_it_opens_the_browser_at_the_url() {
    let sandbox = sandbox();
    let fifo = sandbox.bin.path().join("opened");
    assert!(Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap()
        .success());
    let browser = sandbox.bin.path().join("fake-browser");
    fake(
        sandbox.bin.path(),
        "fake-browser",
        &format!("echo \"$1\" > '{}'", fifo.display()),
    );
    let mut command = team_watch(&sandbox, &["--port", "0"]);
    command.env("DISPLAY", ":0").env("BROWSER", &browser);
    let mut child = Killed(command.spawn().unwrap());
    let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    let port = url_port(&first);
    let opened = within_30_s("the opener running", move || fs::read_to_string(&fifo)).unwrap();
    assert_eq!(opened, format!("http://127.0.0.1:{port}\n"));
}

#[test]
fn a_failing_opener_is_reported_on_stderr_and_the_server_keeps_running() {
    let sandbox = sandbox();
    let browser = sandbox.bin.path().join("failing-browser");
    fake(sandbox.bin.path(), "failing-browser", "exit 3");
    let mut command = team_watch(&sandbox, &["--port", "0"]);
    command.env("DISPLAY", ":0").env("BROWSER", &browser);
    let mut child = Killed(command.spawn().unwrap());
    let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    let port = url_port(&first);
    let report = next_line(child.0.stderr.take().unwrap());
    assert!(report.starts_with("team-watch: "), "{report}");
    assert!(report.contains("failing-browser"), "{report}");
    assert!(report.contains("exit status: 3"), "{report}");
    assert!(!report.contains("127.0.0.1"), "{report}");
    assert!(model(port).starts_with("HTTP/1.1 200"));
    assert!(child.0.try_wait().unwrap().is_none());
}

fn snapshot_to(sandbox: &Sandbox, target: &Path) -> std::process::Output {
    team_watch(sandbox, &["--snapshot", target.to_str().unwrap()])
        .env("TEAM_WATCH_NOW", "2026-12-16T21:00:00Z")
        .env("TZ", "Australia/Sydney")
        .output()
        .unwrap()
}

fn assert_exits_two_naming(output: std::process::Output, target: &Path) {
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.starts_with("team-watch: "), "{stderr}");
    assert!(stderr.contains(&target.display().to_string()), "{stderr}");
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert!(output.stdout.is_empty());
}

#[test]
fn a_snapshot_into_a_missing_directory_exits_two_naming_the_path() {
    let sandbox = sandbox();
    let target = sandbox.state.path().join("no-such-dir/page.html");
    assert_exits_two_naming(snapshot_to(&sandbox, &target), &target);
    assert!(!target.exists());
}

#[test]
fn a_snapshot_onto_a_directory_exits_two_naming_the_path() {
    let sandbox = sandbox();
    let target = sandbox.state.path().to_path_buf();
    assert_exits_two_naming(snapshot_to(&sandbox, &target), &target);
}

#[test]
fn help_names_the_default_port() {
    let output = team_watch(&sandbox(), &["--help"]).output().unwrap();
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("[default: 7341]"), "{help}");
}

fn checkout_build() -> String {
    let head = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output();
    match head {
        Ok(out) if out.status.success() => String::from_utf8(out.stdout).unwrap().trim().to_owned(),
        _ => "unknown (no git checkout)".to_owned(),
    }
}

#[test]
fn version_names_the_commit_it_was_built_from() {
    let output = team_watch(&sandbox(), &["--version"]).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let line = String::from_utf8(output.stdout).unwrap();
    let expected = format!(
        "team-watch {} ({}",
        env!("CARGO_PKG_VERSION"),
        checkout_build()
    );
    assert!(line.starts_with(&expected), "{line}");
    assert!(line.trim_end().ends_with(')'), "{line}");
    assert_eq!(line.lines().count(), 1, "{line}");
}

#[test]
fn a_snapshot_footer_names_the_same_build_as_version() {
    let sandbox = sandbox();
    let target = sandbox.state.path().join("page.html");
    let output = snapshot_to(&sandbox, &target);
    assert!(output.status.code().is_some_and(|c| c <= 1));
    let html = fs::read_to_string(&target).unwrap();
    let marker = "<span data-foot=\"build\">";
    let start = html.find(marker).expect("a build slot in the footer") + marker.len();
    let build = &html[start..html[start..].find("</span>").unwrap() + start];
    assert!(build.starts_with(&checkout_build()), "{build}");
    let version = team_watch(&sandbox, &["--version"]).output().unwrap();
    let line = String::from_utf8(version.stdout).unwrap();
    assert!(line.contains(&format!("({build})")), "{line}");
}

fn spawn_limited(sandbox: &Sandbox, files: u64) -> (Killed, u16) {
    use std::os::unix::process::CommandExt;
    let mut command = team_watch(sandbox, &["--port", "0", "--no-open"]);
    unsafe {
        command.pre_exec(move || {
            let limit = libc::rlimit {
                rlim_cur: files as libc::rlim_t,
                rlim_max: files as libc::rlim_t,
            };
            if libc::setrlimit(libc::RLIMIT_NOFILE, &limit) == 0 {
                Ok(())
            } else {
                Err(std::io::Error::last_os_error())
            }
        });
    }
    let mut child = Killed(command.spawn().unwrap());
    let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    (child, url_port(&first))
}

fn answers_eventually(port: u16) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let alive = TcpStream::connect(("127.0.0.1", port))
            .ok()
            .filter(|s| {
                s.set_read_timeout(Some(std::time::Duration::from_secs(5)))
                    .is_ok()
            })
            .and_then(|mut s| {
                s.write_all(
                    format!("GET /model HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").as_bytes(),
                )
                .ok()?;
                let mut reply = String::new();
                s.read_to_string(&mut reply).ok()?;
                Some(reply.starts_with("HTTP/1.1 200"))
            });
        if alive == Some(true) {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "never answered again");
        std::thread::yield_now();
    }
}

#[test]
fn many_idle_clients_under_a_256_descriptor_limit_do_not_lock_the_server_up() {
    let (_child, port) = spawn_limited(&sandbox(), 256);
    let idle: Vec<TcpStream> = (0..130)
        .map(|_| TcpStream::connect(("127.0.0.1", port)).unwrap())
        .collect();
    drop(idle);
    answers_eventually(port);
}

#[test]
fn running_out_of_descriptors_is_survived_and_recovered_from() {
    let (mut child, port) = spawn_limited(&sandbox(), 40);
    let idle: Vec<TcpStream> = (0..90)
        .map(|_| TcpStream::connect(("127.0.0.1", port)).unwrap())
        .collect();
    assert!(child.0.try_wait().unwrap().is_none());
    drop(idle);
    answers_eventually(port);
    assert!(child.0.try_wait().unwrap().is_none());
}

fn serving(sandbox: &Sandbox) -> (Killed, u16) {
    serving_with(team_watch(sandbox, &["--port", "0", "--no-open"]))
}

fn serving_with(mut command: Command) -> (Killed, u16) {
    let mut child = Killed(command.spawn().unwrap());
    let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    (child, url_port(&first))
}

fn reset(stream: TcpStream) {
    use std::os::fd::AsRawFd;
    let linger = libc::linger {
        l_onoff: 1,
        l_linger: 0,
    };
    let set = unsafe {
        libc::setsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_LINGER,
            std::ptr::addr_of!(linger).cast(),
            std::mem::size_of::<libc::linger>() as libc::socklen_t,
        )
    };
    assert_eq!(set, 0, "{}", std::io::Error::last_os_error());
}

fn open_events(port: u16) -> BufReader<TcpStream> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(30)))
        .unwrap();
    stream
        .write_all(format!("GET /events HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").as_bytes())
        .unwrap();
    BufReader::new(stream)
}

fn next_model_event(events: &mut BufReader<TcpStream>) {
    loop {
        let mut line = String::new();
        assert_ne!(events.read_line(&mut line).unwrap(), 0, "the stream ended");
        if line == "event: model\n" {
            return;
        }
    }
}

fn drain_until_quiet(events: &mut BufReader<TcpStream>, quiet: std::time::Duration) {
    events.get_ref().set_read_timeout(Some(quiet)).unwrap();
    loop {
        let mut line = String::new();
        match events.read_line(&mut line) {
            Ok(0) => panic!("the stream ended"),
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                break
            }
            Err(e) => panic!("{e}"),
        }
    }
    events
        .get_ref()
        .set_read_timeout(Some(std::time::Duration::from_secs(30)))
        .unwrap();
}

fn stderr_after_kill(mut child: Killed) -> String {
    assert!(child.0.try_wait().unwrap().is_none(), "the program exited");
    let mut stderr = child.0.stderr.take().unwrap();
    child.0.kill().unwrap();
    within_30_s("the program's stderr to end", move || {
        let mut text = String::new();
        stderr.read_to_string(&mut text).map(|_| text)
    })
    .unwrap()
}

fn assert_silent(stderr: &str) {
    assert_eq!(stderr, "");
}

#[test]
fn an_event_stream_whose_client_resets_is_not_reported() {
    let sandbox = sandbox();
    let mut command = team_watch(&sandbox, &["--port", "0", "--no-open"]);
    command.env("TEAM_WATCH_LOCAL_EVERY_MS", "500");
    let (child, port) = serving_with(command);
    let mut leaving = open_events(port);
    let mut staying = open_events(port);
    next_model_event(&mut leaving);
    drain_until_quiet(&mut staying, std::time::Duration::from_millis(250));
    reset(leaving.into_inner());
    for _ in 0..3 {
        next_model_event(&mut staying);
    }
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_silent(&stderr_after_kill(child));
}

#[test]
fn a_bad_local_period_stops_the_server_before_it_listens() {
    for bad in ["0", "-5", "1.5", "soon", ""] {
        let output = team_watch(&sandbox(), &["--port", "0", "--no-open"])
            .env("TEAM_WATCH_LOCAL_EVERY_MS", bad)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{bad:?}");
        assert!(output.stdout.is_empty(), "{bad:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.starts_with("team-watch: TEAM_WATCH_LOCAL_EVERY_MS "),
            "{stderr}"
        );
        assert_eq!(stderr.lines().count(), 1, "{stderr}");
    }
}

#[test]
fn the_local_period_sets_how_often_events_arrive() {
    let sandbox = sandbox();
    let mut command = team_watch(&sandbox, &["--port", "0", "--no-open"]);
    command.env("TEAM_WATCH_LOCAL_EVERY_MS", "200");
    let (_child, port) = serving_with(command);
    let mut events = open_events(port);
    drain_until_quiet(&mut events, std::time::Duration::from_millis(100));
    let started = std::time::Instant::now();
    for _ in 0..5 {
        next_model_event(&mut events);
    }
    assert!(
        started.elapsed() < std::time::Duration::from_secs(4),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn a_client_that_resets_before_it_reads_its_answer_is_not_reported() {
    let sandbox = sandbox();
    let (child, port) = serving(&sandbox);
    for _ in 0..40 {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .write_all(format!("GET /model HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").as_bytes())
            .unwrap();
        reset(stream);
    }
    assert!(model(port).starts_with("HTTP/1.1 200"));
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_silent(&stderr_after_kill(child));
}

#[cfg(target_os = "linux")]
#[test]
fn http2_prefaces_do_not_leak_threads_or_descriptors() {
    let sandbox = sandbox();
    let mut command = team_watch(&sandbox, &["--port", "0", "--no-open"]);
    let mut child = Killed(command.spawn().unwrap());
    let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    let port = url_port(&first);
    let pid = child.0.id();
    let count = |what: &str| fs::read_dir(format!("/proc/{pid}/{what}")).unwrap().count();
    answers_eventually(port);
    let (fds, threads) = (count("fd"), count("task"));
    for _ in 0..300 {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .write_all(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n")
            .unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        assert!(reply.starts_with("HTTP/1.1 400"), "{reply}");
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while count("fd") > fds + 8 || count("task") > threads + 4 {
        assert!(
            std::time::Instant::now() < deadline,
            "fds {} (was {fds}), threads {} (was {threads})",
            count("fd"),
            count("task")
        );
        std::thread::yield_now();
    }
}

fn request(port: u16, raw: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.write_all(raw.as_bytes()).unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    reply
}

struct Started {
    child: Killed,
    port: u16,
    root_line: String,
    link: String,
}

fn started_chat(sandbox: &Sandbox, args: &[&str], root: &Path) -> Started {
    let mut command = team_watch(sandbox, args);
    command.env("TEAM_WATCH_CHAT_ROOT", root);
    let mut child = Killed(command.spawn().unwrap());
    let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
    let (mut first, mut second, mut third) = (String::new(), String::new(), String::new());
    stdout.read_line(&mut first).unwrap();
    if args.contains(&"--chat") {
        stdout.read_line(&mut second).unwrap();
        stdout.read_line(&mut third).unwrap();
    }
    Started {
        child,
        port: url_port(&first),
        root_line: second,
        link: third,
    }
}

fn started(sandbox: &Sandbox, args: &[&str], root: &Path) -> (Killed, u16, String) {
    let Started {
        child,
        port,
        root_line,
        ..
    } = started_chat(sandbox, args, root);
    (child, port, root_line)
}

fn link_token(line: &str) -> String {
    let prefix = "chat link (works once): ";
    let url = line
        .trim()
        .strip_prefix(prefix)
        .unwrap_or_else(|| panic!("{line:?}"));
    url.split_once("/?chat=").unwrap().1.to_string()
}

fn cookie_for(port: u16, link: &str) -> String {
    let reply = request(
        port,
        &format!(
            "GET /?chat={link} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        ),
    );
    assert!(reply.starts_with("HTTP/1.1 302"), "{reply}");
    let line = reply
        .lines()
        .find_map(|line| line.strip_prefix("Set-Cookie: "))
        .unwrap_or_else(|| panic!("{reply}"));
    line.split(';').next().unwrap().to_string()
}

#[test]
fn chat_hands_the_owner_a_one_use_link_and_guards_the_routes() {
    let sandbox = sandbox();
    let root = tempfile::tempdir().unwrap();
    let started = started_chat(
        &sandbox,
        &["--port", "0", "--no-open", "--chat"],
        root.path(),
    );
    let (_child, port) = (&started.child, started.port);
    let canonical = root.path().canonicalize().unwrap();
    assert_eq!(
        started.root_line.trim(),
        format!("chat on, root {}", canonical.display())
    );
    let link = link_token(&started.link);
    assert_eq!(link.len(), 64, "{link}");
    let page = request(
        port,
        &format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"),
    );
    assert!(!page.contains(&link) && !page.contains("team-watch-chat"));
    let post = |extra: &str| {
        let body = format!(
            r#"{{"path":{:?},"prompt":"hi"}}"#,
            canonical.to_str().unwrap()
        );
        request(
            port,
            &format!(
                "POST /chat HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n{body}",
                body.len()
            ),
        )
    };
    assert!(post("").starts_with("HTTP/1.1 403"));
    let origin = format!("Origin: http://127.0.0.1:{port}\r\n");
    assert!(post(&origin).starts_with("HTTP/1.1 401"));
    let wrong = post(&format!("{origin}Cookie: team_watch_chat={link}\r\n"));
    assert!(wrong.starts_with("HTTP/1.1 401"), "{wrong}");
    let cookie = cookie_for(port, &link);
    let started = post(&format!("{origin}Cookie: {cookie}\r\n"));
    assert!(started.starts_with("HTTP/1.1 200"), "{started}");
    assert!(started.contains(r#""turn":"t1""#), "{started}");
    let again = request(
        port,
        &format!(
            "GET /?chat={link} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        ),
    );
    assert!(again.starts_with("HTTP/1.1 403"), "{again}");
}

#[test]
fn chat_exits_two_when_claude_is_not_on_path() {
    let sandbox = sandbox();
    let root = tempfile::tempdir().unwrap();
    let empty = tempfile::tempdir().unwrap();
    let output = team_watch(&sandbox, &["--port", "0", "--no-open", "--chat"])
        .env("PATH", empty.path())
        .env("TEAM_WATCH_CHAT_ROOT", root.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("claude") && stderr.contains("PATH"),
        "{stderr}"
    );
    assert!(output.stdout.is_empty());
}

#[test]
fn a_turn_timeout_that_is_not_a_positive_whole_number_exits_two() {
    let sandbox = sandbox();
    let root = tempfile::tempdir().unwrap();
    for value in ["0", "-1", "soon", "1.5"] {
        let output = team_watch(&sandbox, &["--port", "0", "--no-open", "--chat"])
            .env("TEAM_WATCH_CHAT_ROOT", root.path())
            .env("TEAM_WATCH_CHAT_TURN_TIMEOUT", value)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{value:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains("TEAM_WATCH_CHAT_TURN_TIMEOUT"), "{stderr}");
    }
}

const HANG: &str = r#"dir="$(dirname "$0")"
sleep 300 &
echo "$$ $!" > "$dir/pids"
wait"#;

fn start_request(port: u16, cookie: &str, root: &Path) -> String {
    let body = format!(
        r#"{{"path":{:?},"prompt":"hi"}}"#,
        root.canonicalize().unwrap().to_str().unwrap()
    );
    request(
        port,
        &format!(
            "POST /chat HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nCookie: {cookie}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ),
    )
}

fn within(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..300 {
        if done() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("{what} did not happen within 15 s");
}

#[test]
fn a_signal_ends_the_live_children_and_team_watch_exits_with_it() {
    for (signal, code) in [
        (libc::SIGTERM, 143),
        (libc::SIGINT, 130),
        (libc::SIGHUP, 129),
        (libc::SIGQUIT, 131),
    ] {
        let sandbox = sandbox();
        fake(sandbox.bin.path(), "claude", HANG);
        let root = tempfile::tempdir().unwrap();
        let live = started_chat(
            &sandbox,
            &["--port", "0", "--no-open", "--chat"],
            root.path(),
        );
        let (mut child, port) = (live.child, live.port);
        let cookie = cookie_for(port, &link_token(&live.link));
        let reply = start_request(port, &cookie, root.path());
        assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
        let pids = sandbox.bin.path().join("pids");
        within("the fake claude's pids", || {
            fs::read_to_string(&pids).is_ok_and(|text| text.trim().contains(' '))
        });
        let text = fs::read_to_string(&pids).unwrap();
        let pids: Vec<i32> = text
            .split_whitespace()
            .map(|p| p.parse().unwrap())
            .collect();
        assert!(pids.iter().all(|pid| common::alive(*pid)));
        assert_eq!(unsafe { libc::kill(child.0.id() as i32, signal) }, 0);
        let mut status = None;
        within("team-watch exiting", || {
            status = child.0.try_wait().unwrap();
            status.is_some()
        });
        assert_eq!(status.unwrap().code(), Some(code), "signal {signal}");
        within("the children being gone", || {
            pids.iter().all(|pid| !common::alive(*pid))
        });
    }
}

const DEAF: &str = r#"trap '' TERM
dir="$(dirname "$0")"
echo "$$ $$" > "$dir/pids"
while :; do sleep 0.2; done"#;

#[test]
fn a_second_signal_while_the_turns_end_exits_at_once() {
    let sandbox = sandbox();
    fake(sandbox.bin.path(), "claude", DEAF);
    let root = tempfile::tempdir().unwrap();
    let live = started_chat(
        &sandbox,
        &["--port", "0", "--no-open", "--chat"],
        root.path(),
    );
    let (mut child, port) = (live.child, live.port);
    let cookie = cookie_for(port, &link_token(&live.link));
    let reply = start_request(port, &cookie, root.path());
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    let pids = sandbox.bin.path().join("pids");
    within("the fake claude's pids", || {
        fs::read_to_string(&pids).is_ok_and(|text| text.trim().contains(' '))
    });
    let pid: i32 = fs::read_to_string(&pids)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let id = child.0.id() as i32;
    assert_eq!(unsafe { libc::kill(id, libc::SIGINT) }, 0);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(
        child.0.try_wait().unwrap().is_none(),
        "ended before the grace"
    );
    let second = std::time::Instant::now();
    assert_eq!(unsafe { libc::kill(id, libc::SIGINT) }, 0);
    let mut status = None;
    within("team-watch exiting", || {
        status = child.0.try_wait().unwrap();
        status.is_some()
    });
    assert!(second.elapsed() < std::time::Duration::from_millis(1500));
    assert_eq!(status.unwrap().code(), Some(130));
    unsafe { libc::kill(pid, libc::SIGKILL) };
}

#[test]
fn a_sighup_that_was_inherited_ignored_stays_ignored() {
    let sandbox = sandbox();
    let root = tempfile::tempdir().unwrap();
    let mut command = team_watch(&sandbox, &["--port", "0", "--no-open", "--chat"]);
    command.env("TEAM_WATCH_CHAT_ROOT", root.path());
    unsafe {
        std::os::unix::process::CommandExt::pre_exec(&mut command, || {
            libc::signal(libc::SIGHUP, libc::SIG_IGN);
            Ok(())
        });
    }
    let mut child = Killed(command.spawn().unwrap());
    let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
    for _ in 0..3 {
        stdout.read_line(&mut String::new()).unwrap();
    }
    assert_eq!(unsafe { libc::kill(child.0.id() as i32, libc::SIGHUP) }, 0);
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(child.0.try_wait().unwrap().is_none(), "SIGHUP ended it");
    assert_eq!(unsafe { libc::kill(child.0.id() as i32, libc::SIGQUIT) }, 0);
    let mut status = None;
    within("team-watch exiting on SIGQUIT", || {
        status = child.0.try_wait().unwrap();
        status.is_some()
    });
    assert_eq!(status.unwrap().code(), Some(131));
}

#[cfg(target_os = "linux")]
#[test]
fn a_killed_team_watch_takes_the_child_with_it_on_linux() {
    let sandbox = sandbox();
    fake(sandbox.bin.path(), "claude", HANG);
    let root = tempfile::tempdir().unwrap();
    let live = started_chat(
        &sandbox,
        &["--port", "0", "--no-open", "--chat"],
        root.path(),
    );
    let (mut child, port) = (live.child, live.port);
    let cookie = cookie_for(port, &link_token(&live.link));
    let reply = start_request(port, &cookie, root.path());
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    let file = sandbox.bin.path().join("pids");
    within("the fake claude's pids", || {
        fs::read_to_string(&file).is_ok_and(|text| text.trim().contains(' '))
    });
    let text = fs::read_to_string(&file).unwrap();
    let pids: Vec<i32> = text
        .split_whitespace()
        .map(|p| p.parse().unwrap())
        .collect();
    child.0.kill().unwrap();
    child.0.wait().unwrap();
    within("the child being gone", || !common::alive(pids[0]));
    unsafe { libc::kill(pids[1], libc::SIGKILL) };
}

#[test]
fn chat_starts_with_a_root_variable_when_home_and_the_config_dirs_are_unset() {
    let sandbox = sandbox();
    let root = tempfile::tempdir().unwrap();
    let mut command = team_watch(&sandbox, &["--port", "0", "--no-open", "--chat"]);
    command
        .env("TEAM_WATCH_CHAT_ROOT", root.path())
        .env_remove("HOME")
        .env_remove("TEAM_CONFIG_DIR")
        .env_remove("TEAM_STATE_DIR")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("XDG_STATE_HOME");
    let mut child = Killed(command.spawn().unwrap());
    let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
    let (mut first, mut second) = (String::new(), String::new());
    stdout.read_line(&mut first).unwrap();
    stdout.read_line(&mut second).unwrap();
    let canonical = root.path().canonicalize().unwrap();
    assert_eq!(
        second.trim(),
        format!("chat on, root {}", canonical.display())
    );
    assert!(child.0.try_wait().unwrap().is_none());
}

#[test]
fn without_chat_the_page_has_no_token_and_a_post_is_405() {
    let sandbox = sandbox();
    let root = tempfile::tempdir().unwrap();
    let (_child, port, _) = started(&sandbox, &["--port", "0", "--no-open"], root.path());
    let page = request(
        port,
        &format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"),
    );
    assert!(!page.contains("team-watch-chat"));
    let post = request(
        port,
        &format!("POST /chat HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
    );
    assert!(post.starts_with("HTTP/1.1 405"), "{post}");
    assert!(post.contains("Allow: GET\r\n"));
}

#[test]
fn chat_with_a_bad_root_exits_two_naming_it_and_serves_nothing() {
    let sandbox = sandbox();
    let output = team_watch(&sandbox, &["--port", "0", "--no-open", "--chat"])
        .env("TEAM_WATCH_CHAT_ROOT", "relative/root")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("relative/root"), "{stderr}");
    assert!(output.stdout.is_empty());
}

#[test]
fn chat_does_not_combine_with_the_one_shot_modes() {
    let sandbox = sandbox();
    let file = sandbox.state.path().join("out.html");
    for args in [
        vec!["--chat", "--once"],
        vec!["--chat", "--snapshot", file.to_str().unwrap()],
    ] {
        let output = team_watch(&sandbox, &args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
    }
}

fn chat_with_opener(
    sandbox: &Sandbox,
    runtime: &Path,
    browser: &Path,
    root: &Path,
) -> (Killed, u16, String) {
    let mut command = team_watch(sandbox, &["--port", "0", "--chat"]);
    command
        .env("TEAM_WATCH_CHAT_ROOT", root)
        .env("XDG_RUNTIME_DIR", runtime)
        .env("DISPLAY", ":0")
        .env("BROWSER", browser);
    let mut child = Killed(command.spawn().unwrap());
    let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
    let (mut first, mut second, mut third) = (String::new(), String::new(), String::new());
    stdout.read_line(&mut first).unwrap();
    stdout.read_line(&mut second).unwrap();
    stdout.read_line(&mut third).unwrap();
    (child, url_port(&first), third)
}

#[cfg(target_os = "linux")]
#[test]
fn the_chat_opener_gets_a_private_redirect_page_and_never_the_link() {
    use std::os::unix::fs::PermissionsExt;
    let sandbox = sandbox();
    let root = tempfile::tempdir().unwrap();
    let runtime = tempfile::tempdir().unwrap();
    let fifo = sandbox.bin.path().join("opened");
    assert!(Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap()
        .success());
    let browser = sandbox.bin.path().join("fake-browser");
    fake(
        sandbox.bin.path(),
        "fake-browser",
        &format!(
            "echo \"$#:$1\" > '{}'\ncat /proc/$$/cmdline | tr '\\0' ' ' > '{}/cmdline'",
            fifo.display(),
            sandbox.bin.path().display()
        ),
    );
    let (mut child, port, link_line) =
        chat_with_opener(&sandbox, runtime.path(), &browser, root.path());
    let link = link_token(&link_line);
    let opened = within_30_s("the opener running", move || fs::read_to_string(&fifo)).unwrap();
    let (count, page) = opened.trim().split_once(':').unwrap();
    assert_eq!(count, "1");
    assert!(!opened.contains(&link), "{opened}");
    let page = Path::new(page);
    assert!(page.starts_with(runtime.path()), "{page:?}");
    assert_eq!(
        fs::metadata(page).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let dir = page.parent().unwrap();
    assert_eq!(
        fs::metadata(dir).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let body = fs::read_to_string(page).unwrap();
    assert!(
        body.contains(&format!(
            "content=\"0;url=http://127.0.0.1:{port}/?chat={link}\""
        )),
        "{body}"
    );
    within("the opener's command line", || {
        fs::read_to_string(sandbox.bin.path().join("cmdline")).is_ok_and(|text| !text.is_empty())
    });
    let cmdline = fs::read_to_string(sandbox.bin.path().join("cmdline")).unwrap();
    assert!(!cmdline.contains(&link), "{cmdline}");
    assert!(cookie_for(port, &link).starts_with("team_watch_chat_"));
    assert_eq!(exit_code_after_sigterm(&mut child), Some(143));
    assert!(!dir.exists(), "{dir:?} is still there");
    assert_eq!(fs::read_dir(runtime.path()).unwrap().count(), 0);
}

fn exit_code_after_sigterm(child: &mut Killed) -> Option<i32> {
    assert_eq!(unsafe { libc::kill(child.0.id() as i32, libc::SIGTERM) }, 0);
    let mut status = None;
    within("team-watch exiting", || {
        status = child.0.try_wait().unwrap();
        status.is_some()
    });
    status.unwrap().code()
}

#[test]
fn a_page_directory_that_cannot_be_removed_at_exit_is_reported_without_the_link() {
    use std::os::unix::fs::PermissionsExt;
    let sandbox = sandbox();
    let root = tempfile::tempdir().unwrap();
    let runtime = tempfile::tempdir().unwrap();
    let opened = sandbox.bin.path().join("opened");
    let browser = sandbox.bin.path().join("fake-browser");
    fake(
        sandbox.bin.path(),
        "fake-browser",
        &format!("echo \"$1\" > '{}'", opened.display()),
    );
    let (mut child, _, link_line) =
        chat_with_opener(&sandbox, runtime.path(), &browser, root.path());
    let link = link_token(&link_line);
    within("the opener running", || {
        fs::read_to_string(&opened).is_ok_and(|text| text.ends_with('\n'))
    });
    let page = std::path::PathBuf::from(fs::read_to_string(&opened).unwrap().trim());
    let dir = page.parent().unwrap();
    assert!(page.exists());
    fs::set_permissions(runtime.path(), fs::Permissions::from_mode(0o500)).unwrap();
    let code = exit_code_after_sigterm(&mut child);
    fs::set_permissions(runtime.path(), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(code, Some(143));
    let mut stderr = child.0.stderr.take().unwrap();
    let report = within_30_s("the program's stderr to end", move || {
        let mut text = String::new();
        stderr.read_to_string(&mut text).map(|_| text)
    })
    .unwrap();
    assert!(
        report.contains(&format!("team-watch: cannot remove {}: ", dir.display())),
        "{report}"
    );
    assert!(!report.contains(&link), "{report}");
    assert!(dir.exists());
    assert!(!page.exists());
}

#[cfg(target_os = "linux")]
#[test]
fn a_start_that_fails_after_the_page_is_written_returns_from_main_and_leaves_no_page() {
    let sandbox = sandbox();
    let root = tempfile::tempdir().unwrap();
    let runtime = tempfile::tempdir().unwrap();
    let marker = sandbox.bin.path().join("ran");
    fake(
        sandbox.bin.path(),
        "fake-browser",
        &format!("touch '{}'", marker.display()),
    );
    let mut command = team_watch(&sandbox, &["--port", "0", "--chat"]);
    command
        .env("TEAM_WATCH_CHAT_ROOT", root.path())
        .env("XDG_RUNTIME_DIR", runtime.path())
        .env("DISPLAY", ":0")
        .env("BROWSER", sandbox.bin.path().join("fake-browser"))
        .stdout(
            fs::OpenOptions::new()
                .write(true)
                .open("/dev/full")
                .unwrap(),
        );
    let output = within_30_s("team-watch exiting", move || command.output()).unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.starts_with("team-watch: stdout: "), "{stderr}");
    assert!(!marker.exists());
    assert_eq!(fs::read_dir(runtime.path()).unwrap().count(), 0);
}

#[test]
fn a_chat_page_that_cannot_be_written_is_reported_and_no_opener_runs() {
    let sandbox = sandbox();
    let root = tempfile::tempdir().unwrap();
    let runtime = tempfile::tempdir().unwrap();
    let missing = runtime.path().join("missing");
    let marker = sandbox.bin.path().join("ran");
    let browser = sandbox.bin.path().join("fake-browser");
    fake(
        sandbox.bin.path(),
        "fake-browser",
        &format!("touch '{}'", marker.display()),
    );
    let (mut child, port, link_line) = chat_with_opener(&sandbox, &missing, &browser, root.path());
    let link = link_token(&link_line);
    let report = next_line(child.0.stderr.take().unwrap());
    assert!(
        report.starts_with(&format!(
            "team-watch: no browser opened, the chat link stays on the terminal: cannot create {}/team-watch-",
            missing.display()
        )),
        "{report}"
    );
    assert!(!report.contains(&link), "{report}");
    assert!(model(port).starts_with("HTTP/1.1 200"));
    assert!(!marker.exists());
    assert!(cookie_for(port, &link).starts_with("team_watch_chat_"));
    assert_eq!(exit_code_after_sigterm(&mut child), Some(143));
    assert!(!missing.exists());
}
