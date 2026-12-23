use std::ffi::OsString;
use std::fmt;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use wait_timeout::ChildExt;

/// Local commands (`team-status`, `team-schedule`) get this long.
pub const LOCAL_TIMEOUT: Duration = Duration::from_secs(10);
/// Commands that reach GitHub (`gh`, `team-status --scope-json`) get this long.
pub const GITHUB_TIMEOUT: Duration = Duration::from_secs(30);

/// Why a command produced no output.
#[derive(Debug)]
pub enum RunError {
    Spawn {
        program: String,
        error: String,
    },
    Timeout {
        program: String,
        secs: f64,
    },
    Exit {
        program: String,
        code: Option<i32>,
        stderr: String,
    },
    Output {
        program: String,
        error: String,
    },
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn { program, error } => write!(f, "{program} could not start: {error}"),
            Self::Timeout { program, secs } => write!(f, "{program} timed out after {secs}s"),
            Self::Exit {
                program,
                code,
                stderr,
            } => {
                let code = code.map_or("by signal".to_string(), |c| c.to_string());
                write!(f, "{program} exited {code}: {stderr}")
            }
            Self::Output { program, error } => write!(f, "{program} output unreadable: {error}"),
        }
    }
}

impl std::error::Error for RunError {}

/// Runs external commands with a deadline. Never writes to their stdin.
#[derive(Clone, Debug)]
pub struct Runner {
    path: Option<OsString>,
    local: Duration,
    github: Duration,
}

impl Default for Runner {
    fn default() -> Self {
        Self::new()
    }
}

impl Runner {
    pub fn new() -> Self {
        Self {
            path: None,
            local: LOCAL_TIMEOUT,
            github: GITHUB_TIMEOUT,
        }
    }

    /// Looks `dir` up before the inherited `PATH` for the commands it runs.
    pub fn with_path_prefix(mut self, dir: &Path) -> Self {
        let mut dirs = vec![dir.to_path_buf()];
        dirs.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        self.path = std::env::join_paths(dirs).ok();
        self
    }

    pub fn with_timeouts(mut self, local: Duration, github: Duration) -> Self {
        self.local = local;
        self.github = github;
        self
    }

    pub fn local(&self, program: &str, args: &[&str]) -> Result<String, RunError> {
        self.run(program, args, self.local)
    }

    pub fn github(&self, program: &str, args: &[&str]) -> Result<String, RunError> {
        self.run(program, args, self.github)
    }

    pub fn run(&self, program: &str, args: &[&str], timeout: Duration) -> Result<String, RunError> {
        let name = program.to_string();
        let mut command = Command::new(program);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(path) = &self.path {
            command.env("PATH", path);
        }
        let mut child = command.spawn().map_err(|e| RunError::Spawn {
            program: name.clone(),
            error: e.to_string(),
        })?;
        let out = drain(child.stdout.take());
        let err = drain(child.stderr.take());
        let status = child.wait_timeout(timeout).map_err(|e| RunError::Spawn {
            program: name.clone(),
            error: e.to_string(),
        })?;
        let Some(status) = status else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(RunError::Timeout {
                program: name,
                secs: timeout.as_secs_f64(),
            });
        };
        let stdout = collect(out, &name)?;
        let stderr = collect(err, &name)?;
        if status.success() {
            return String::from_utf8(stdout).map_err(|e| RunError::Output {
                program: name,
                error: e.to_string(),
            });
        }
        let stderr = String::from_utf8_lossy(&stderr).trim().to_string();
        Err(RunError::Exit {
            program: name,
            code: status.code(),
            stderr,
        })
    }
}

type Drain = thread::JoinHandle<io::Result<Vec<u8>>>;

fn drain<R: Read + Send + 'static>(stream: Option<R>) -> Drain {
    thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut stream) = stream {
            stream.read_to_end(&mut buf)?;
        }
        Ok(buf)
    })
}

fn collect(handle: Drain, program: &str) -> Result<Vec<u8>, RunError> {
    let output = |error: String| RunError::Output {
        program: program.to_string(),
        error,
    };
    handle
        .join()
        .map_err(|_| output("reader thread panicked".into()))?
        .map_err(|e| output(e.to_string()))
}
