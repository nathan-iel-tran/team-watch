use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, ExitStatus};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use wait_timeout::ChildExt;

use crate::chat::{Refusal, Start};
use crate::chat_events::{parse_line, ChatEvent};
use crate::live::Shared;
use crate::runner::{terminate, Runner};

/// The most turns that run at once.
pub const MAX_TURNS: usize = 2;
const MAX_LINE: usize = 1024 * 1024;
const STDERR_TAIL: usize = 2048;
const POLL: Duration = Duration::from_millis(50);
const SHUTDOWN_WAIT: Duration = Duration::from_secs(5);
const READER_GRACE: Duration = Duration::from_secs(2);
const SETTLE_POLL: Duration = Duration::from_millis(10);

const ARGS: [&str; 6] = [
    "-p",
    "--output-format",
    "stream-json",
    "--verbose",
    "--permission-prompts",
    "none",
];

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn refuse<T>(status: u16, why: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal {
        status,
        why: why.into(),
    })
}

struct Entry {
    turn: String,
    path: PathBuf,
    resumed: Option<String>,
    learned: Mutex<Option<String>>,
    stop: AtomicBool,
    ended: AtomicBool,
}

impl Entry {
    fn answers_to(&self, id: &str) -> bool {
        self.resumed.as_deref() == Some(id) || locked(&self.learned).as_deref() == Some(id)
    }

    fn active(&self) -> bool {
        !self.ended.load(Ordering::SeqCst)
    }

    fn session_id(&self) -> Option<String> {
        locked(&self.learned)
            .clone()
            .or_else(|| self.resumed.clone())
    }
}

/// A running turn, as `GET /chat/turns` lists it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct LiveTurn {
    pub turn: String,
    pub session_id: Option<String>,
    pub path: String,
}

/// A turn that has started.
#[derive(Debug, PartialEq, Eq)]
pub struct Started {
    pub turn: String,
    pub session_id: Option<String>,
}

/// The running turns: at most `MAX_TURNS`, each a `claude` child in its own process group.
pub struct Turns {
    live: Mutex<Live>,
    next: AtomicU64,
    timeout: Duration,
}

struct Live {
    entries: Vec<Arc<Entry>>,
    closed: bool,
}

impl Turns {
    /// No turn runs longer than `timeout`.
    pub fn new(timeout: Duration) -> Arc<Self> {
        Arc::new(Self {
            live: Mutex::new(Live {
                entries: Vec::new(),
                closed: false,
            }),
            next: AtomicU64::new(1),
            timeout,
        })
    }

    /// The turns whose child has not yet been reaped; they are the ones that count toward the limit.
    pub fn running(&self) -> usize {
        locked(&self.live)
            .entries
            .iter()
            .filter(|entry| entry.active())
            .count()
    }

    /// The turns that have not finished, ones whose child is reaped but whose `exit` event is not yet out included.
    pub fn present(&self) -> usize {
        locked(&self.live).entries.len()
    }

    /// The running turns, oldest first.
    pub fn list(&self) -> Vec<LiveTurn> {
        locked(&self.live)
            .entries
            .iter()
            .filter(|entry| entry.active())
            .map(|entry| LiveTurn {
                turn: entry.turn.clone(),
                session_id: entry.session_id(),
                path: entry.path.to_string_lossy().into_owned(),
            })
            .collect()
    }

    fn admit(&self, session_id: Option<&String>, path: &Path) -> Result<Arc<Entry>, Refusal> {
        let mut live = locked(&self.live);
        if live.closed {
            return refuse(503, "team-watch is shutting down");
        }
        let active = || live.entries.iter().filter(|entry| entry.active());
        if active().count() >= MAX_TURNS {
            return refuse(429, format!("{MAX_TURNS} turns are already running"));
        }
        if session_id.is_some_and(|id| active().any(|entry| entry.answers_to(id))) {
            return refuse(409, "that session already has a running turn");
        }
        let entry = Arc::new(Entry {
            turn: format!("t{}", self.next.fetch_add(1, Ordering::Relaxed)),
            path: path.to_path_buf(),
            resumed: session_id.cloned(),
            learned: Mutex::new(None),
            stop: AtomicBool::new(false),
            ended: AtomicBool::new(false),
        });
        live.entries.push(Arc::clone(&entry));
        Ok(entry)
    }

    fn release(&self, entry: &Arc<Entry>) {
        locked(&self.live)
            .entries
            .retain(|other| !Arc::ptr_eq(other, entry));
    }

    /// Starts a turn on its own thread, which spawns the child, so the child's parent thread lives as long as it does.
    pub fn start(
        self: &Arc<Self>,
        shared: &Arc<Shared>,
        runner: &Runner,
        start: Start,
    ) -> Result<Started, Refusal> {
        let entry = self.admit(start.session_id.as_ref(), &start.path)?;
        let started = Started {
            turn: entry.turn.clone(),
            session_id: start.session_id.clone(),
        };
        let (ready, answer) = mpsc::channel();
        let job = Turn {
            turns: Arc::clone(self),
            entry: Arc::clone(&entry),
            shared: Arc::clone(shared),
            runner: runner.clone(),
            start,
        };
        if let Err(e) = thread::Builder::new().spawn(move || job.run(&ready)) {
            self.release(&entry);
            return refuse(500, format!("could not start a turn thread: {e}"));
        }
        match answer.recv() {
            Ok(Ok(())) => Ok(started),
            Ok(Err(why)) => refuse(500, why),
            Err(_) => refuse(500, "the turn thread ended before the child started"),
        }
    }

    /// Asks the turn that has `session_id` to end; its thread then kills the process group.
    pub fn stop(&self, session_id: &str) -> Result<String, Refusal> {
        self.stop_where(|entry| entry.answers_to(session_id))
            .ok_or_else(|| refusal(404, "no running turn has that session_id"))
    }

    /// Asks the running turn with this turn id to end.
    pub fn stop_turn(&self, turn: &str) -> Result<String, Refusal> {
        self.stop_where(|entry| entry.turn == turn)
            .ok_or_else(|| refusal(404, "no running turn has that id"))
    }

    fn stop_where(&self, wanted: impl Fn(&Entry) -> bool) -> Option<String> {
        let live = locked(&self.live);
        let entry = live
            .entries
            .iter()
            .find(|entry| entry.active() && wanted(entry))?;
        entry.stop.store(true, Ordering::SeqCst);
        Some(entry.turn.clone())
    }

    /// Refuses every later start, stops every turn and waits, up to 5 s, for their children to be gone
    /// and their `exit` events to be out.
    pub fn stop_all(&self) {
        {
            let mut live = locked(&self.live);
            live.closed = true;
            for entry in &live.entries {
                entry.stop.store(true, Ordering::SeqCst);
            }
        }
        let deadline = Instant::now() + SHUTDOWN_WAIT;
        while self.present() > 0 && Instant::now() < deadline {
            thread::sleep(POLL);
        }
    }
}

fn refusal(status: u16, why: &str) -> Refusal {
    Refusal {
        status,
        why: why.to_string(),
    }
}

struct Turn {
    turns: Arc<Turns>,
    entry: Arc<Entry>,
    shared: Arc<Shared>,
    runner: Runner,
    start: Start,
}

struct Release<'a>(&'a Turn);

impl Drop for Release<'_> {
    fn drop(&mut self) {
        self.0.turns.release(&self.0.entry);
    }
}

impl Turn {
    fn publish(&self, event: &ChatEvent) {
        self.shared.publish_chat(event.json());
    }

    fn run(&self, ready: &mpsc::Sender<Result<(), String>>) {
        let _release = Release(self);
        let mut child = match self.spawn() {
            Ok(child) => child,
            Err(why) => {
                let _ = ready.send(Err(why));
                return;
            }
        };
        let _ = ready.send(Ok(()));
        let (stdin, stdout, stderr) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let tail = Arc::new(Mutex::new(Vec::new()));
        let workers = [
            (stdin.map(|stdin| self.feed(stdin)), "writing its prompt"),
            (
                stdout.map(|stdout| self.read_events(stdout)),
                "reading its output",
            ),
            (
                stderr.map(|stderr| self.read_tail(stderr, &tail)),
                "reading its error output",
            ),
        ];
        let waited = self.wait(&mut child);
        self.entry.ended.store(true, Ordering::SeqCst);
        self.settle(workers);
        let stderr = String::from_utf8_lossy(&locked(&tail)).trim().to_string();
        match waited {
            Ok(status) => self.publish(&exit_event(&self.entry.turn, &status, stderr)),
            Err(why) => {
                self.publish(&ChatEvent::error(&self.entry.turn, why));
                self.publish(&ChatEvent::Exit {
                    turn: self.entry.turn.clone(),
                    code: None,
                    signal: None,
                    stderr,
                });
            }
        }
    }

    fn join(&self, joined: thread::Result<()>, what: &str) {
        if joined.is_err() {
            self.publish(&ChatEvent::error(
                &self.entry.turn,
                format!("the thread {what} panicked"),
            ));
        }
    }

    fn settle(&self, workers: [(Option<thread::JoinHandle<()>>, &str); 3]) {
        let deadline = Instant::now() + READER_GRACE;
        for (handle, what) in workers
            .into_iter()
            .filter_map(|(handle, what)| handle.map(|handle| (handle, what)))
        {
            while !handle.is_finished() && Instant::now() < deadline {
                thread::sleep(SETTLE_POLL);
            }
            if handle.is_finished() {
                self.join(handle.join(), what);
                continue;
            }
            self.publish(&ChatEvent::error(
                &self.entry.turn,
                format!(
                    "the child exited but its pipe is still open ({what}): a process outside its group holds it, and team-watch stopped waiting after {}s",
                    READER_GRACE.as_secs()
                ),
            ));
        }
    }

    fn read_tail(
        &self,
        mut stderr: ChildStderr,
        tail: &Arc<Mutex<Vec<u8>>>,
    ) -> thread::JoinHandle<()> {
        let (shared, turn, tail) = (
            Arc::clone(&self.shared),
            self.entry.turn.clone(),
            Arc::clone(tail),
        );
        thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            loop {
                match stderr.read(&mut chunk) {
                    Ok(0) => return,
                    Ok(n) => {
                        let mut tail = locked(&tail);
                        tail.extend_from_slice(&chunk[..n]);
                        if tail.len() > STDERR_TAIL {
                            let excess = tail.len() - STDERR_TAIL;
                            tail.drain(..excess);
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(e) => {
                        let event =
                            ChatEvent::error(&turn, format!("reading its error output: {e}"));
                        shared.publish_chat(event.json());
                        return;
                    }
                }
            }
        })
    }

    fn spawn(&self) -> Result<Child, String> {
        let mut args: Vec<&str> = ARGS.to_vec();
        if let Some(id) = &self.start.session_id {
            args.extend(["--resume", id]);
        }
        self.runner
            .spawn_session("claude", &args, &self.start.path)
            .map_err(|e| e.to_string())
    }

    fn feed(&self, mut stdin: ChildStdin) -> thread::JoinHandle<()> {
        let prompt = self.start.prompt.clone();
        let (shared, turn) = (Arc::clone(&self.shared), self.entry.turn.clone());
        thread::spawn(move || {
            if let Err(e) = stdin.write_all(prompt.as_bytes()) {
                if e.kind() != std::io::ErrorKind::BrokenPipe {
                    let event = ChatEvent::error(&turn, format!("writing the prompt: {e}"));
                    shared.publish_chat(event.json());
                }
            }
        })
    }

    fn read_events(&self, stdout: ChildStdout) -> thread::JoinHandle<()> {
        let (shared, entry) = (Arc::clone(&self.shared), Arc::clone(&self.entry));
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let line = match next_line(&mut reader) {
                    Ok(Some(line)) => line,
                    Ok(None) => return,
                    Err(why) => {
                        let event = ChatEvent::error(&entry.turn, why);
                        shared.publish_chat(event.json());
                        if reader.fill_buf().map_or(true, <[u8]>::is_empty) {
                            return;
                        }
                        continue;
                    }
                };
                if line.trim().is_empty() {
                    continue;
                }
                for event in parse_line(&entry.turn, &line) {
                    if let ChatEvent::Session { session_id, .. } = &event {
                        *locked(&entry.learned) = Some(session_id.clone());
                    }
                    shared.publish_chat(event.json());
                }
            }
        })
    }

    fn wait(&self, child: &mut Child) -> Result<ExitStatus, String> {
        let deadline = Instant::now() + self.turns.timeout;
        loop {
            match child.wait_timeout(POLL) {
                Ok(Some(status)) => {
                    terminate(child, true).map_err(|e| format!("stopping leftovers: {e}"))?;
                    return Ok(status);
                }
                Ok(None) if self.entry.stop.load(Ordering::SeqCst) => {
                    terminate(child, false).map_err(|e| format!("stopping the turn: {e}"))?;
                    return child.wait().map_err(|e| format!("waiting: {e}"));
                }
                Ok(None) if Instant::now() >= deadline => {
                    self.publish(&ChatEvent::error(
                        &self.entry.turn,
                        format!(
                            "the turn timed out after {:?} and was stopped",
                            self.turns.timeout
                        ),
                    ));
                    terminate(child, false).map_err(|e| format!("stopping the turn: {e}"))?;
                    return child.wait().map_err(|e| format!("waiting: {e}"));
                }
                Ok(None) => {}
                Err(e) => {
                    let stopped = terminate(child, false);
                    let also = stopped.err().map(|e| format!("; stopping it failed: {e}"));
                    return Err(format!("waiting: {e}{}", also.unwrap_or_default()));
                }
            }
        }
    }
}

fn exit_event(turn: &str, status: &ExitStatus, stderr: String) -> ChatEvent {
    #[cfg(unix)]
    let signal = std::os::unix::process::ExitStatusExt::signal(status);
    #[cfg(not(unix))]
    let signal = None;
    ChatEvent::Exit {
        turn: turn.to_string(),
        code: status.code(),
        signal,
        stderr,
    }
}

fn next_line(reader: &mut BufReader<ChildStdout>) -> Result<Option<String>, String> {
    let mut line = Vec::new();
    let read = reader
        .by_ref()
        .take(MAX_LINE as u64 + 1)
        .read_until(b'\n', &mut line)
        .map_err(|e| format!("reading the output: {e}"))?;
    if read == 0 {
        return Ok(None);
    }
    if line.len() > MAX_LINE && line.last() != Some(&b'\n') {
        discard_line(reader)?;
        return Err(format!("output line over {MAX_LINE} bytes was dropped"));
    }
    String::from_utf8(line)
        .map(Some)
        .map_err(|_| "malformed line: not UTF-8".to_string())
}

fn discard_line(reader: &mut BufReader<ChildStdout>) -> Result<(), String> {
    let mut scratch = Vec::new();
    loop {
        scratch.clear();
        let read = reader
            .by_ref()
            .take(MAX_LINE as u64)
            .read_until(b'\n', &mut scratch)
            .map_err(|e| format!("reading the output: {e}"))?;
        if read == 0 || scratch.last() == Some(&b'\n') {
            return Ok(());
        }
    }
}

#[cfg(unix)]
static SIGNAL_PIPE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

#[cfg(unix)]
extern "C" fn on_signal(signal: libc::c_int) {
    let fd = SIGNAL_PIPE.load(Ordering::Relaxed);
    let byte = [signal as u8];
    unsafe {
        libc::write(fd, byte.as_ptr().cast(), 1);
    }
}

#[cfg(unix)]
fn os_error<T>(result: libc::c_int, then: impl FnOnce() -> T) -> std::io::Result<T> {
    if result == -1 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(then())
}

#[cfg(unix)]
fn inherited_ignored(signal: libc::c_int) -> std::io::Result<bool> {
    let mut current: libc::sigaction = unsafe { std::mem::zeroed() };
    os_error(
        unsafe { libc::sigaction(signal, std::ptr::null(), &mut current) },
        || current.sa_sigaction == libc::SIG_IGN,
    )
}

#[cfg(unix)]
fn end_turns_then_exit(turns: &Arc<Turns>, signal: u8) {
    let code = 128 + i32::from(signal);
    let worker = Arc::clone(turns);
    let spawned = thread::Builder::new().name("ending".into()).spawn(move || {
        worker.stop_all();
        std::process::exit(code)
    });
    if let Err(e) = spawned {
        eprintln!("team-watch: could not start the thread that ends the turns: {e}");
        turns.stop_all();
        std::process::exit(code);
    }
}

/// On SIGINT, SIGTERM, SIGHUP or SIGQUIT, ends every turn's process group, then exits with 128 plus the signal;
/// a second of these while the turns end exits at once. SIGHUP and SIGQUIT that were inherited ignored
/// (`nohup`, a background job) stay ignored.
/// Without this a Ctrl-C or a closed terminal would leave the children, which lead their own groups, running.
/// The signal pipe comes from `std::io::pipe`, which std opens with `pipe2(O_CLOEXEC)` where the
/// platform has it, so no child inherits it.
#[cfg(unix)]
pub fn exit_on_signal(turns: Arc<Turns>) -> std::io::Result<()> {
    let (mut reader, writer) = std::io::pipe()?;
    SIGNAL_PIPE.store(
        std::os::fd::IntoRawFd::into_raw_fd(writer),
        Ordering::Relaxed,
    );
    for (signal, yields_to_ignore) in [
        (libc::SIGINT, false),
        (libc::SIGTERM, false),
        (libc::SIGHUP, true),
        (libc::SIGQUIT, true),
    ] {
        if yields_to_ignore && inherited_ignored(signal)? {
            continue;
        }
        let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
        action.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
        action.sa_flags = libc::SA_RESTART;
        os_error(unsafe { libc::sigemptyset(&mut action.sa_mask) }, || ())?;
        os_error(
            unsafe { libc::sigaction(signal, &action, std::ptr::null_mut()) },
            || (),
        )?;
    }
    thread::Builder::new()
        .name("signals".into())
        .spawn(move || {
            let mut byte = [0u8; 1];
            let mut ending = false;
            loop {
                match reader.read(&mut byte) {
                    Ok(1) if ending => std::process::exit(128 + i32::from(byte[0])),
                    Ok(1) => {
                        ending = true;
                        end_turns_then_exit(&turns, byte[0]);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    other => {
                        eprintln!("team-watch: the signal pipe failed: {other:?}");
                        turns.stop_all();
                        std::process::exit(1);
                    }
                }
            }
        })
        .map(|_| ())
}
