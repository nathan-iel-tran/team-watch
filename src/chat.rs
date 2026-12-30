use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The most subdirectory names `GET /chat/dirs` lists.
pub const MAX_DIRS: usize = 500;

/// The most body bytes a chat request may announce.
pub const MAX_BODY: usize = 64 * 1024;
/// The name of the cookie that proves a client used the launch link.
pub const COOKIE: &str = "team_watch_chat";
/// The environment variable that sets the chat root.
pub const ROOT_VAR: &str = "TEAM_WATCH_CHAT_ROOT";
/// The environment variable that sets how long a turn may run, in whole seconds.
pub const TURN_TIMEOUT_VAR: &str = "TEAM_WATCH_CHAT_TURN_TIMEOUT";
/// How long a turn may run when `TURN_TIMEOUT_VAR` is unset.
pub const DEFAULT_TURN_TIMEOUT: Duration = Duration::from_secs(30 * 60);

const MAX_TURN_TIMEOUT_SECS: u64 = 365 * 24 * 60 * 60;
const MAX_SESSION_ID: usize = 128;
const MAX_TURN_ID: usize = 21;
const TOKEN_BYTES: usize = 32;

/// What a chat request needs to be allowed: the cookie the launch link hands out and the directory every path must be inside.
/// The link is printed once at start and works once; the cookie value is a second secret that no response body holds.
#[derive(Clone)]
pub struct Chat {
    /// Canonical.
    pub root: PathBuf,
    link: String,
    session: String,
    link_used: Arc<AtomicBool>,
}

/// Why a chat request was refused: the status and the text of the reply.
#[derive(Debug, PartialEq, Eq)]
pub struct Refusal {
    pub status: u16,
    pub why: String,
}

fn refuse<T>(status: u16, why: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal {
        status,
        why: why.into(),
    })
}

/// The request headers a chat route looks at, by how often each came.
pub struct Headers<'a> {
    pub origins: &'a [String],
    pub cookies: &'a [String],
    pub content_types: &'a [String],
    pub content_length: Option<u64>,
}

/// A turn to start.
#[derive(Debug)]
pub struct Start {
    pub path: PathBuf,
    pub prompt: String,
    pub session_id: Option<String>,
}

/// The subdirectories of the chat root, as `GET /chat/dirs` sends them.
#[derive(Debug, Serialize)]
pub struct Dirs {
    pub root: PathBuf,
    pub dirs: Vec<String>,
    pub truncated: bool,
}

/// The turn a `POST /chat/stop` names.
#[derive(Debug, PartialEq, Eq)]
pub enum Stop {
    Turn(String),
    Session(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartBody {
    path: String,
    prompt: String,
    session_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StopBody {
    turn: Option<String>,
    session_id: Option<String>,
}

/// 256 bits from the operating system's random source, as 64 lower-case hex digits.
pub fn random_token() -> Result<String, String> {
    let mut bytes = [0u8; TOKEN_BYTES];
    File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .map_err(|e| format!("reading the operating system's random source: {e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn same_text(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |diff, (x, y)| diff | (x ^ y))
            == 0
}

fn is_json_type(value: &str) -> bool {
    let (media, param) = match value.split_once(';') {
        Some((media, param)) => (media, Some(param.trim())),
        None => (value, None),
    };
    let param_ok = match param {
        Some(param) => param.eq_ignore_ascii_case("charset=utf-8"),
        None => true,
    };
    media.trim().eq_ignore_ascii_case("application/json") && param_ok
}

fn valid_session_id(id: &str) -> bool {
    (1..=MAX_SESSION_ID).contains(&id.len())
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn session_id(id: &str) -> Result<(), Refusal> {
    if valid_session_id(id) {
        return Ok(());
    }
    refuse(
        400,
        format!("session_id must be 1 to {MAX_SESSION_ID} characters of A-Z a-z 0-9 - _, not starting with - or _"),
    )
}

fn valid_turn_id(id: &str) -> bool {
    id.len() <= MAX_TURN_ID
        && id
            .strip_prefix('t')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn turn_id(id: &str) -> Result<(), Refusal> {
    if valid_turn_id(id) {
        return Ok(());
    }
    refuse(400, "turn must be t followed by digits")
}

fn not_a_directory(error: &io::Error) -> bool {
    #[cfg(unix)]
    let looped = matches!(
        error.raw_os_error(),
        Some(code) if code == libc::ELOOP || code == libc::ENOTDIR
    );
    #[cfg(not(unix))]
    let looped = false;
    looped || error.kind() == io::ErrorKind::NotFound
}

impl Chat {
    /// A chat server's secrets and root: `link` goes in the URL team-watch prints, `session` in the cookie the link buys.
    pub fn new(root: PathBuf, link: String, session: String) -> Self {
        Self {
            root,
            link,
            session,
            link_used: Arc::new(AtomicBool::new(false)),
        }
    }

    /// The value the printed link carries.
    pub fn link(&self) -> &str {
        &self.link
    }

    /// Whether `presented` is the launch link and this is its first use; a first use spends it.
    pub fn redeem(&self, presented: &str) -> bool {
        same_text(presented, &self.link)
            && self
                .link_used
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
    }

    /// The cookie's name: `COOKIE` and the first 8 characters of this launch's session value, because a browser
    /// shares cookies between ports and two instances must not overwrite each other's.
    pub fn cookie_name(&self) -> String {
        let tag: String = self.session.chars().take(8).collect();
        format!("{COOKIE}_{tag}")
    }

    /// The `Set-Cookie` value that proves a client used the link.
    pub fn set_cookie(&self) -> String {
        format!(
            "{}={}; HttpOnly; SameSite=Strict; Path=/",
            self.cookie_name(),
            self.session
        )
    }

    /// Whether the request carries exactly one cookie of our name and it is the session value.
    pub fn has_cookie(&self, cookies: &[String]) -> bool {
        let name = self.cookie_name();
        let mut ours = cookies
            .iter()
            .flat_map(|line| line.split(';'))
            .filter_map(|pair| pair.trim().split_once('='))
            .filter(|(candidate, _)| *candidate == name);
        match (ours.next(), ours.next()) {
            (Some((_, value)), None) => same_text(value, &self.session),
            _ => false,
        }
    }

    fn check_cookie(&self, cookies: &[String]) -> Result<(), Refusal> {
        if self.has_cookie(cookies) {
            return Ok(());
        }
        refuse(
            401,
            "unauthorized: open the link team-watch printed at start (it works once; restart team-watch for a new one)",
        )
    }

    /// Checks the Origin, the cookie, the Content-Type and the announced length of a chat request, in that order.
    pub fn authorize(&self, port: u16, headers: &Headers) -> Result<(), Refusal> {
        let ours = [
            format!("http://127.0.0.1:{port}"),
            format!("http://localhost:{port}"),
        ];
        match headers.origins {
            [origin] if ours.contains(origin) => {}
            _ => return refuse(403, "forbidden: Origin"),
        }
        self.check_cookie(headers.cookies)?;
        match headers.content_types {
            [kind] if is_json_type(kind) => {}
            _ => return refuse(415, "Content-Type must be application/json"),
        }
        match headers.content_length {
            None | Some(0) => refuse(400, "a JSON body is required"),
            Some(n) if n > MAX_BODY as u64 => refuse(413, format!("body over {MAX_BODY} bytes")),
            Some(_) => Ok(()),
        }
    }

    /// Refuses a GET chat route's request that lacks the cookie.
    pub fn require_cookie(&self, cookies: &[String]) -> Result<(), Refusal> {
        self.check_cookie(cookies)
    }

    /// The `GET /chat/dirs` answer: the root and the names of its immediate subdirectories that stay inside it, for a request that carries the cookie.
    pub fn dirs(&self, cookies: &[String]) -> Result<Dirs, Refusal> {
        self.check_cookie(cookies)?;
        let entries = fs::read_dir(&self.root).or_else(|e| {
            refuse(
                500,
                format!("reading the chat root {}: {e}", self.root.display()),
            )
        })?;
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.or_else(|e| refuse(500, format!("reading the chat root: {e}")))?;
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if !name.starts_with('.') && self.inside_directory(&name, &entry.path())? {
                names.push(name);
            }
        }
        names.sort();
        let truncated = names.len() > MAX_DIRS;
        names.truncate(MAX_DIRS);
        Ok(Dirs {
            root: self.root.clone(),
            dirs: names,
            truncated,
        })
    }

    /// Checks a `POST /chat` body and resolves its path inside the root.
    pub fn start(&self, body: &[u8]) -> Result<Start, Refusal> {
        let parsed: StartBody =
            serde_json::from_slice(body).or_else(|e| refuse(400, format!("bad JSON body: {e}")))?;
        if parsed.prompt.trim().is_empty() {
            return refuse(400, "prompt is empty");
        }
        if let Some(id) = &parsed.session_id {
            session_id(id)?;
        }
        Ok(Start {
            path: self.resolve(&parsed.path)?,
            prompt: parsed.prompt,
            session_id: parsed.session_id,
        })
    }

    fn inside_directory(&self, name: &str, path: &Path) -> Result<bool, Refusal> {
        let examined = |e: io::Error| {
            refuse(
                500,
                format!(
                    "examining {name} in the chat root {}: {e}",
                    self.root.display()
                ),
            )
        };
        match fs::metadata(path) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return Ok(false),
            Err(e) if not_a_directory(&e) => return Ok(false),
            Err(e) => return examined(e),
        }
        match fs::canonicalize(path) {
            Ok(real) => Ok(real.starts_with(&self.root)),
            Err(e) if not_a_directory(&e) => Ok(false),
            Err(e) => examined(e),
        }
    }

    /// Checks a `POST /chat/stop` body: exactly one of `turn` and `session_id`.
    pub fn stop(&self, body: &[u8]) -> Result<Stop, Refusal> {
        let parsed: StopBody =
            serde_json::from_slice(body).or_else(|e| refuse(400, format!("bad JSON body: {e}")))?;
        match (parsed.turn, parsed.session_id) {
            (Some(turn), None) => {
                turn_id(&turn)?;
                Ok(Stop::Turn(turn))
            }
            (None, Some(id)) => {
                session_id(&id)?;
                Ok(Stop::Session(id))
            }
            _ => refuse(400, "send exactly one of turn and session_id"),
        }
    }

    fn resolve(&self, raw: &str) -> Result<PathBuf, Refusal> {
        if raw.is_empty() || raw.contains('\0') || !Path::new(raw).is_absolute() {
            return refuse(400, "path must be an absolute directory");
        }
        let (located, exists) = locate(Path::new(raw));
        if !located.starts_with(&self.root) {
            return refuse(403, "forbidden: path is outside the chat root");
        }
        if !exists {
            return refuse(400, "path does not exist");
        }
        if !located.is_dir() {
            return refuse(400, "path is not a directory");
        }
        Ok(located)
    }
}

const MAX_LINKS: u32 = 32;

fn locate(raw: &Path) -> (PathBuf, bool) {
    locate_following(raw, 0)
}

fn locate_following(raw: &Path, links: u32) -> (PathBuf, bool) {
    let mut missing: Vec<&std::ffi::OsStr> = Vec::new();
    let mut prefix = raw;
    loop {
        if let Ok(target) = fs::read_link(prefix) {
            if fs::canonicalize(prefix).is_err() {
                if links >= MAX_LINKS {
                    return (PathBuf::from("/"), false);
                }
                let mut next = prefix.parent().unwrap_or(Path::new("/")).join(target);
                next.extend(missing.iter().rev());
                return (locate_following(&next, links + 1).0, false);
            }
        }
        if let Ok(mut resolved) = fs::canonicalize(prefix) {
            let exists = missing.is_empty();
            for name in missing.into_iter().rev() {
                if name == ".." {
                    resolved.pop();
                } else if name != "." {
                    resolved.push(name);
                }
            }
            return (resolved, exists);
        }
        let (Some(name), Some(parent)) =
            (prefix.file_name().or(Some("..".as_ref())), prefix.parent())
        else {
            return (PathBuf::from("/"), false);
        };
        missing.push(name);
        prefix = parent;
    }
}

#[derive(Deserialize)]
struct ConfigFile {
    chat: Option<ConfigChat>,
}

#[derive(Deserialize)]
struct ConfigChat {
    root: Option<String>,
}

fn configured_root(config_dir: Result<&Path, String>) -> Result<Option<String>, String> {
    let path = config_dir?.join("config.json");
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let parsed: ConfigFile = serde_json::from_reader(io::BufReader::new(file))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(parsed.chat.and_then(|chat| chat.root))
}

/// The canonical chat root: `TEAM_WATCH_CHAT_ROOT`, else `chat.root` in `config.json` under `config_dir`, else `$HOME/Github`.
/// Empty variables count as unset; the root must be absolute and an existing directory.
/// `config_dir` is an error when it could not be worked out, which matters only if the variable is unset.
pub fn root(
    get: impl Fn(&str) -> Option<OsString>,
    config_dir: Result<&Path, String>,
) -> Result<PathBuf, String> {
    let var = |name: &str| get(name).filter(|v| !v.is_empty());
    let wanted: PathBuf = match var(ROOT_VAR) {
        Some(value) => PathBuf::from(value),
        None => match configured_root(config_dir)? {
            Some(value) => PathBuf::from(value),
            None => {
                let home = var("HOME").ok_or_else(|| {
                    format!("no chat root: {ROOT_VAR} and chat.root are unset and HOME is not set")
                })?;
                PathBuf::from(home).join("Github")
            }
        },
    };
    if !wanted.is_absolute() {
        return Err(format!(
            "chat root {}: must be an absolute path",
            wanted.display()
        ));
    }
    let canonical =
        fs::canonicalize(&wanted).map_err(|e| format!("chat root {}: {e}", wanted.display()))?;
    if !canonical.is_dir() {
        return Err(format!("chat root {}: not a directory", wanted.display()));
    }
    Ok(canonical)
}

impl Chat {
    /// A new launch: the root from `root`, a fresh link and a fresh cookie value.
    pub fn launch(
        get: impl Fn(&str) -> Option<OsString>,
        config_dir: Result<&Path, String>,
    ) -> Result<Self, String> {
        Ok(Self::new(
            root(get, config_dir)?,
            random_token()?,
            random_token()?,
        ))
    }
}

/// How long a turn may run: `TEAM_WATCH_CHAT_TURN_TIMEOUT` in whole seconds above 0, else 30 minutes.
/// An empty variable counts as unset.
pub fn turn_timeout(get: impl Fn(&str) -> Option<OsString>) -> Result<Duration, String> {
    let Some(value) = get(TURN_TIMEOUT_VAR).filter(|v| !v.is_empty()) else {
        return Ok(DEFAULT_TURN_TIMEOUT);
    };
    let text = value.to_string_lossy();
    match text.parse::<u64>() {
        Ok(secs) if (1..=MAX_TURN_TIMEOUT_SECS).contains(&secs) => Ok(Duration::from_secs(secs)),
        _ => Err(format!(
            "{TURN_TIMEOUT_VAR} {text:?}: want a whole number of seconds from 1 to {MAX_TURN_TIMEOUT_SECS}"
        )),
    }
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// The first executable file called `program` in the directories of `path`.
pub fn find_on_path(program: &str, path: Option<OsString>) -> Result<PathBuf, String> {
    let path = path.unwrap_or_default();
    std::env::split_paths(&path)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(program))
        .find(|candidate| is_executable(candidate))
        .ok_or_else(|| {
            format!("{program} was not found on PATH; --chat runs it for every turn, so install the Claude Code CLI or fix PATH")
        })
}
