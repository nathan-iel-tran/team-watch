use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use jiff::tz::TimeZone;

use crate::chat::{self, Chat};
use crate::live::{panic_reason, Now, Shared, Signal, Wake};
use crate::model::{self, Clock};
use crate::runner::Runner;
use crate::turns::Turns;

pub const DEFAULT_PORT: u16 = 7341;
pub const HEARTBEAT: Duration = Duration::from_secs(15);
pub const STALL: Duration = Duration::from_secs(10);
pub const HEAD_DEADLINE: Duration = Duration::from_secs(10);
pub const MAX_CONNECTIONS: usize = 64;
pub const MAX_STREAMS: usize = 4;
pub const MAX_HEAD: usize = 8 * 1024;
pub const MAX_TARGET: usize = 2 * 1024;
pub const MAX_HEADERS: usize = 64;

pub const ACCEPT_BACKOFF: Duration = Duration::from_millis(100);
const REFUSAL_DEADLINE: Duration = Duration::from_secs(1);
const WRITE_CHUNK: usize = 64 * 1024;
const MAX_REFUSALS: usize = 16;
const LINGER: Duration = Duration::from_millis(100);
const LINGER_BYTES: usize = 64 * 1024;

const CSP: &str = "default-src 'self'; style-src 'self'; script-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'";
const SECURITY: [(&str, &str); 3] = [
    ("Content-Security-Policy", CSP),
    ("X-Content-Type-Options", "nosniff"),
    ("Cache-Control", "no-store"),
];

use crate::page::{self, APP_CSS, APP_JS, CHAT_CSS, CHAT_JS, ICON};

/// How the server builds models and bounds its clients.
#[derive(Clone)]
pub struct Config {
    pub now: Now,
    pub zone: TimeZone,
    /// A comment goes out when a stream has been quiet this long.
    pub heartbeat: Duration,
    /// A client must take each response, or each event, within this time in total.
    pub stall: Duration,
    /// A request head must arrive within this time in total.
    pub head_deadline: Duration,
    pub max_connections: usize,
    pub max_streams: usize,
    /// Set only for a server started with `--chat`; with `None` the server answers GET only.
    pub chat: Option<Chat>,
    /// Starts the `claude` child of a chat turn.
    pub runner: Runner,
    /// A chat turn that runs longer than this is ended.
    pub turn_timeout: Duration,
    /// Starts the thread that watches an open `/events` stream for its client hanging up.
    pub watch: Spawn,
}

/// Runs the work it is given on a thread of its own, or says why it cannot.
pub type Spawn = fn(Box<dyn FnOnce() + Send>) -> io::Result<()>;

impl Config {
    pub fn new(now: Now, zone: TimeZone) -> Self {
        Self {
            now,
            zone,
            heartbeat: HEARTBEAT,
            stall: STALL,
            head_deadline: HEAD_DEADLINE,
            max_connections: MAX_CONNECTIONS,
            max_streams: MAX_STREAMS,
            chat: None,
            runner: Runner::new(),
            turn_timeout: chat::DEFAULT_TURN_TIMEOUT,
            watch: on_a_thread,
        }
    }
}

/// Binds `127.0.0.1:port`, the only address the server ever listens on.
pub fn bind(port: u16) -> Result<TcpListener, String> {
    TcpListener::bind(("127.0.0.1", port)).map_err(|e| match e.kind() {
        io::ErrorKind::AddrInUse => format!("port {port} is in use; pick another with --port"),
        _ => format!("cannot listen on 127.0.0.1:{port}: {e}"),
    })
}

/// Where connections come from; a `TcpListener`, or a stand-in in tests.
pub trait Incoming: Send + 'static {
    fn accept(&mut self) -> io::Result<TcpStream>;
}

impl Incoming for TcpListener {
    fn accept(&mut self) -> io::Result<TcpStream> {
        TcpListener::accept(self).map(|(stream, _)| stream)
    }
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Gate {
    open: Mutex<usize>,
    max: usize,
}

struct Permit(Arc<Gate>);

impl Gate {
    fn new(max: usize) -> Arc<Self> {
        Arc::new(Self {
            open: Mutex::new(0),
            max,
        })
    }

    fn acquire(self: &Arc<Self>) -> Option<Permit> {
        let mut open = locked(&self.open);
        (*open < self.max).then(|| {
            *open += 1;
            Permit(Arc::clone(self))
        })
    }

    fn count(&self) -> usize {
        *locked(&self.open)
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        *locked(&self.0.open) -= 1;
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        302 => "Found",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        421 => "Misdirected Request",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        _ => "Service Unavailable",
    }
}

/// A complete response; only the server builds one.
pub struct Reply {
    status: u16,
    kind: &'static str,
    body: Vec<u8>,
    allow: Option<&'static str>,
    extra: Vec<(&'static str, String)>,
}

impl Reply {
    fn new(status: u16, kind: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            kind,
            body: body.into(),
            allow: None,
            extra: Vec::new(),
        }
    }

    fn redirect(location: &'static str, cookie: String) -> Self {
        let mut reply = Self::new(302, "text/plain; charset=utf-8", "");
        reply.extra.push(("Location", location.to_string()));
        reply.extra.push(("Set-Cookie", cookie));
        reply
    }

    fn text(status: u16, text: &str) -> Self {
        Self::new(status, "text/plain; charset=utf-8", format!("{text}\n"))
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
            self.status,
            reason(self.status),
            self.kind,
            self.body.len()
        );
        for (name, value) in SECURITY {
            out.push_str(&format!("{name}: {value}\r\n"));
        }
        if let Some(allow) = self.allow {
            out.push_str(&format!("Allow: {allow}\r\n"));
        }
        for (name, value) in &self.extra {
            out.push_str(&format!("{name}: {value}\r\n"));
        }
        out.push_str("\r\n");
        let mut bytes = out.into_bytes();
        bytes.extend_from_slice(&self.body);
        bytes
    }
}

fn event_head() -> Vec<u8> {
    let mut head = String::from(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nConnection: close\r\n",
    );
    for (name, value) in SECURITY {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    head.into_bytes()
}

/// The socket calls `read_head` and `write_within` make besides reading and writing;
/// a `TcpStream`, or a stand-in in tests.
pub trait Wire {
    fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()>;
    fn set_write_timeout(&self, timeout: Option<Duration>) -> io::Result<()>;
    fn take_error(&self) -> io::Result<Option<io::Error>>;
}

impl Wire for TcpStream {
    fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        TcpStream::set_read_timeout(self, timeout)
    }

    fn set_write_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        TcpStream::set_write_timeout(self, timeout)
    }

    fn take_error(&self) -> io::Result<Option<io::Error>> {
        TcpStream::take_error(self)
    }
}

fn pending_or<W: Wire + ?Sized>(wire: &W, refused: io::Error) -> io::Error {
    // XNU refuses setsockopt with EINVAL on a socket shut both ways, as a reset leaves it, and keeps the reset pending: https://github.com/apple-oss-distributions/xnu/blob/main/bsd/kern/uipc_socket.c (sosetoptlock)
    match wire.take_error() {
        Ok(Some(pending)) => pending,
        Ok(None) => refused,
        Err(e) => io::Error::new(
            refused.kind(),
            format!("{refused}; reading the pending socket error: {e}"),
        ),
    }
}

/// Writes all of `data` within `total` in all, in chunks, each under what is left of the deadline.
/// A socket that refuses its timeout because the peer already reset it reports the reset.
pub fn write_within<W: Wire + Write>(
    stream: &mut W,
    data: &[u8],
    total: Duration,
) -> io::Result<()> {
    let deadline = Instant::now() + total;
    let mut sent = 0;
    while sent < data.len() {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        stream
            .set_write_timeout(Some(left))
            .map_err(|refused| pending_or(stream, refused))?;
        let end = data.len().min(sent + WRITE_CHUNK);
        match stream.write(&data[sent..end]) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => sent += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Whether `error` only says the client has gone, which is not worth reporting.
pub fn client_left(error: &io::Error) -> bool {
    use io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, NotConnected};
    // macOS fails a write that races the peer closing with EPROTOTYPE (41), which libuv reads as a reset: https://github.com/libuv/libuv/blob/v1.x/src/unix/stream.c (uv__try_write)
    let lost_a_race = cfg!(target_vendor = "apple") && error.raw_os_error() == Some(41);
    lost_a_race
        || matches!(
            error.kind(),
            BrokenPipe | ConnectionAborted | ConnectionReset | NotConnected
        )
}

/// A client socket a watcher can read through a handle of its own; a `TcpStream`, or a stand-in in tests.
pub trait Watched: Wire + Read + Send + Sized + 'static {
    fn second_handle(&self) -> io::Result<Self>;
}

impl Watched for TcpStream {
    fn second_handle(&self) -> io::Result<Self> {
        self.try_clone()
    }
}

/// How long one read of a watcher waits before it reads again; `None` waits for the client.
// Winsock leaves a recv that is already blocked waiting when another handle shuts the socket down, and only fails the next one, so on Windows the watcher has to come back and read again: https://learn.microsoft.com/en-us/windows/win32/api/winsock/nf-winsock-shutdown
pub const WATCH_AGAIN: Option<Duration> = if cfg!(windows) {
    Some(Duration::from_secs(1))
} else {
    None
};

fn waited_out(error: &io::Error) -> bool {
    use io::ErrorKind::{TimedOut, WouldBlock};
    WATCH_AGAIN.is_some() && matches!(error.kind(), TimedOut | WouldBlock)
}

fn read_until_hangup<R: Read>(watched: &mut R) {
    let mut sink = [0u8; 512];
    loop {
        match watched.read(&mut sink) {
            Ok(0) => return,
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) if waited_out(&e) => {}
            Err(e) if client_left(&e) => return,
            Err(e) => return eprintln!("team-watch: event stream ended: {e}"),
        }
    }
}

fn watch_for_hangup<W: Watched>(
    stream: &W,
    spawn: impl FnOnce(Box<dyn FnOnce() + Send>) -> io::Result<()>,
    hung_up: impl FnOnce() + Send + 'static,
) -> io::Result<()> {
    let mut watched = stream.second_handle()?;
    watched
        .set_read_timeout(WATCH_AGAIN)
        .map_err(|refused| pending_or(&watched, refused))?;
    spawn(Box::new(move || {
        read_until_hangup(&mut watched);
        hung_up();
    }))
}

/// Runs `serve` on `stream` once `spawn` has started a watcher, which reads and discards what the
/// client sends until it hangs up, reports a read that fails for any other reason, and then calls
/// `hung_up`. A watcher that cannot start is the error, as `unwatched` puts it, and `serve` does
/// not run. A socket that refuses its timeout because the peer already reset it reports the reset.
pub fn serve_watched<W: Watched, E>(
    stream: &mut W,
    spawn: impl FnOnce(Box<dyn FnOnce() + Send>) -> io::Result<()>,
    hung_up: impl FnOnce() + Send + 'static,
    unwatched: impl FnOnce(io::Error) -> E,
    serve: impl FnOnce(&mut W) -> Result<(), E>,
) -> Result<(), E> {
    watch_for_hangup(stream, spawn, hung_up).map_err(unwatched)?;
    serve(stream)
}

fn on_a_thread(work: Box<dyn FnOnce() + Send>) -> io::Result<()> {
    thread::Builder::new().spawn(work).map(drop)
}

fn close(stream: &TcpStream) {
    if let Err(e) = stream.shutdown(Shutdown::Both) {
        if !client_left(&e) {
            eprintln!("team-watch: closing a connection: {e}");
        }
    }
}

fn send(stream: &mut TcpStream, reply: &Reply, within: Duration, linger: bool) {
    if let Err(e) = write_within(stream, &reply.bytes(), within) {
        if !client_left(&e) {
            eprintln!("team-watch: response not delivered: {e}");
        }
    } else if linger {
        if let Err(e) = stream.shutdown(Shutdown::Write) {
            if !client_left(&e) {
                eprintln!("team-watch: closing a connection: {e}");
            }
        }
        discard_input(stream);
    }
    close(stream);
}

/// Closing with input unread resets the connection and can erase the client's unread response, so
/// this throws away what the client already sent: https://www.rfc-editor.org/rfc/rfc9112#section-9.6
fn discard_input(stream: &mut TcpStream) {
    let deadline = Instant::now() + LINGER;
    let mut sink = [0u8; 4096];
    let mut left = LINGER_BYTES;
    while left > 0 {
        let wait = deadline.saturating_duration_since(Instant::now());
        if wait.is_zero() || stream.set_read_timeout(Some(wait)).is_err() {
            return;
        }
        match stream.read(&mut sink) {
            Ok(0) | Err(_) => return,
            Ok(n) => left = left.saturating_sub(n),
        }
    }
}

struct Request {
    method: String,
    path: String,
    since: Option<String>,
    link: Option<String>,
    last_event_ids: Vec<String>,
    hosts: Vec<String>,
    origins: Vec<String>,
    cookies: Vec<String>,
    content_types: Vec<String>,
    content_length: Option<u64>,
}

#[derive(Clone, Copy)]
enum Route {
    Start,
    Stop,
}

impl Route {
    fn of(path: &str) -> Option<Self> {
        match path {
            "/chat" => Some(Self::Start),
            "/chat/stop" => Some(Self::Stop),
            _ => None,
        }
    }
}

/// Why a request head was not read.
pub enum Early {
    /// The client sent nothing, or left before it did.
    Nothing,
    /// The head was bad or too slow; this is the answer.
    Refuse(Reply),
    /// The socket failed.
    Failed(io::Error),
}

fn bad_reply(why: &str) -> Reply {
    Reply::text(400, &format!("bad request: {why}"))
}

fn dirs_reply(chat: &Chat, request: &Request) -> Reply {
    match chat.dirs(&request.cookies) {
        Ok(dirs) => match serde_json::to_string(&dirs) {
            Ok(json) => Reply::new(200, "application/json; charset=utf-8", json),
            Err(e) => Reply::text(500, &format!("listing the chat root: {e}")),
        },
        Err(refusal) => Reply::text(refusal.status, &refusal.why),
    }
}

/// Reads a request head, up to and without its blank line, within `within` in total.
/// A socket that refuses its timeout because the peer already reset it reports the reset.
pub fn read_head<W: Wire + Read>(stream: &mut W, within: Duration) -> Result<Vec<u8>, Early> {
    read_request(stream, Instant::now() + within).map(|(head, _)| head)
}

/// `read_head` by an instant, and the bytes of the body that arrived in the same reads.
fn read_request<W: Wire + Read>(
    stream: &mut W,
    deadline: Instant,
) -> Result<(Vec<u8>, Vec<u8>), Early> {
    let mut head: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        if let Some(end) = head.windows(4).position(|w| w == b"\r\n\r\n") {
            if end + 4 > MAX_HEAD {
                return Err(Early::Refuse(bad_reply("request head too large")));
            }
            let rest = head.split_off(end + 4);
            head.truncate(end);
            return Ok((head, rest));
        }
        if head.len() >= MAX_HEAD {
            return Err(Early::Refuse(bad_reply("request head too large")));
        }
        let timed_out = || {
            if head.is_empty() {
                Early::Nothing
            } else {
                Early::Refuse(Reply::text(408, "request timeout"))
            }
        };
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(timed_out());
        }
        stream
            .set_read_timeout(Some(left))
            .map_err(|refused| Early::Failed(pending_or(stream, refused)))?;
        match stream.read(&mut chunk) {
            Ok(0) if head.is_empty() => return Err(Early::Nothing),
            Ok(0) => return Err(Early::Refuse(bad_reply("incomplete request head"))),
            Ok(n) => head.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                return Err(timed_out())
            }
            Err(e) => return Err(Early::Failed(e)),
        }
    }
}

/// Reads a body of `length` bytes, of which `body` has arrived, by `deadline`.
fn read_body<W: Wire + Read>(
    stream: &mut W,
    mut body: Vec<u8>,
    length: usize,
    deadline: Instant,
) -> Result<Vec<u8>, Early> {
    body.truncate(length);
    let mut chunk = [0u8; 4096];
    while body.len() < length {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Early::Refuse(Reply::text(408, "request timeout")));
        }
        stream
            .set_read_timeout(Some(left))
            .map_err(|refused| Early::Failed(pending_or(stream, refused)))?;
        let want = (length - body.len()).min(chunk.len());
        match stream.read(&mut chunk[..want]) {
            Ok(0) => return Err(Early::Refuse(bad_reply("incomplete request body"))),
            Ok(n) => body.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                return Err(Early::Refuse(Reply::text(408, "request timeout")))
            }
            Err(e) => return Err(Early::Failed(e)),
        }
    }
    Ok(body)
}

fn is_token(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

fn is_text(text: &str) -> bool {
    text.bytes()
        .all(|b| (0x20..=0x7e).contains(&b) || b == b'\t')
}

fn query_value(target: &str, name: &str) -> Option<String> {
    let (_, query) = target.split_once('?')?;
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
        .map(str::to_string)
}

fn parse_target(target: &str) -> Result<String, &'static str> {
    if target.len() > MAX_TARGET {
        return Err("request target too long");
    }
    if !target.starts_with('/') || target.starts_with("//") || target.contains('#') {
        return Err("request target must be an absolute path");
    }
    if !is_text(target) {
        return Err("bad request target");
    }
    Ok(target.split('?').next().unwrap_or_default().to_string())
}

fn parse_length(value: &str) -> Result<u64, &'static str> {
    let digits =
        !value.is_empty() && value.len() <= 18 && value.bytes().all(|b| b.is_ascii_digit());
    match (digits, value.parse()) {
        (true, Ok(n)) => Ok(n),
        _ => Err("bad Content-Length"),
    }
}

fn parse(head: &[u8]) -> Result<Request, &'static str> {
    let text = std::str::from_utf8(head).map_err(|_| "request is not ASCII")?;
    let mut lines = text.split("\r\n");
    let line = lines.next().unwrap_or_default();
    let parts: Vec<&str> = line.split(' ').collect();
    let [method, target, version] = parts[..] else {
        return Err("bad request line");
    };
    if !is_token(method) {
        return Err("bad method");
    }
    if !matches!(version, "HTTP/1.1" | "HTTP/1.0") {
        return Err("unsupported HTTP version");
    }
    if !is_text(line) {
        return Err("bad request line");
    }
    let path = parse_target(target)?;
    let mut last_event_ids = Vec::new();
    let (mut hosts, mut lengths) = (Vec::new(), Vec::new());
    let (mut origins, mut cookies, mut content_types) = (Vec::new(), Vec::new(), Vec::new());
    for (n, header) in lines.enumerate() {
        if n >= MAX_HEADERS {
            return Err("too many headers");
        }
        let Some((name, value)) = header.split_once(':') else {
            return Err("bad header");
        };
        let value = value.trim_matches([' ', '\t']);
        if !is_token(name) || !is_text(value) {
            return Err("bad header");
        }
        match name.to_ascii_lowercase().as_str() {
            "host" => hosts.push(value.to_string()),
            "content-length" => lengths.push(value.to_string()),
            "origin" => origins.push(value.to_string()),
            "last-event-id" => last_event_ids.push(value.to_string()),
            "content-type" => content_types.push(value.to_string()),
            "cookie" => cookies.push(value.to_string()),
            "transfer-encoding" => return Err("Transfer-Encoding is not accepted"),
            _ => {}
        }
    }
    if lengths.len() > 1 {
        return Err("repeated Content-Length");
    }
    let content_length = lengths.first().map(|v| parse_length(v)).transpose()?;
    if method == "GET" && content_length.unwrap_or(0) > 0 {
        return Err("a GET must not have a body");
    }
    Ok(Request {
        method: method.to_string(),
        path,
        since: query_value(target, "since"),
        link: query_value(target, "chat"),
        last_event_ids,
        hosts,
        origins,
        cookies,
        content_types,
        content_length,
    })
}

fn model_json(shared: &Shared, config: &Config) -> Result<String, String> {
    let now = (config.now)().to_zoned(config.zone.clone());
    let clock = Clock::new(&now).map_err(|e| format!("clock: {e}"))?;
    let model = model::build(&shared.read(), &clock);
    serde_json::to_string(&model).map_err(|e| format!("model: {e}"))
}

struct Context {
    shared: Arc<Shared>,
    config: Config,
    port: u16,
    connections: Arc<Gate>,
    streams: Arc<Gate>,
    watchers: Arc<Gate>,
    refusals: Arc<Gate>,
    failure: Mutex<Option<String>>,
    accept_ended: AtomicBool,
    turns: Arc<Turns>,
}

impl Context {
    fn host_is_ours(&self, request: &Request) -> bool {
        let [host] = &request.hosts[..] else {
            return false;
        };
        let port = self.port;
        [format!("127.0.0.1:{port}"), format!("localhost:{port}")]
            .iter()
            .any(|ours| host.eq_ignore_ascii_case(ours))
    }

    fn fail(&self, error: String) {
        *locked(&self.failure) = Some(error);
        self.shared.stop();
    }

    fn model_reply(&self) -> Reply {
        match model_json(&self.shared, &self.config) {
            Ok(json) => Reply::new(200, "application/json; charset=utf-8", json),
            Err(e) => Reply::text(500, &e),
        }
    }

    fn sprite_reply(&self, path: &str) -> Reply {
        if path == crate::sprites::DEFAULT_URL {
            return Reply::new(200, "image/png", crate::sprites::Sheet::default_png());
        }
        let sheet = self.shared.read().sprites.clone();
        let wanted = path["/sprites/".len()..].strip_suffix(".png");
        match wanted {
            Some(rev) if rev == sheet.rev() => Reply::new(200, "image/png", sheet.png),
            _ => Reply::text(404, "not found"),
        }
    }

    fn answer(&self, request: &Request) -> Option<Reply> {
        if !self.host_is_ours(request) {
            return Some(Reply::text(421, "misdirected request"));
        }
        let chat_route = self.config.chat.is_some() && Route::of(&request.path).is_some();
        if request.method != "GET" || chat_route {
            let mut refusal = Reply::text(405, "method not allowed");
            refusal.allow = Some(if chat_route { "POST" } else { "GET" });
            return Some(refusal);
        }
        Some(match request.path.as_str() {
            "/" => self
                .exchange(request)
                .unwrap_or_else(|| Reply::new(200, "text/html; charset=utf-8", self.index())),
            "/app.js" => Reply::new(200, "text/javascript; charset=utf-8", APP_JS),
            "/app.css" => Reply::new(200, "text/css; charset=utf-8", APP_CSS),
            "/icon.svg" => Reply::new(200, "image/svg+xml", ICON),
            path if path.starts_with("/fonts/") => page::font(&path["/fonts/".len()..])
                .map_or_else(
                    || Reply::text(404, "not found"),
                    |bytes| Reply::new(200, "font/woff2", bytes),
                ),
            path if path.starts_with("/sprites/") => self.sprite_reply(path),
            "/model" => self.model_reply(),
            "/events" => return None,
            "/chat.js" if self.config.chat.is_some() => {
                Reply::new(200, "text/javascript; charset=utf-8", CHAT_JS)
            }
            "/chat.css" if self.config.chat.is_some() => {
                Reply::new(200, "text/css; charset=utf-8", CHAT_CSS)
            }
            "/chat/dirs" => self.config.chat.as_ref().map_or_else(
                || Reply::text(404, "not found"),
                |chat| dirs_reply(chat, request),
            ),
            "/chat/turns" => self.config.chat.as_ref().map_or_else(
                || Reply::text(404, "not found"),
                |chat| self.turns_reply(chat, request),
            ),
            _ => Reply::text(404, "not found"),
        })
    }

    fn turns_reply(&self, chat: &Chat, request: &Request) -> Reply {
        if let Err(refusal) = chat.require_cookie(&request.cookies) {
            return Reply::text(refusal.status, &refusal.why);
        }
        match serde_json::to_string(&serde_json::json!({"turns": self.turns.list()})) {
            Ok(json) => Reply::new(200, "application/json; charset=utf-8", json),
            Err(e) => Reply::text(500, &format!("listing the turns: {e}")),
        }
    }

    fn exchange(&self, request: &Request) -> Option<Reply> {
        let chat = self.config.chat.as_ref()?;
        let presented = request.link.as_deref()?;
        if chat.redeem(presented) {
            return Some(Reply::redirect("/", chat.set_cookie()));
        }
        Some(Reply::text(
            403,
            "forbidden: this link is wrong or was already used; restart team-watch for a new one",
        ))
    }

    fn index(&self) -> String {
        match &self.config.chat {
            Some(_) => page::index_with_chat(),
            None => page::index(),
        }
    }

    fn give_up(&self, stream: &mut TcpStream, early: Early) {
        match early {
            Early::Refuse(reply) => send(stream, &reply, self.config.stall, true),
            Early::Nothing => close(stream),
            Early::Failed(e) => {
                if !client_left(&e) {
                    eprintln!("team-watch: reading a request: {e}");
                }
                close(stream);
            }
        }
    }

    fn chat_route(&self, request: &Request) -> Option<(&Chat, Route)> {
        let chat = self.config.chat.as_ref()?;
        if request.method != "POST" || !self.host_is_ours(request) {
            return None;
        }
        Some((chat, Route::of(&request.path)?))
    }

    fn chat_reply(
        &self,
        stream: &mut TcpStream,
        (chat, route): (&Chat, Route),
        request: &Request,
        arrived: Vec<u8>,
        deadline: Instant,
    ) -> Result<Reply, Early> {
        let refusal = |r: chat::Refusal| Reply::text(r.status, &r.why);
        let headers = chat::Headers {
            origins: &request.origins,
            cookies: &request.cookies,
            content_types: &request.content_types,
            content_length: request.content_length,
        };
        if let Err(r) = chat.authorize(self.port, &headers) {
            return Ok(refusal(r));
        }
        let length = usize::try_from(request.content_length.unwrap_or(0)).unwrap_or(usize::MAX);
        let body = read_body(stream, arrived, length, deadline)?;
        let answered = match route {
            Route::Start => chat.start(&body).and_then(|start| {
                let started = self.turns.start(&self.shared, &self.config.runner, start)?;
                Ok(serde_json::json!({"turn": started.turn, "session_id": started.session_id}))
            }),
            Route::Stop => chat.stop(&body).and_then(|stop| {
                let turn = match stop {
                    chat::Stop::Turn(turn) => self.turns.stop_turn(&turn),
                    chat::Stop::Session(session) => self.turns.stop(&session),
                }?;
                Ok(serde_json::json!({"turn": turn}))
            }),
        };
        Ok(match answered {
            Ok(json) => Reply::new(200, "application/json; charset=utf-8", json.to_string()),
            Err(r) => refusal(r),
        })
    }

    fn serve(&self, mut stream: TcpStream) {
        let deadline = Instant::now() + self.config.head_deadline;
        let (head, arrived) = match read_request(&mut stream, deadline) {
            Ok(read) => read,
            Err(early) => return self.give_up(&mut stream, early),
        };
        let request = match parse(&head) {
            Ok(request) => request,
            Err(why) => return send(&mut stream, &bad_reply(why), self.config.stall, true),
        };
        if let Some(target) = self.chat_route(&request) {
            return match self.chat_reply(&mut stream, target, &request, arrived, deadline) {
                Ok(reply) => send(&mut stream, &reply, self.config.stall, true),
                Err(early) => self.give_up(&mut stream, early),
            };
        }
        match self.answer(&request) {
            Some(reply) => send(&mut stream, &reply, self.config.stall, true),
            None => self.events(stream, &request),
        }
    }

    fn resume_point(&self, request: &Request) -> Result<Option<u64>, &'static str> {
        if self.config.chat.is_none() {
            return Ok(None);
        }
        let header = match &request.last_event_ids[..] {
            [] => None,
            [one] => Some(one.as_str()),
            _ => return Err("repeated Last-Event-ID"),
        };
        header
            .or(request.since.as_deref())
            .map(|text| {
                text.parse::<u64>()
                    .map_err(|_| "Last-Event-ID and since must be whole numbers")
            })
            .transpose()
    }

    fn events(&self, mut stream: TcpStream, request: &Request) {
        let resume = match self.resume_point(request) {
            Ok(resume) => resume,
            Err(why) => return send(&mut stream, &bad_reply(why), self.config.stall, true),
        };
        let Some(_slot) = self.streams.acquire() else {
            let refusal = Reply::text(503, "too many event streams");
            return send(&mut stream, &refusal, self.config.stall, true);
        };
        let chat_ok = self
            .config
            .chat
            .as_ref()
            .is_some_and(|chat| chat.has_cookie(&request.cookies));
        let gone = Arc::new(AtomicBool::new(false));
        let hung_up = {
            let (shared, gone) = (Arc::clone(&self.shared), Arc::clone(&gone));
            let watching = self.watchers.acquire();
            move || {
                gone.store(true, Ordering::SeqCst);
                shared.wake_streams();
                drop(watching);
            }
        };
        let watch = self.config.watch;
        let outcome = serve_watched(&mut stream, watch, hung_up, Gone::Client, |stream| {
            self.stream_events(stream, resume, chat_ok, &gone)
        });
        match outcome {
            Ok(()) => {}
            Err(Gone::Client(e)) if client_left(&e) => {}
            Err(Gone::Client(e)) => eprintln!("team-watch: event stream ended: {e}"),
            Err(Gone::Model(e)) => eprintln!("team-watch: event stream ended: {e}"),
        }
        close(&stream);
    }

    fn stream_events(
        &self,
        stream: &mut TcpStream,
        resume: Option<u64>,
        chat_ok: bool,
        gone: &AtomicBool,
    ) -> Result<(), Gone> {
        let (shared, config) = (&self.shared, &self.config);
        let event = || {
            model_json(shared, config)
                .map(|json| format!("event: model\ndata: {json}\n\n").into_bytes())
                .map_err(Gone::Model)
        };
        let put = |stream: &mut TcpStream, bytes: &[u8]| {
            write_within(stream, bytes, config.stall).map_err(Gone::Client)
        };
        put(stream, &event_head())?;
        let mut seen = shared.generation();
        put(stream, &event()?)?;
        let mut sent = self.send_chat(stream, resume, chat_ok)?;
        loop {
            match shared.wait_signal(seen, sent, config.heartbeat, gone) {
                Signal::Stopped | Signal::Gone => return Ok(()),
                Signal::Timeout => put(stream, b": keep-alive\n\n")?,
                Signal::Board(generation) => {
                    seen = generation;
                    put(stream, &event()?)?;
                }
                Signal::Chat => sent = self.send_chat(stream, Some(sent), chat_ok)?,
            }
        }
    }

    fn send_chat(
        &self,
        stream: &mut TcpStream,
        after: Option<u64>,
        chat_ok: bool,
    ) -> Result<u64, Gone> {
        let (events, newest) = self.shared.chat_since(after);
        let events = if chat_ok { events } else { Vec::new() };
        for (seq, data) in events {
            let frame = format!("id: {seq}\nevent: chat\ndata: {data}\n\n");
            write_within(stream, frame.as_bytes(), self.config.stall).map_err(Gone::Client)?;
        }
        Ok(newest)
    }
}

enum Gone {
    Client(io::Error),
    Model(String),
}

fn aborted_while_queued(error: &io::Error) -> bool {
    use io::ErrorKind::{ConnectionAborted, ConnectionReset};
    matches!(error.kind(), ConnectionAborted | ConnectionReset)
}

fn transient(error: &io::Error) -> bool {
    use io::ErrorKind::{Interrupted, TimedOut, WouldBlock};
    matches!(error.kind(), Interrupted | WouldBlock | TimedOut) || out_of_resources(error)
}

#[cfg(unix)]
fn out_of_resources(error: &io::Error) -> bool {
    matches!(
        error.raw_os_error(),
        Some(code) if [libc::EMFILE, libc::ENFILE, libc::ENOBUFS, libc::ENOMEM].contains(&code)
    )
}

#[cfg(not(unix))]
fn out_of_resources(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(10024 | 10055))
}

fn refuse(context: &Arc<Context>, mut stream: TcpStream) {
    let refusal = Reply::text(503, "too many connections");
    let Some(permit) = context.refusals.acquire() else {
        return send(&mut stream, &refusal, REFUSAL_DEADLINE, false);
    };
    let spawned = thread::Builder::new().spawn(move || {
        send(&mut stream, &refusal, REFUSAL_DEADLINE, true);
        drop(permit);
    });
    if let Err(e) = spawned {
        eprintln!("team-watch: could not start a refusal thread: {e}");
    }
}

fn admit(context: &Arc<Context>, stream: TcpStream) {
    let Some(permit) = context.connections.acquire() else {
        return refuse(context, stream);
    };
    let context = Arc::clone(context);
    let spawned = thread::Builder::new().spawn(move || {
        context.serve(stream);
        drop(permit);
    });
    if let Err(e) = spawned {
        eprintln!("team-watch: could not start a connection thread: {e}");
    }
}

fn accept_loop(mut incoming: impl Incoming, context: &Arc<Context>) {
    let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
        accept_until_stopped(&mut incoming, context)
    }));
    context.accept_ended.store(true, Ordering::SeqCst);
    if let Err(payload) = outcome {
        let reason = panic_reason(payload.as_ref());
        context.fail(format!(
            "server stopped: the accept thread panicked: {reason}"
        ));
    }
}

fn accept_until_stopped(incoming: &mut impl Incoming, context: &Arc<Context>) {
    while !context.shared.is_stopped() {
        match incoming.accept() {
            Ok(stream) if context.shared.is_stopped() => return close(&stream),
            Ok(stream) => admit(context, stream),
            Err(e) if aborted_while_queued(&e) => {}
            Err(e) if transient(&e) => {
                eprintln!("team-watch: accept: {e}");
                thread::sleep(ACCEPT_BACKOFF);
            }
            Err(e) => {
                context.accept_ended.store(true, Ordering::SeqCst);
                return context.fail(format!("server stopped: accepting connections: {e}"));
            }
        }
    }
}

/// The running server: one accept thread and one thread per connection.
pub struct Server {
    port: u16,
    context: Arc<Context>,
    accept: JoinHandle<()>,
}

impl Server {
    /// Serves on `listener`; the caller binds it, with `bind`, to `127.0.0.1` only.
    pub fn start(
        listener: TcpListener,
        shared: &Arc<Shared>,
        config: Config,
    ) -> Result<Self, String> {
        let port = listener
            .local_addr()
            .map_err(|e| format!("listener address: {e}"))?
            .port();
        Ok(Self::start_with(listener, port, shared, config))
    }

    /// Serves connections from `incoming`, which must be reachable at `127.0.0.1:port`.
    pub fn start_with(
        incoming: impl Incoming,
        port: u16,
        shared: &Arc<Shared>,
        config: Config,
    ) -> Self {
        let turns = Turns::new(config.turn_timeout);
        let context = Arc::new(Context {
            shared: Arc::clone(shared),
            connections: Gate::new(config.max_connections),
            streams: Gate::new(config.max_streams),
            watchers: Gate::new(usize::MAX),
            refusals: Gate::new(MAX_REFUSALS),
            config,
            port,
            failure: Mutex::new(None),
            accept_ended: AtomicBool::new(false),
            turns,
        });
        let accept = {
            let context = Arc::clone(&context);
            thread::spawn(move || accept_loop(incoming, &context))
        };
        Self {
            port,
            context,
            accept,
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The chat turns this server runs.
    pub fn turns(&self) -> Arc<Turns> {
        Arc::clone(&self.context.turns)
    }

    pub fn open_connections(&self) -> usize {
        self.context.connections.count()
    }

    pub fn open_streams(&self) -> usize {
        self.context.streams.count()
    }

    /// The watchers still reading an event stream's socket for its client hanging up.
    pub fn open_watchers(&self) -> usize {
        self.context.watchers.count()
    }

    /// Blocks until the program stops; an error means the listener failed or the accept thread panicked.
    pub fn wait(&self) -> Result<(), String> {
        let shared = &self.context.shared;
        let mut seen = shared.generation();
        loop {
            match shared.wait_change(seen, Duration::from_secs(3600)) {
                Wake::Stopped => break,
                Wake::Changed(generation) => seen = generation,
                Wake::Timeout => {}
            }
        }
        match locked(&self.context.failure).take() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// Stops the program's threads, ends every chat turn and waits for the accept thread; open streams end on their own.
    pub fn stop(self) {
        self.context.shared.stop();
        self.context.turns.stop_all();
        if let Err(e) = TcpStream::connect(("127.0.0.1", self.port)) {
            if !self.context.accept_ended.load(Ordering::SeqCst) {
                eprintln!("team-watch: waking the accept thread: {e}");
            }
        }
        if self.accept.join().is_err() {
            eprintln!("team-watch: the accept thread had panicked");
        }
    }
}
