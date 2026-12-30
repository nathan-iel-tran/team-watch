use std::io;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// A browser command: the program and its arguments, run directly and never through a shell.
#[derive(Debug, PartialEq, Eq)]
pub struct Opener {
    pub program: String,
    pub args: Vec<String>,
}

/// What to tell the user at launch and whether to open a browser.
#[derive(Debug)]
pub struct Plan {
    pub lines: Vec<String>,
    pub open: Option<Opener>,
    url: String,
    scratch: PathBuf,
    page_dir: Option<PathBuf>,
}

/// The line that prints the one-use chat link, and why the opener was dropped, if it was.
#[derive(Debug)]
pub struct ChatLink {
    pub line: String,
    pub failure: Option<io::Error>,
}

impl Plan {
    /// Returns the line that prints the one-use chat link. The opener, if any, is pointed at a
    /// private HTML page that redirects to the link, so the link is in no process's arguments;
    /// when the page cannot be written the opener is dropped and the reason is in `failure`.
    pub fn chat_link(&mut self, link: &str) -> ChatLink {
        let linked = format!("{}/?chat={link}", self.url);
        let line = format!("chat link (works once): {linked}");
        let mut failure = None;
        if let Some(opener) = self.open.as_mut() {
            match write_page(&self.scratch, &linked) {
                Ok((dir, file)) => {
                    if let Some(arg) = opener.args.last_mut() {
                        *arg = file.to_string_lossy().into_owned();
                    }
                    self.page_dir = Some(dir);
                }
                Err(e) => {
                    self.open = None;
                    failure = Some(e);
                }
            }
        }
        ChatLink { line, failure }
    }

    /// The directory that holds the redirect page, once `chat_link` has written it.
    pub fn page_dir(&self) -> Option<&Path> {
        self.page_dir.as_deref()
    }
}

#[cfg(unix)]
fn write_page(scratch: &Path, linked: &str) -> io::Result<(PathBuf, PathBuf)> {
    use std::fs::{self, DirBuilder, OpenOptions};
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};

    let token = crate::chat::random_token().map_err(io::Error::other)?;
    let dir = std::path::absolute(scratch.join(format!("team-watch-{token}")))?;
    let made = |what: &str, e: io::Error| {
        io::Error::new(e.kind(), format!("{what} {}: {e}", dir.display()))
    };
    DirBuilder::new()
        .mode(0o700)
        .create(&dir)
        .map_err(|e| made("cannot create", e))?;
    let file = dir.join("open.html");
    let page = format!(
        "<!doctype html>\n<meta charset=\"utf-8\">\n<meta http-equiv=\"refresh\" content=\"0;url={linked}\">\n<title>team-watch</title>\n"
    );
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&file)
        .and_then(|mut handle| handle.write_all(page.as_bytes()));
    if let Err(e) = written {
        return Err(match fs::remove_dir_all(&dir) {
            Ok(()) => made("cannot write into", e),
            Err(cleanup) => made(
                &format!("cannot write into (and could not remove it: {cleanup})"),
                e,
            ),
        });
    }
    Ok((dir, file))
}

#[cfg(not(unix))]
fn write_page(_scratch: &Path, _linked: &str) -> io::Result<(PathBuf, PathBuf)> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "the chat opener page is not supported on this platform",
    ))
}

/// Removes `dir` and what is in it when the process ends, by a normal return from `main` or by
/// `std::process::exit`, which the signal exits use. Call it once.
#[cfg(unix)]
pub fn remove_at_exit(dir: &Path) -> io::Result<()> {
    use std::sync::OnceLock;

    static DIR: OnceLock<PathBuf> = OnceLock::new();

    extern "C" fn remove() {
        let Some(dir) = DIR.get() else { return };
        match std::fs::remove_dir_all(dir) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                eprintln!("team-watch: cannot remove {}: {e}", dir.display());
            }
            _ => {}
        }
    }

    let registered = DIR
        .set(dir.to_path_buf())
        .map_err(|_| io::Error::other("an exit removal is already registered"))
        .and_then(|()| {
            if unsafe { libc::atexit(remove) } == 0 {
                Ok(())
            } else {
                Err(io::Error::last_os_error())
            }
        });
    registered.map_err(|e| match std::fs::remove_dir_all(dir) {
        Ok(()) => e,
        Err(cleanup) => io::Error::other(format!("{e}; and {} stays: {cleanup}", dir.display())),
    })
}

fn scratch_dir(var: &impl Fn(&str) -> Option<String>) -> PathBuf {
    var("XDG_RUNTIME_DIR")
        .into_iter()
        .chain(var("TMPDIR"))
        .map(PathBuf::from)
        .find(|path| path.is_absolute())
        .unwrap_or_else(|| {
            if cfg!(unix) {
                PathBuf::from("/tmp")
            } else {
                std::env::temp_dir()
            }
        })
}

fn platform_opener(url: &str) -> Opener {
    let (program, mut args) = if cfg!(windows) {
        ("rundll32", vec!["url.dll,FileProtocolHandler".to_string()])
    } else if cfg!(target_os = "macos") {
        ("open", Vec::new())
    } else {
        ("xdg-open", Vec::new())
    };
    args.push(url.to_string());
    Opener {
        program: program.into(),
        args,
    }
}

fn tunnel_host(connection: &str) -> String {
    connection
        .split_whitespace()
        .nth(2)
        .and_then(|field| field.parse::<IpAddr>().ok())
        .map_or_else(|| "<host>".to_string(), |ip| ip.to_string())
}

/// Decides the launch output from the environment. Under SSH the `ssh -L` line is printed, and
/// no browser opens when neither `DISPLAY` nor `BROWSER` is set. Empty variables count as unset.
pub fn plan(env: impl Fn(&str) -> Option<String>, port: u16, no_open: bool) -> Plan {
    let var = |name: &str| env(name).filter(|v| !v.is_empty());
    let url = format!("http://127.0.0.1:{port}");
    let mut lines = vec![format!("team-watch on {url}")];
    let ssh = var("SSH_CONNECTION");
    if let Some(connection) = &ssh {
        lines.push(format!(
            "ssh -L {port}:127.0.0.1:{port} {}",
            tunnel_host(connection)
        ));
    }
    let browser = var("BROWSER");
    let headless = ssh.is_some() && var("DISPLAY").is_none() && browser.is_none();
    let open = (!no_open && !headless).then(|| match browser {
        Some(program) => Opener {
            program,
            args: vec![url.clone()],
        },
        None => platform_opener(&url),
    });
    Plan {
        lines,
        open,
        url,
        scratch: scratch_dir(&var),
        page_dir: None,
    }
}

/// Starts the opener without waiting for it; the caller reaps the child with `finish`. On unix
/// the opener gets its own process group, so a Ctrl-C or a closed terminal aimed at team-watch
/// does not also kill a browser the opener runs in the foreground.
pub fn open(opener: &Opener) -> io::Result<Child> {
    let mut command = Command::new(&opener.program);
    command
        .args(&opener.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command
        .spawn()
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", opener.program)))
}

/// Waits for the opener and describes how it failed: it exited non-zero, was killed, or could
/// not be waited for. `None` when it exited 0. The text names the program and the status, never
/// the URL.
pub fn finish(program: &str, mut child: Child) -> Option<String> {
    match child.wait() {
        Ok(status) if status.success() => None,
        Ok(status) => Some(format!("browser opener {program} failed: {status}")),
        Err(e) => Some(format!("browser opener {program}: cannot wait for it: {e}")),
    }
}
