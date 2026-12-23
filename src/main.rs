use std::io::Write;
use std::net::TcpListener;
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;

use clap::Parser;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use team_watch::collect::collect_once;
use team_watch::launch;
use team_watch::live::{Collectors, Now, Shared};
use team_watch::model::{self, Clock};
use team_watch::runner::Runner;
use team_watch::server::{Config, Server};
use team_watch::sources::Dirs;

/// Live local web view of the do-no-work team.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Run every collector once, print the model as JSON, exit 0, or 1 when a source failed.
    #[arg(long)]
    once: bool,
    /// Port to serve on, at 127.0.0.1.
    #[arg(long, default_value_t = 7341)]
    port: u16,
    /// Do not open a browser; the URL is still printed.
    #[arg(long)]
    no_open: bool,
}

fn instant() -> Result<Timestamp, String> {
    match std::env::var("TEAM_WATCH_NOW") {
        Ok(text) => text
            .parse()
            .map_err(|e| format!("TEAM_WATCH_NOW {text:?}: {e}")),
        Err(std::env::VarError::NotPresent) => Ok(Timestamp::now()),
        Err(e) => Err(format!("TEAM_WATCH_NOW: {e}")),
    }
}

fn once() -> Result<bool, String> {
    let zone = TimeZone::try_system().map_err(|e| format!("host time zone: {e}"))?;
    let sources = collect_once(&Runner::new(), &Dirs::from_env(), instant()?);
    let now = instant()?.to_zoned(zone);
    let clock = Clock::new(&now).map_err(|e| format!("clock: {e}"))?;
    let model = model::build(&sources, &clock);
    let json = serde_json::to_string_pretty(&model).map_err(|e| format!("model: {e}"))?;
    writeln!(std::io::stdout().lock(), "{json}").map_err(|e| format!("stdout: {e}"))?;
    Ok(model.sources_ok())
}

fn clock_source() -> Result<Now, String> {
    match std::env::var("TEAM_WATCH_NOW") {
        Ok(_) => {
            let fixed = instant()?;
            Ok(Arc::new(move || fixed))
        }
        Err(std::env::VarError::NotPresent) => Ok(Arc::new(Timestamp::now)),
        Err(e) => Err(format!("TEAM_WATCH_NOW: {e}")),
    }
}

fn bind(port: u16) -> Result<TcpListener, String> {
    TcpListener::bind(("127.0.0.1", port)).map_err(|e| match e.kind() {
        std::io::ErrorKind::AddrInUse => {
            format!("port {port} is in use; pick another with --port")
        }
        _ => format!("cannot listen on 127.0.0.1:{port}: {e}"),
    })
}

fn open_browser(opener: &launch::Opener) {
    match launch::open(opener) {
        Ok(mut child) => {
            thread::spawn(move || {
                if let Err(e) = child.wait() {
                    eprintln!("team-watch: browser opener: {e}");
                }
            });
        }
        Err(e) => eprintln!("team-watch: could not open a browser: {e}"),
    }
}

fn serve(cli: &Cli) -> Result<(), String> {
    let listener = bind(cli.port)?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("listener address: {e}"))?
        .port();
    let zone = TimeZone::try_system().map_err(|e| format!("host time zone: {e}"))?;
    let now = clock_source()?;
    let shared = Shared::new();
    let collectors = Collectors::start(&shared, Runner::new(), Dirs::from_env(), now.clone());
    let server = Server::start(listener, &shared, Config::new(now, zone))?;
    let plan = launch::plan(|name| std::env::var(name).ok(), port, cli.no_open);
    for line in &plan.lines {
        println!("{line}");
    }
    if let Some(opener) = &plan.open {
        open_browser(opener);
    }
    let served = server.wait();
    shared.stop();
    server.stop();
    collectors.join()?;
    served
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if cli.once {
        return match once() {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(e) => {
                eprintln!("team-watch: {e}");
                ExitCode::from(2)
            }
        };
    }
    match serve(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("team-watch: {e}");
            ExitCode::FAILURE
        }
    }
}
