use std::io::{self, Write};
use std::net::TcpListener;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use jiff::tz::TimeZone;
use tiny_http::{Header, Method, Request, Response};

use crate::live::{Now, Shared, Wake};
use crate::model::{self, Clock};

const WORKERS: usize = 8;
const MAX_STREAMS: usize = 4;
const HEARTBEAT: Duration = Duration::from_secs(15);
const STALL: Duration = Duration::from_secs(10);

const CSP: &str = "default-src 'self'; style-src 'self'; script-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'";
const SECURITY: [(&str, &str); 3] = [
    ("Content-Security-Policy", CSP),
    ("X-Content-Type-Options", "nosniff"),
    ("Cache-Control", "no-store"),
];

const INDEX: &str = include_str!("../assets/index.html");
const APP_JS: &str = include_str!("../assets/app.js");
const APP_CSS: &str = include_str!("../assets/app.css");

/// How the server builds models and treats event streams.
#[derive(Clone)]
pub struct Config {
    pub now: Now,
    pub zone: TimeZone,
    /// A comment goes out when a stream has been quiet this long.
    pub heartbeat: Duration,
    /// A stream whose client has not taken a write for this long is dropped and its slot freed.
    pub stall: Duration,
    pub max_streams: usize,
}

impl Config {
    pub fn new(now: Now, zone: TimeZone) -> Self {
        Self {
            now,
            zone,
            heartbeat: HEARTBEAT,
            stall: STALL,
            max_streams: MAX_STREAMS,
        }
    }
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).expect("static ASCII header")
}

fn reply(status: u16, kind: &str, body: impl Into<Vec<u8>>) -> Response<io::Cursor<Vec<u8>>> {
    let mut response = Response::from_data(body)
        .with_status_code(status)
        .with_header(header("Content-Type", kind));
    for (name, value) in SECURITY {
        response = response.with_header(header(name, value));
    }
    response
}

fn plain(status: u16, text: &str) -> Response<io::Cursor<Vec<u8>>> {
    reply(status, "text/plain; charset=utf-8", format!("{text}\n"))
}

fn host_is_ours(request: &Request, port: u16) -> bool {
    let mut hosts = request
        .headers()
        .iter()
        .filter(|h| h.field.equiv("Host"))
        .map(|h| h.value.as_str());
    let (Some(host), None) = (hosts.next(), hosts.next()) else {
        return false;
    };
    [format!("127.0.0.1:{port}"), format!("localhost:{port}")]
        .iter()
        .any(|ours| host.eq_ignore_ascii_case(ours))
}

fn model_json(shared: &Shared, config: &Config) -> Result<String, String> {
    let now = (config.now)().to_zoned(config.zone.clone());
    let clock = Clock::new(&now).map_err(|e| format!("clock: {e}"))?;
    let model = model::build(&shared.read(), &clock);
    serde_json::to_string(&model).map_err(|e| format!("model: {e}"))
}

struct Slots {
    open: Mutex<usize>,
    max: usize,
}

struct Slot(Arc<Slots>);

impl Slots {
    fn acquire(self: &Arc<Self>) -> Option<Slot> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        (*open < self.max).then(|| {
            *open += 1;
            Slot(Arc::clone(self))
        })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        *self.0.open.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
    }
}

fn routine(error: &io::Error) -> bool {
    use io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, NotConnected};
    matches!(
        error.kind(),
        BrokenPipe | ConnectionAborted | ConnectionReset | NotConnected
    )
}

enum Gone {
    Client(io::Error),
    Stalled,
    Model(String),
}

/// Writes on its own thread so a client that stops reading can block only that thread:
/// `tiny_http` offers no write timeout and no handle to the socket.
struct Pump {
    chunks: Sender<Vec<u8>>,
    acks: Receiver<io::Result<()>>,
    stall: Duration,
}

impl Pump {
    fn start<W: Write + Send + 'static>(mut writer: W, stall: Duration) -> Self {
        let (chunks, queue) = mpsc::channel::<Vec<u8>>();
        let (ack, acks) = mpsc::channel();
        thread::spawn(move || {
            for chunk in queue {
                let result = writer.write_all(&chunk).and_then(|()| writer.flush());
                let failed = result.is_err();
                if ack.send(result).is_err() || failed {
                    return;
                }
            }
        });
        Self {
            chunks,
            acks,
            stall,
        }
    }

    fn send(&self, chunk: impl Into<Vec<u8>>) -> Result<(), Gone> {
        let gone = || Gone::Client(io::ErrorKind::BrokenPipe.into());
        self.chunks.send(chunk.into()).map_err(|_| gone())?;
        match self.acks.recv_timeout(self.stall) {
            Ok(result) => result.map_err(Gone::Client),
            Err(RecvTimeoutError::Timeout) => Err(Gone::Stalled),
            Err(RecvTimeoutError::Disconnected) => Err(gone()),
        }
    }
}

fn event_head() -> String {
    let mut head = String::from(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nConnection: close\r\n",
    );
    for (name, value) in SECURITY {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    head
}

fn stream(shared: &Shared, config: &Config, pump: &Pump) -> Result<(), Gone> {
    let model_event = || {
        model_json(shared, config)
            .map(|json| format!("event: model\ndata: {json}\n\n"))
            .map_err(Gone::Model)
    };
    pump.send(event_head())?;
    let mut seen = shared.generation();
    pump.send(model_event()?)?;
    loop {
        match shared.wait_change(seen, config.heartbeat) {
            Wake::Stopped => return Ok(()),
            Wake::Timeout => pump.send(": keep-alive\n\n")?,
            Wake::Changed(generation) => {
                seen = generation;
                pump.send(model_event()?)?;
            }
        }
    }
}

/// Serves one `/events` client on the calling thread until it goes away, stalls or the program
/// stops: the model on connect, again on every generation change, and a comment when quiet.
pub fn serve_events<W: Write + Send + 'static>(shared: &Shared, config: &Config, writer: W) {
    let pump = Pump::start(writer, config.stall);
    match stream(shared, config, &pump) {
        Ok(()) => {}
        Err(Gone::Client(e)) if routine(&e) => {}
        Err(Gone::Client(e)) => eprintln!("team-watch: event stream write failed: {e}"),
        Err(Gone::Stalled) => {
            eprintln!("team-watch: event stream dropped: the client stopped reading")
        }
        Err(Gone::Model(e)) => eprintln!("team-watch: event stream ended: {e}"),
    }
}

struct Handler {
    shared: Arc<Shared>,
    config: Config,
    port: u16,
    slots: Arc<Slots>,
}

impl Handler {
    fn handle(&self, request: Request) {
        if !host_is_ours(&request, self.port) {
            return respond(request, plain(421, "misdirected request"));
        }
        if request.method() != &Method::Get {
            let refusal = plain(405, "method not allowed").with_header(header("Allow", "GET"));
            return respond(request, refusal);
        }
        let path = request.url().split('?').next().unwrap_or_default();
        match path {
            "/" => respond(request, reply(200, "text/html; charset=utf-8", INDEX)),
            "/app.js" => respond(
                request,
                reply(200, "text/javascript; charset=utf-8", APP_JS),
            ),
            "/app.css" => respond(request, reply(200, "text/css; charset=utf-8", APP_CSS)),
            "/model" => respond(request, self.model()),
            "/events" => self.events(request),
            _ => respond(request, plain(404, "not found")),
        }
    }

    fn model(&self) -> Response<io::Cursor<Vec<u8>>> {
        match model_json(&self.shared, &self.config) {
            Ok(json) => reply(200, "application/json; charset=utf-8", json),
            Err(e) => plain(500, &e),
        }
    }

    fn events(&self, request: Request) {
        let Some(slot) = self.slots.acquire() else {
            return respond(request, plain(503, "too many event streams"));
        };
        let (shared, config) = (Arc::clone(&self.shared), self.config.clone());
        let spawned = thread::Builder::new().spawn(move || {
            serve_events(&shared, &config, request.into_writer());
            drop(slot);
        });
        if let Err(e) = spawned {
            eprintln!("team-watch: could not start an event stream: {e}");
        }
    }
}

fn respond(request: Request, response: Response<io::Cursor<Vec<u8>>>) {
    if let Err(e) = request.respond(response) {
        eprintln!("team-watch: response not delivered: {e}");
    }
}

/// The running server: a fixed pool of worker threads over one `tiny_http` listener.
pub struct Server {
    port: u16,
    shared: Arc<Shared>,
    tiny: Arc<tiny_http::Server>,
    workers: Vec<JoinHandle<()>>,
    failure: Arc<Mutex<Option<String>>>,
}

impl Server {
    /// Serves on `listener`; the caller binds it, to `127.0.0.1` only.
    pub fn start(
        listener: TcpListener,
        shared: &Arc<Shared>,
        config: Config,
    ) -> Result<Self, String> {
        let port = listener
            .local_addr()
            .map_err(|e| format!("listener address: {e}"))?
            .port();
        let tiny =
            Arc::new(tiny_http::Server::from_listener(listener, None).map_err(|e| e.to_string())?);
        let failure = Arc::new(Mutex::new(None));
        let handler = Arc::new(Handler {
            shared: Arc::clone(shared),
            slots: Arc::new(Slots {
                open: Mutex::new(0),
                max: config.max_streams,
            }),
            config,
            port,
        });
        let workers = (0..WORKERS)
            .map(|_| {
                let (tiny, handler, failure) = (
                    Arc::clone(&tiny),
                    Arc::clone(&handler),
                    Arc::clone(&failure),
                );
                thread::spawn(move || work(&tiny, &handler, &failure))
            })
            .collect();
        Ok(Self {
            port,
            shared: Arc::clone(shared),
            tiny,
            workers,
            failure,
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Blocks until the program stops; an error means the listener failed.
    pub fn wait(&self) -> Result<(), String> {
        let mut seen = self.shared.generation();
        loop {
            match self.shared.wait_change(seen, Duration::from_secs(3600)) {
                Wake::Stopped => break,
                Wake::Changed(generation) => seen = generation,
                Wake::Timeout => {}
            }
        }
        match self
            .failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// Stops the program's threads and waits for the workers; open streams end on their own.
    pub fn stop(self) {
        self.shared.stop();
        for _ in &self.workers {
            self.tiny.unblock();
        }
        for worker in self.workers {
            if worker.join().is_err() {
                eprintln!("team-watch: a server worker had panicked");
            }
        }
    }
}

fn work(tiny: &tiny_http::Server, handler: &Handler, failure: &Mutex<Option<String>>) {
    while !handler.shared.is_stopped() {
        match tiny.recv() {
            Ok(request) => handler.handle(request),
            Err(e) => {
                if !handler.shared.is_stopped() {
                    *failure.lock().unwrap_or_else(PoisonError::into_inner) =
                        Some(format!("server stopped: {e}"));
                    handler.shared.stop();
                }
                return;
            }
        }
    }
}
