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
            args: vec![url],
        },
        None => platform_opener(&url),
    });
    Plan { lines, open }
}

/// Starts the opener without waiting for it; the caller reaps the child.
pub fn open(opener: &Opener) -> io::Result<Child> {
    Command::new(&opener.program)
        .args(&opener.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", opener.program)))
}
