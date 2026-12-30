use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The most subdirectory names `GET /chat/dirs` lists.
pub const MAX_DIRS: usize = 500;

/// The most body bytes a chat request may announce.
pub const MAX_BODY: usize = 64 * 1024;
/// The request header that carries the per-launch token.
pub const TOKEN_HEADER: &str = "X-Team-Watch-Token";
/// The environment variable that sets the chat root.
pub const ROOT_VAR: &str = "TEAM_WATCH_CHAT_ROOT";

const MAX_SESSION_ID: usize = 128;
const TOKEN_BYTES: usize = 32;

/// What a chat request needs to be allowed: the launch token and the directory every path must be inside.
#[derive(Clone)]
pub struct Chat {
    pub token: String,
    /// Canonical.
    pub root: PathBuf,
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
    pub tokens: &'a [String],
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

/// A turn to stop.
#[derive(Debug)]
pub struct Stop {
    pub session_id: String,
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
    session_id: String,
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

impl Chat {
    /// Checks the Origin, the token, the Content-Type and the announced length of a chat request, in that order.
    pub fn authorize(&self, port: u16, headers: &Headers) -> Result<(), Refusal> {
        let ours = [
            format!("http://127.0.0.1:{port}"),
            format!("http://localhost:{port}"),
        ];
        match headers.origins {
            [origin] if ours.contains(origin) => {}
            _ => return refuse(403, "forbidden: Origin"),
        }
        self.check_token(headers.tokens)?;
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

    fn check_token(&self, tokens: &[String]) -> Result<(), Refusal> {
        match tokens {
            [token] if same_text(token, &self.token) => Ok(()),
            _ => refuse(403, format!("forbidden: {TOKEN_HEADER}")),
        }
    }

    /// The `GET /chat/dirs` answer: the root and the names of its immediate subdirectories, for a request that carries the token.
    pub fn dirs(&self, tokens: &[String]) -> Result<Dirs, Refusal> {
        self.check_token(tokens)?;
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
            if !name.starts_with('.') && entry.path().is_dir() {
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

    /// Checks a `POST /chat/stop` body.
    pub fn stop(&self, body: &[u8]) -> Result<Stop, Refusal> {
        let parsed: StopBody =
            serde_json::from_slice(body).or_else(|e| refuse(400, format!("bad JSON body: {e}")))?;
        session_id(&parsed.session_id)?;
        Ok(Stop {
            session_id: parsed.session_id,
        })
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
    /// A new launch: the root from `root` and a fresh token.
    pub fn launch(
        get: impl Fn(&str) -> Option<OsString>,
        config_dir: Result<&Path, String>,
    ) -> Result<Self, String> {
        Ok(Self {
            root: root(get, config_dir)?,
            token: random_token()?,
        })
    }
}
