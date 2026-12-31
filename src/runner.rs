use std::ffi::OsString;
use std::fmt;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use wait_timeout::ChildExt;

/// Local commands (`team-status`, `team-schedule`) get this long.
pub const LOCAL_TIMEOUT: Duration = Duration::from_secs(10);
/// Commands that reach GitHub (`gh`, `team-status --scope-json`) get this long.
pub const GITHUB_TIMEOUT: Duration = Duration::from_secs(30);

/// Why a command produced no output.
#[derive(Debug)]
pub enum RunError {
    NotFound {
        program: String,
    },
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
        stdout: String,
        stderr: String,
    },
    Output {
        program: String,
        error: String,
    },
    Cleanup {
        program: String,
        cause: String,
        error: String,
    },
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { program } if program.starts_with("team-") => write!(
                f,
                "{program} is not on PATH, so the do-no-work team is not installed on this machine"
            ),
            Self::NotFound { program } => write!(f, "{program} is not on PATH"),
            Self::Spawn { program, error } => write!(f, "{program} could not start: {error}"),
            Self::Timeout { program, secs } => write!(f, "{program} timed out after {secs}s"),
            Self::Exit {
                program,
                code,
                stderr,
                ..
            } => {
                let code = code.map_or("by signal".to_string(), |c| c.to_string());
                write!(f, "{program} exited {code}: {stderr}")
            }
            Self::Cleanup {
                program,
                cause,
                error,
            } => write!(f, "{program} {cause}; stopping it failed: {error}"),
            Self::Output { program, error } => write!(f, "{program} output unreadable: {error}"),
        }
    }
}

impl std::error::Error for RunError {}

/// Runs external commands under one deadline. Never writes to their stdin.
///
/// On unix each command leads its own process group; past the deadline the group gets
/// SIGTERM, a short grace, then SIGKILL, so the command's traps run and no child outlives it.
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
    pub fn with_path_prefix(mut self, dir: &Path) -> Result<Self, std::env::JoinPathsError> {
        let mut dirs = vec![dir.to_path_buf()];
        dirs.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        self.path = Some(std::env::join_paths(dirs)?);
        Ok(self)
    }

    /// Looks commands up in `dir` only.
    pub fn with_only_path(mut self, dir: &Path) -> Result<Self, std::env::JoinPathsError> {
        self.path = Some(std::env::join_paths([dir])?);
        Ok(self)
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
        let mut child = self.spawn(program, args)?;
        let call = Call {
            program,
            timeout,
            deadline: Instant::now() + timeout,
        };
        let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
        let mut exited = false;
        match call.finish(&mut child, &out, &err, &mut exited) {
            Ok(output) => output,
            Err(cause) => Err(call.stop(&mut child, exited, cause)),
        }
    }

    /// Starts `program` directly, never through a shell, in `cwd` and its own process group, with a
    /// piped stdin, stdout and stderr. On Linux it gets SIGKILL when the thread that called this ends,
    /// so call it from a thread that lives as long as the child.
    pub fn spawn_session(
        &self,
        program: &str,
        args: &[&str],
        cwd: &Path,
    ) -> Result<Child, RunError> {
        let mut command = Command::new(program);
        command
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(path) = &self.path {
            command.env("PATH", path);
        }
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        #[cfg(target_os = "linux")]
        unsafe {
            let parent = libc::getpid();
            std::os::unix::process::CommandExt::pre_exec(&mut command, move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                    return Err(io::Error::last_os_error());
                }
                if libc::getppid() != parent {
                    return Err(io::Error::from_raw_os_error(libc::ESRCH));
                }
                Ok(())
            });
        }
        command.spawn().map_err(|e| spawn_error(program, &e))
    }

    fn spawn(&self, program: &str, args: &[&str]) -> Result<Child, RunError> {
        let mut command = Command::new(program);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(path) = &self.path {
            command.env("PATH", path);
        }
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        command.spawn().map_err(|e| spawn_error(program, &e))
    }
}

fn spawn_error(program: &str, error: &io::Error) -> RunError {
    let program = program.to_string();
    match error.kind() {
        io::ErrorKind::NotFound => RunError::NotFound { program },
        _ => RunError::Spawn {
            program,
            error: error.to_string(),
        },
    }
}

struct Call<'a> {
    program: &'a str,
    timeout: Duration,
    deadline: Instant,
}

impl Call<'_> {
    fn output_error(&self, error: String) -> RunError {
        RunError::Output {
            program: self.program.to_string(),
            error,
        }
    }

    fn timed_out(&self) -> RunError {
        RunError::Timeout {
            program: self.program.to_string(),
            secs: self.timeout.as_secs_f64(),
        }
    }

    fn finish(
        &self,
        child: &mut Child,
        out: &Drain,
        err: &Drain,
        exited: &mut bool,
    ) -> Result<Result<String, RunError>, RunError> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        let status = child
            .wait_timeout(left)
            .map_err(|e| self.output_error(format!("wait failed: {e}")))?
            .ok_or_else(|| self.timed_out())?;
        *exited = true;
        let stdout = self.read(out)?;
        let stderr = self.read(err)?;
        Ok(self.result(status, stdout, stderr))
    }

    fn read(&self, drain: &Drain) -> Result<Vec<u8>, RunError> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        match drain.recv_timeout(left) {
            Ok(read) => read.map_err(|e| self.output_error(e.to_string())),
            Err(RecvTimeoutError::Timeout) => Err(self.timed_out()),
            Err(RecvTimeoutError::Disconnected) => {
                Err(self.output_error("reader thread panicked".into()))
            }
        }
    }

    fn result(
        &self,
        status: ExitStatus,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
    ) -> Result<String, RunError> {
        if status.success() {
            return String::from_utf8(stdout).map_err(|e| self.output_error(e.to_string()));
        }
        Err(RunError::Exit {
            program: self.program.to_string(),
            code: status.code(),
            stdout: String::from_utf8_lossy(&stdout).into_owned(),
            stderr: String::from_utf8_lossy(&stderr).trim().to_string(),
        })
    }

    fn stop(&self, child: &mut Child, exited: bool, cause: RunError) -> RunError {
        match terminate(child, exited) {
            Ok(()) => cause,
            Err(e) => RunError::Cleanup {
                program: self.program.to_string(),
                cause: cause.to_string(),
                error: e.to_string(),
            },
        }
    }
}

type Drain = Receiver<io::Result<Vec<u8>>>;

fn drain<R: Read + Send + 'static>(stream: Option<R>) -> Drain {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = Vec::new();
        let read = match stream {
            Some(mut stream) => stream.read_to_end(&mut buf).map(|_| buf),
            None => Ok(buf),
        };
        let _ = tx.send(read);
    });
    rx
}

#[cfg(unix)]
const GRACE: Duration = Duration::from_secs(2);

#[cfg(unix)]
fn signal_group(leader: u32, signal: i32) -> io::Result<()> {
    let pgid = i32::try_from(leader).map_err(io::Error::other)?;
    if unsafe { libc::kill(-pgid, signal) } == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    match error.raw_os_error() {
        Some(libc::ESRCH) => Ok(()),
        // XNU answers EPERM, not ESRCH, for a group whose members are all zombies: https://github.com/apple-oss-distributions/xnu/blob/main/bsd/kern/kern_sig.c (killpg1)
        Some(libc::EPERM) if cfg!(target_vendor = "apple") => Ok(()),
        _ => Err(error),
    }
}

/// Ends `child` and everything in its process group: SIGTERM, a 2 s grace, then SIGKILL. With
/// `exited` set the child is already reaped and only its group's stragglers get SIGKILL.
#[cfg(unix)]
pub fn terminate(child: &mut Child, exited: bool) -> io::Result<()> {
    let mut reaped = exited;
    if !exited {
        signal_group(child.id(), libc::SIGTERM)?;
        reaped = child.wait_timeout(GRACE)?.is_some();
    }
    signal_group(child.id(), libc::SIGKILL)?;
    if !reaped {
        child.wait()?;
    }
    Ok(())
}

/// Ends `child`; this platform has no process groups.
#[cfg(not(unix))]
pub fn terminate(child: &mut Child, exited: bool) -> io::Result<()> {
    if exited {
        return Ok(());
    }
    child.kill()?;
    child.wait().map(|_| ())
}
