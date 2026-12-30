use std::io;
use std::net::IpAddr;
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
}

impl Plan {
    /// Makes the opener, if any, open the one-use chat link and returns the line that prints it.
    pub fn chat_link(&mut self, link: &str) -> String {
        let linked = format!("{}/?chat={link}", self.url);
        if let Some(arg) = self.open.as_mut().and_then(|opener| opener.args.last_mut()) {
            arg.clone_from(&linked);
        }
        format!("chat link (works once): {linked}")
    }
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
    Plan { lines, open, url }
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
