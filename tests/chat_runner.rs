use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
use team_watch::live::{Shared, RING_BYTES, RING_EVENTS};
use team_watch::runner::Runner;

use crate::chat::{chatty, cookie, refused, Chatty, Req, TOKEN};
use crate::common::alive;
use crate::server::{connect, read_head};

const HANG: &str = r#"dir="$(dirname "$0")"
sleep 300 &
echo "$$ $!" > "$dir/pids.$$"
echo "{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"hang-$$\"}"
wait"#;

const DEAF: &str = r#"trap '' TERM
dir="$(dirname "$0")"
echo "$$ $$" > "$dir/pids.$$"
echo "{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"deaf-$$\"}"
while :; do sleep 0.2; done"#;

pub(crate) struct Frame {
    id: Option<u64>,
    event: String,
    data: String,
}

impl Frame {
    pub(crate) fn id(&self) -> u64 {
        self.id.unwrap_or(0)
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.data).unwrap()
    }

    pub(crate) fn kind(&self) -> String {
        match self.event.as_str() {
            "chat" => self.json()["type"].as_str().unwrap().to_string(),
            other => other.to_string(),
        }
    }
}

pub(crate) struct Events(BufReader<TcpStream>);

impl Events {
    pub(crate) fn open(port: u16, target: &str, extra: &str) -> Self {
        let mut stream = connect(port);
        let request = format!(
            "GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: {}\r\n{extra}Connection: close\r\n\r\n",
            cookie(TOKEN)
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut reader = BufReader::new(stream);
        let reply = read_head(&mut reader);
        assert_eq!(reply.status, 200);
        Self(reader)
    }

    fn frame(&mut self) -> Frame {
        let mut frame = Frame {
            id: None,
            event: String::new(),
            data: String::new(),
        };
        loop {
            let mut line = String::new();
            assert_ne!(self.0.read_line(&mut line).unwrap(), 0, "stream ended");
            let line = line.trim_end();
            if line.is_empty() && !frame.event.is_empty() {
                return frame;
            }
            if let Some(id) = line.strip_prefix("id: ") {
                frame.id = Some(id.parse().unwrap());
            } else if let Some(event) = line.strip_prefix("event: ") {
                frame.event = event.to_string();
            } else if let Some(data) = line.strip_prefix("data: ") {
                frame.data = data.to_string();
            }
        }
    }

    fn until(&mut self, done: impl Fn(&[Frame]) -> bool) -> Vec<Frame> {
        let mut frames = Vec::new();
        while !done(&frames) {
            frames.push(self.frame());
        }
        frames
    }

    pub(crate) fn until_exits(&mut self, exits: usize) -> Vec<Frame> {
        self.until(|frames| frames.iter().filter(|f| f.kind() == "exit").count() >= exits)
    }

    fn until_kind(&mut self, kind: &str) -> Vec<Frame> {
        self.until(|frames| frames.iter().any(|f| f.kind() == kind))
    }
}

fn chat_kinds(frames: &[Frame]) -> Vec<String> {
    frames
        .iter()
        .filter(|f| f.event == "chat")
        .map(Frame::kind)
        .collect()
}

fn chat_ids(frames: &[Frame]) -> Vec<u64> {
    frames
        .iter()
        .filter(|f| f.event == "chat")
        .map(|f| f.id.unwrap())
        .collect()
}

fn json(reply: &crate::server::Reply) -> Value {
    serde_json::from_str(&reply.body).unwrap()
}

pub(crate) fn start(c: &Chatty, session: Option<&str>) -> crate::server::Reply {
    let mut text = serde_json::json!({"path": c.root.join("app"), "prompt": "hello"});
    if let Some(id) = session {
        text["session_id"] = serde_json::json!(id);
    }
    Req::start(c, &text.to_string()).send(c.run.port)
}

fn stop(c: &Chatty, session: &str) -> crate::server::Reply {
    Req::stop(c, &serde_json::json!({"session_id": session}).to_string()).send(c.run.port)
}

fn session_of(frames: &[Frame]) -> String {
    let found = frames.iter().find(|f| f.kind() == "session").unwrap();
    found.json()["session_id"].as_str().unwrap().to_string()
}

fn pid_pairs(c: &Chatty, want: usize) -> Vec<(i32, i32)> {
    pid_pairs_in(c.bin.path(), want)
}

fn pid_pairs_in(dir: &std::path::Path, want: usize) -> Vec<(i32, i32)> {
    for _ in 0..500 {
        let pairs: Vec<(i32, i32)> = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("pids."))
            .filter_map(|entry| fs::read_to_string(entry.path()).ok())
            .filter_map(|text| {
                let (a, b) = text.trim().split_once(' ')?;
                Some((a.parse().ok()?, b.parse().ok()?))
            })
            .collect();
        if pairs.len() >= want {
            return pairs;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("the fake claude did not write its pids");
}

fn gone(pid: i32) -> bool {
    (0..100).any(|_| {
        thread::sleep(Duration::from_millis(50));
        !alive(pid)
    })
}

fn wait_for_slot(c: &Chatty) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if start(c, None).status != 429 {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("the slot never freed");
}

#[test]
fn a_turn_runs_claude_with_the_argv_stdin_and_cwd_the_design_names() {
    let c = chatty();
    let reply = start(&c, None);
    refused(&reply, 200, "start");
    assert_eq!(
        json(&reply),
        serde_json::json!({"turn": "t1", "session_id": null})
    );
    Events::open(c.run.port, "/events", "").until_exits(1);
    let log = fs::read_to_string(c.bin.path().join("calls.log")).unwrap();
    let args = "-p --output-format stream-json --verbose --permission-prompts none";
    assert!(log.contains(&format!("ARGS: {args}\n")), "{log}");
    assert!(
        log.contains(&format!("CWD: {}\n", c.root.join("app").display())),
        "{log}"
    );
    assert!(log.contains("STDIN: hello\n"), "{log}");
    for forbidden in ["--resume", "dangerously", "bypass"] {
        assert!(!log.contains(forbidden), "{forbidden}: {log}");
    }
}

#[test]
fn a_session_id_is_passed_as_one_resume_argument() {
    let c = chatty();
    let reply = start(&c, Some("sess-abc"));
    refused(&reply, 200, "resume");
    assert_eq!(json(&reply)["session_id"], "sess-abc");
    Events::open(c.run.port, "/events", "").until_exits(1);
    let log = fs::read_to_string(c.bin.path().join("calls.log")).unwrap();
    assert!(
        log.contains("ARGS: -p --output-format stream-json --verbose --permission-prompts none --resume sess-abc\n"),
        "{log}"
    );
}

#[test]
fn the_recorded_stream_becomes_chat_events_in_order() {
    let c = chatty();
    refused(&start(&c, None), 200, "start");
    let frames = Events::open(c.run.port, "/events", "").until_exits(1);
    assert_eq!(
        chat_kinds(&frames),
        [
            "session",
            "text",
            "tool_use",
            "tool_result",
            "text",
            "result",
            "exit"
        ]
    );
    assert_eq!(chat_ids(&frames), (1..=7).collect::<Vec<u64>>());
    let chat: Vec<Value> = frames
        .iter()
        .filter(|f| f.event == "chat")
        .map(Frame::json)
        .collect();
    assert!(chat.iter().all(|e| e["turn"] == "t1"));
    assert_eq!(chat[0]["session_id"], "sess-abc");
    assert_eq!(chat[1]["text"], "Listing the files.");
    assert_eq!(chat[2]["name"], "Bash");
    assert_eq!(chat[2]["id"], "toolu_1");
    assert_eq!(chat[2]["input"], serde_json::json!({"command": "ls"}));
    assert_eq!(chat[3]["id"], "toolu_1");
    assert_eq!(chat[3]["content"], "a.txt\nb.txt");
    assert_eq!(chat[3]["is_error"], false);
    assert_eq!(chat[4]["text"], "Two files: <b>a</b> and b.");
    assert_eq!(chat[5]["is_error"], false);
    assert_eq!(chat[6]["code"], 0);
    assert_eq!(chat[6]["signal"], Value::Null);
}

#[test]
fn a_chat_event_does_not_bump_the_board_generation_or_send_the_board_again() {
    let c = chatty();
    let generation = c.run.shared.generation();
    let mut events = Events::open(c.run.port, "/events", "");
    assert_eq!(events.frame().kind(), "model");
    refused(&start(&c, None), 200, "start");
    let frames = events.until_exits(1);
    assert_eq!(chat_kinds(&frames).len(), 7);
    assert!(
        frames.iter().all(|f| f.event == "chat"),
        "a model event came with the chat"
    );
    assert_eq!(c.run.shared.generation(), generation);
}

#[test]
fn the_token_never_appears_in_the_event_stream() {
    let c = chatty();
    refused(&start(&c, None), 200, "start");
    let frames = Events::open(c.run.port, "/events", "").until_exits(1);
    let all: String = frames
        .iter()
        .map(|f| format!("{}{}", f.event, f.data))
        .collect();
    assert!(!all.contains(TOKEN));
    assert!(!all.contains(crate::chat::LINK));
}

#[test]
fn a_reconnect_replays_from_last_event_id_or_since() {
    let c = chatty();
    refused(&start(&c, None), 200, "start");
    Events::open(c.run.port, "/events", "").until_exits(1);
    let replay = |target: &str, extra: &str, want: usize| {
        let mut events = Events::open(c.run.port, target, extra);
        let frames = events.until(|f| chat_ids(f).len() >= want);
        let ids = chat_ids(&frames);
        thread::sleep(Duration::from_millis(60));
        ids
    };
    assert_eq!(replay("/events", "", 7), (1..=7).collect::<Vec<u64>>());
    assert_eq!(replay("/events", "Last-Event-ID: 5\r\n", 2), [6, 7]);
    assert_eq!(replay("/events?since=5", "", 2), [6, 7]);
    assert_eq!(replay("/events?since=2", "Last-Event-ID: 6\r\n", 1), [7]);
    assert_eq!(
        replay("/events", "Last-Event-ID: 999\r\n", 7),
        (1..=7).collect::<Vec<u64>>()
    );
    let bad = crate::server::get(c.run.port, "/events?since=abc");
    refused(&bad, 400, "bad since");
}

#[test]
fn a_reconnect_gets_events_published_after_it_connected() {
    let c = chatty();
    refused(&start(&c, None), 200, "start");
    c.idle();
    let mut events = Events::open(c.run.port, "/events", "Last-Event-ID: 7\r\n");
    assert_eq!(events.frame().kind(), "model");
    refused(&start(&c, None), 200, "second");
    let frames = events.until_exits(1);
    assert_eq!(chat_ids(&frames), (8..=14).collect::<Vec<u64>>());
}

#[test]
fn a_third_turn_gets_429_and_a_freed_slot_takes_another() {
    let c = chatty();
    c.claude(HANG);
    let first = start(&c, None);
    let second = start(&c, None);
    refused(&first, 200, "first");
    refused(&second, 200, "second");
    assert_ne!(json(&first)["turn"], json(&second)["turn"]);
    refused(&start(&c, None), 429, "third");
    let mut events = Events::open(c.run.port, "/events", "");
    let frames = events.until(|f| f.iter().filter(|f| f.kind() == "session").count() >= 2);
    let id = session_of(&frames);
    refused(&stop(&c, &id), 200, "stop one");
    events.until_exits(1);
    wait_for_slot(&c);
}

#[test]
fn a_child_that_cannot_start_is_500_and_frees_its_slot() {
    let c = crate::chat::chatty_with(|config| {
        let nowhere = std::path::Path::new("/no-such-bin-dir-for-team-watch");
        config.runner = Runner::new().with_only_path(nowhere).unwrap();
    });
    for _ in 0..3 {
        let reply = start(&c, None);
        refused(&reply, 500, "no claude");
        assert!(reply.body.contains("claude"), "{}", reply.body);
    }
    assert_eq!(c.run.server.turns().running(), 0);
    assert_eq!(c.run.shared.chat_since(None).1, 0);
}

#[test]
fn a_session_with_a_running_turn_cannot_start_another() {
    let c = chatty();
    c.claude(HANG);
    refused(&start(&c, Some("dup-1")), 200, "first");
    refused(&start(&c, Some("dup-1")), 409, "second");
}

#[test]
fn stop_kills_the_whole_process_group() {
    let c = chatty();
    c.claude(HANG);
    refused(&start(&c, None), 200, "start");
    let mut events = Events::open(c.run.port, "/events", "");
    let id = session_of(&events.until_kind("session"));
    let [(leader, grandchild)] = pid_pairs(&c, 1)[..] else {
        panic!("one turn, one pair");
    };
    assert!(alive(leader) && alive(grandchild));
    let reply = stop(&c, &id);
    refused(&reply, 200, "stop");
    assert_eq!(json(&reply)["turn"], "t1");
    let frames = events.until_exits(1);
    let exit = frames.iter().find(|f| f.kind() == "exit").unwrap().json();
    assert_eq!(exit["signal"], 15, "{exit}");
    assert!(gone(leader), "the child is still running");
    assert!(
        gone(grandchild),
        "a process the child started is still running"
    );
    refused(&stop(&c, &id), 404, "stop again");
    refused(&stop(&c, "never-seen"), 404, "unknown");
}

#[test]
fn a_child_that_ignores_sigterm_is_killed_after_two_seconds() {
    let c = chatty();
    c.claude(DEAF);
    refused(&start(&c, None), 200, "start");
    let mut events = Events::open(c.run.port, "/events", "");
    let id = session_of(&events.until_kind("session"));
    let [(leader, _)] = pid_pairs(&c, 1)[..] else {
        panic!("one turn, one pair");
    };
    let asked = Instant::now();
    refused(&stop(&c, &id), 200, "stop");
    let frames = events.until_exits(1);
    let waited = asked.elapsed();
    let exit = frames.iter().find(|f| f.kind() == "exit").unwrap().json();
    assert_eq!(exit["signal"], 9, "{exit}");
    assert!(waited >= Duration::from_millis(1800), "{waited:?}");
    assert!(waited < Duration::from_secs(8), "{waited:?}");
    assert!(gone(leader));
}

#[test]
fn bad_output_becomes_error_events_and_the_turn_carries_on() {
    let c = chatty();
    c.claude(
        r#"echo 'not json'
echo '[1,2]'
echo '{"type":"assistant","message":{}}'
echo '{"type":"assistant","message":{"content":[{"type":"text","text":"still here"}]}}'
printf '\377\376\n'
head -c 1100000 /dev/zero | tr '\0' x
echo
echo '{"type":"result","is_error":true,"result":"boom"}'
echo oops >&2
exit 3"#,
    );
    refused(&start(&c, None), 200, "start");
    let frames = Events::open(c.run.port, "/events", "").until_exits(1);
    assert_eq!(
        chat_kinds(&frames),
        ["error", "error", "error", "text", "error", "error", "result", "exit"]
    );
    let chat: Vec<Value> = frames
        .iter()
        .filter(|f| f.event == "chat")
        .map(Frame::json)
        .collect();
    assert!(chat[0]["message"]
        .as_str()
        .unwrap()
        .starts_with("malformed line"));
    assert_eq!(chat[3]["text"], "still here");
    assert!(chat[5]["message"].as_str().unwrap().contains("dropped"));
    assert_eq!(chat[6]["is_error"], true);
    assert_eq!(chat[7]["code"], 3);
    assert_eq!(chat[7]["stderr"], "oops");
}

#[test]
fn the_ring_numbers_from_one_and_never_touches_the_board_generation() {
    let shared = Shared::new();
    assert_eq!(shared.publish_chat("a".into()), 1);
    assert_eq!(shared.publish_chat("b".into()), 2);
    assert_eq!(shared.generation(), 0);
    let (events, newest) = shared.chat_since(None);
    assert_eq!(events, [(1, "a".to_string()), (2, "b".to_string())]);
    assert_eq!(newest, 2);
    assert_eq!(shared.chat_since(Some(1)).0, [(2, "b".to_string())]);
    assert_eq!(shared.chat_since(Some(2)).0, []);
    assert_eq!(shared.chat_since(Some(50)).0.len(), 2);
}

#[test]
fn the_ring_keeps_at_most_2000_events() {
    let shared = Shared::new();
    for n in 0..RING_EVENTS + 500 {
        shared.publish_chat(n.to_string());
    }
    let (events, newest) = shared.chat_since(None);
    assert_eq!(events.len(), RING_EVENTS);
    assert_eq!(events[0].0, 501);
    assert_eq!(newest, (RING_EVENTS + 500) as u64);
}

#[test]
fn the_ring_keeps_at_most_4_mib_and_always_the_newest_event() {
    let shared = Shared::new();
    let big = "x".repeat(1_500_000);
    for _ in 0..3 {
        shared.publish_chat(big.clone());
    }
    let (events, _) = shared.chat_since(None);
    assert_eq!(
        events.iter().map(|(_, d)| d.len()).sum::<usize>(),
        3_000_000
    );
    shared.publish_chat(big.clone());
    let (events, _) = shared.chat_since(None);
    assert!(events.iter().map(|(_, d)| d.len()).sum::<usize>() <= RING_BYTES);
    assert_eq!(events.last().unwrap().0, 4);
    shared.publish_chat("y".repeat(RING_BYTES + 1));
    let (events, _) = shared.chat_since(None);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].0, 5);
}

#[test]
fn a_start_body_is_never_run_through_a_shell() {
    let c = chatty();
    let text = serde_json::json!({
        "path": c.root.join("app"),
        "prompt": "$(touch pwned); `touch pwned2`; echo hi",
    })
    .to_string();
    refused(&Req::start(&c, &text).send(c.run.port), 200, "start");
    Events::open(c.run.port, "/events", "").until_exits(1);
    let log = fs::read_to_string(c.bin.path().join("calls.log")).unwrap();
    assert!(
        log.contains("STDIN: $(touch pwned); `touch pwned2`; echo hi\n"),
        "{log}"
    );
    assert!(!c.root.join("app/pwned").exists());
}

const QUIET: &str = r#"dir="$(dirname "$0")"
sleep 300 &
echo "$$ $!" > "$dir/pids.$$"
wait"#;

const HOLDER: &str = r#"dir="$(dirname "$0")"
set -m
sleep 300 &
echo "$$ $!" > "$dir/pids.$$"
echo "{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"hold-$$\"}"
echo held-stderr >&2
exit 0"#;

fn stop_turn(c: &Chatty, body: serde_json::Value) -> crate::server::Reply {
    Req::stop(c, &body.to_string()).send(c.run.port)
}

fn live_turns(c: &Chatty) -> Value {
    let reply = crate::chat_panel::dirs_request_to(
        c.run.port,
        "/chat/turns",
        &[("Cookie", &cookie(TOKEN))],
    );
    refused(&reply, 200, "turns");
    json(&reply)["turns"].clone()
}

fn exit_of(frames: &[Frame]) -> Value {
    frames.iter().find(|f| f.kind() == "exit").unwrap().json()
}

#[test]
fn a_turn_stops_by_its_turn_id_before_its_child_has_said_anything() {
    let c = chatty();
    c.claude(QUIET);
    let reply = start(&c, None);
    refused(&reply, 200, "start");
    let turn = json(&reply)["turn"].as_str().unwrap().to_string();
    let [(leader, grandchild)] = pid_pairs(&c, 1)[..] else {
        panic!("one turn, one pair");
    };
    refused(
        &stop_turn(&c, serde_json::json!({"turn": "t99"})),
        404,
        "unknown turn",
    );
    refused(&stop_turn(&c, serde_json::json!({})), 400, "neither");
    let both = serde_json::json!({"turn": turn, "session_id": "abc"});
    refused(&stop_turn(&c, both), 400, "both");
    refused(
        &stop_turn(&c, serde_json::json!({"turn": 5})),
        400,
        "number",
    );
    let stopped = stop_turn(&c, serde_json::json!({"turn": turn}));
    refused(&stopped, 200, "stop by turn");
    assert_eq!(json(&stopped)["turn"], turn.as_str());
    let frames = Events::open(c.run.port, "/events", "").until_exits(1);
    assert!(frames.iter().all(|f| f.kind() != "session"));
    assert_eq!(exit_of(&frames)["signal"], 15);
    assert!(gone(leader) && gone(grandchild));
    refused(
        &stop_turn(&c, serde_json::json!({"turn": turn})),
        404,
        "stop again",
    );
}

#[test]
fn live_turns_are_listed_until_they_end() {
    let c = chatty();
    c.claude(HANG);
    assert_eq!(live_turns(&c), serde_json::json!([]));
    refused(&start(&c, None), 200, "start");
    let mut events = Events::open(c.run.port, "/events", "");
    events.until_kind("session");
    let listed = live_turns(&c);
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["turn"], "t1");
    assert_eq!(listed[0]["path"], c.root.join("app").to_str().unwrap());
    assert!(listed[0]["session_id"]
        .as_str()
        .unwrap()
        .starts_with("hang-"));
    refused(
        &stop_turn(&c, serde_json::json!({"turn": "t1"})),
        200,
        "stop",
    );
    events.until_exits(1);
    assert_eq!(live_turns(&c), serde_json::json!([]));
}

#[test]
fn a_turn_past_the_timeout_is_ended_with_an_error_naming_it() {
    let c = crate::chat::chatty_with(|config| config.turn_timeout = Duration::from_millis(400));
    c.claude(HANG);
    refused(&start(&c, None), 200, "start");
    let [(leader, grandchild)] = pid_pairs(&c, 1)[..] else {
        panic!("one turn, one pair");
    };
    let begun = Instant::now();
    let frames = Events::open(c.run.port, "/events", "").until_exits(1);
    assert!(
        begun.elapsed() < Duration::from_secs(6),
        "{:?}",
        begun.elapsed()
    );
    let kinds = chat_kinds(&frames);
    let error = kinds
        .iter()
        .position(|k| k == "error")
        .expect("an error event");
    assert_eq!(kinds.last().map(String::as_str), Some("exit"));
    let message = frames
        .iter()
        .filter(|f| f.event == "chat")
        .nth(error)
        .unwrap()
        .json()["message"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(message.contains("timed out"), "{message}");
    assert_eq!(exit_of(&frames)["signal"], 15);
    assert!(gone(leader) && gone(grandchild));
    c.idle();
}

#[test]
fn a_background_process_holding_the_pipes_does_not_hold_the_slot_or_the_exit() {
    let c = chatty();
    c.claude(HOLDER);
    let begun = Instant::now();
    refused(&start(&c, None), 200, "start");
    let [(_, sleeper)] = pid_pairs(&c, 1)[..] else {
        panic!("one turn, one pair");
    };
    let frames = Events::open(c.run.port, "/events", "").until_exits(1);
    assert!(
        begun.elapsed() < Duration::from_secs(6),
        "{:?}",
        begun.elapsed()
    );
    let exit = exit_of(&frames);
    assert_eq!(exit["code"], 0);
    assert_eq!(exit["stderr"], "held-stderr");
    let errors: Vec<String> = frames
        .iter()
        .filter(|f| f.kind() == "error")
        .map(|f| f.json()["message"].as_str().unwrap().to_string())
        .collect();
    assert!(
        errors.iter().any(|m| m.contains("still open")),
        "{errors:?}"
    );
    assert_eq!(c.run.server.turns().running(), 0);
    assert!(alive(sleeper), "the sleeper outlives the turn by design");
    unsafe { libc::kill(sleeper, libc::SIGKILL) };
}

#[test]
fn the_exit_event_is_out_before_the_turn_leaves_the_list_and_after_its_slot_is_free() {
    let c = chatty();
    let turns = c.run.server.turns();
    let mut events = Events::open(c.run.port, "/events", "");
    for round in 0..20 {
        refused(&start(&c, None), 200, "start");
        let frames = events.until_exits(1);
        assert_eq!(turns.running(), 0, "round {round}");
        assert_eq!(chat_kinds(&frames).last().map(String::as_str), Some("exit"));
        c.idle();
    }
}

#[test]
fn the_normal_end_of_the_server_ends_the_turns_before_it_returns() {
    use team_watch::chat::Chat;
    use team_watch::server::{self, Server};
    let bin = tempfile::tempdir().unwrap();
    crate::common::fake(bin.path(), "claude", HANG);
    let root_dir = tempfile::tempdir().unwrap();
    let root = root_dir.path().canonicalize().unwrap();
    fs::create_dir(root.join("app")).unwrap();
    let mut config = crate::server::config();
    config.chat = Some(Chat::new(
        root.clone(),
        crate::chat::LINK.to_string(),
        TOKEN.to_string(),
    ));
    config.runner = Runner::new().with_path_prefix(bin.path()).unwrap();
    let shared = Shared::new();
    let listener = server::bind(0).unwrap();
    let port = listener.local_addr().unwrap().port();
    let running = Server::start(listener, &shared, config).unwrap();
    let text = serde_json::json!({"path": root.join("app"), "prompt": "hi"}).to_string();
    let reply = Req::at(port, "/chat", &text).send(port);
    refused(&reply, 200, "start");
    let [(leader, grandchild)] = pid_pairs_in(bin.path(), 1)[..] else {
        panic!("one turn, one pair");
    };
    running.stop();
    assert!(!alive(leader), "the child outlived the server");
    assert!(!alive(grandchild), "the grandchild outlived the server");
    let (events, _) = shared.chat_since(None);
    assert!(
        events
            .iter()
            .any(|(_, data)| data.contains(r#""type":"exit""#)),
        "stop returned before the exit event was published: {events:?}"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_turn_in_a_directory_whose_name_is_not_utf8_is_still_listed() {
    use std::os::unix::ffi::OsStrExt;
    let c = chatty();
    c.claude(HANG);
    let odd = c.root.join(std::ffi::OsStr::from_bytes(b"caf\xe9"));
    fs::create_dir(&odd).unwrap();
    std::os::unix::fs::symlink(&odd, c.root.join("ok")).unwrap();
    let text = serde_json::json!({"path": c.root.join("ok"), "prompt": "hi"}).to_string();
    refused(&Req::start(&c, &text).send(c.run.port), 200, "start");
    let listed = live_turns(&c);
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert!(listed[0]["path"].as_str().unwrap().contains("caf"));
    refused(
        &stop_turn(&c, serde_json::json!({"turn": "t1"})),
        200,
        "stop",
    );
}
