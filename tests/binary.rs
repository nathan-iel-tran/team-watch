#![cfg(unix)]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};

const SSH: &str = "198.51.100.7 51234 198.51.100.9 22";

struct Sandbox {
    bin: tempfile::TempDir,
    config: tempfile::TempDir,
    state: tempfile::TempDir,
}

fn script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/bash\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn sandbox() -> Sandbox {
    let sandbox = Sandbox {
        bin: tempfile::tempdir().unwrap(),
        config: tempfile::tempdir().unwrap(),
        state: tempfile::tempdir().unwrap(),
    };
    for tool in ["gh", "team-status", "team-schedule"] {
        script(
            &sandbox.bin.path().join(tool),
            "echo 'fixture only' >&2\nexit 1",
        );
    }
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
fn under_ssh_it_prints_the_tunnel_line_serves_and_opens_nothing() {
    let sandbox = sandbox();
    let opened = sandbox.bin.path().join("opened");
    for opener in ["xdg-open", "open"] {
        script(
            &sandbox.bin.path().join(opener),
            &format!("echo \"$1\" > '{}'", opened.display()),
        );
    }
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
    assert!(!opened.exists());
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
    script(&browser, &format!("echo \"$1\" > '{}'", fifo.display()));
    let mut command = team_watch(&sandbox, &["--port", "0"]);
    command.env("DISPLAY", ":0").env("BROWSER", &browser);
    let mut child = Killed(command.spawn().unwrap());
    let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    let port = url_port(&first);
    assert_eq!(
        fs::read_to_string(&fifo).unwrap(),
        format!("http://127.0.0.1:{port}\n")
    );
}

#[test]
fn no_open_prints_the_url_and_runs_no_opener() {
    let sandbox = sandbox();
    let opened = sandbox.bin.path().join("opened");
    let browser = sandbox.bin.path().join("fake-browser");
    script(&browser, &format!("echo \"$1\" > '{}'", opened.display()));
    let mut command = team_watch(&sandbox, &["--port", "0", "--no-open"]);
    command.env("DISPLAY", ":0").env("BROWSER", &browser);
    let mut child = Killed(command.spawn().unwrap());
    let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    let port = url_port(&first);
    assert!(model(port).starts_with("HTTP/1.1 200"));
    assert!(!opened.exists());
}
