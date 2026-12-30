use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use clap::Parser;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use team_watch::chat::{self, Chat};
use team_watch::collect::{collect_once, Collector};
use team_watch::launch;
use team_watch::live::{finish_run, Collectors, Now, Shared};
use team_watch::model::{self, Clock};
use team_watch::page;
use team_watch::runner::Runner;
use team_watch::server::{self, Config, Server};
use team_watch::sources::Dirs;
use team_watch::sprites::Sheet;

const LOCAL_EVERY: &str = "TEAM_WATCH_LOCAL_EVERY_MS";

/// Live local web view of the do-no-work team.
#[derive(Parser)]
#[command(version = concat!(env!("CARGO_PKG_VERSION"), " (", env!("TEAM_WATCH_BUILD"), ")"))]
struct Cli {
    /// Run every collector once, print the model as JSON, exit 0, or 1 when a source failed.
    #[arg(long, conflicts_with = "snapshot")]
    once: bool,
    /// Run every collector once, write one self-contained HTML page to FILE, exit 0, or 1 when a source failed.
    #[arg(long, value_name = "FILE")]
    snapshot: Option<PathBuf>,
    /// Port to serve on, at 127.0.0.1.
    #[arg(long, default_value_t = server::DEFAULT_PORT)]
    port: u16,
    /// Do not open a browser; the URL is still printed.
    #[arg(long)]
    no_open: bool,
    /// Turn on the chat routes, which will run the Claude Code CLI. Unix only.
    #[arg(long, conflicts_with_all = ["once", "snapshot"])]
    chat: bool,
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

fn collected_model() -> Result<(model::Model, Sheet), String> {
    let zone = TimeZone::try_system().map_err(|e| format!("host time zone: {e}"))?;
    let sources = collect_once(&Runner::new(), &Dirs::from_env(), instant()?);
    let now = instant()?.to_zoned(zone);
    let clock = Clock::new(&now).map_err(|e| format!("clock: {e}"))?;
    Ok((model::build(&sources, &clock), sources.sprites))
}

fn once() -> Result<bool, String> {
    let (model, _) = collected_model()?;
    let json = serde_json::to_string_pretty(&model).map_err(|e| format!("model: {e}"))?;
    writeln!(std::io::stdout().lock(), "{json}").map_err(|e| format!("stdout: {e}"))?;
    Ok(model.sources_ok())
}

fn snapshot(file: &Path) -> Result<bool, String> {
    let (mut model, sheet) = collected_model()?;
    model.sprites.sheet = sheet.data_uri();
    if let Some(fallback) = &mut model.sprites.fallback {
        fallback.sheet = Sheet::default_sheet().data_uri();
    }
    if let Some(reason) = &sheet.error {
        eprintln!("team-watch: sprites: {reason}");
    }
    let json = serde_json::to_string(&model).map_err(|e| format!("model: {e}"))?;
    let html = page::snapshot(&json)?;
    std::fs::write(file, html).map_err(|e| format!("{}: {e}", file.display()))?;
    for line in model.failed_sources() {
        eprintln!("team-watch: source failed, {line}");
    }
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

fn local_every() -> Result<Duration, String> {
    match std::env::var(LOCAL_EVERY) {
        Ok(text) => match text.parse::<u64>() {
            Ok(ms) if ms > 0 => Ok(Duration::from_millis(ms)),
            _ => Err(format!(
                "{LOCAL_EVERY} {text:?}: want a whole number of milliseconds above 0"
            )),
        },
        Err(std::env::VarError::NotPresent) => Ok(Collector::Local.every()),
        Err(e) => Err(format!("{LOCAL_EVERY}: {e}")),
    }
}

fn open_browser(opener: &launch::Opener) {
    match launch::open(opener) {
        Ok(child) => {
            let program = opener.program.clone();
            thread::spawn(move || {
                if let Some(failure) = launch::finish(&program, child) {
                    eprintln!("team-watch: {failure}");
                }
            });
        }
        Err(e) => eprintln!("team-watch: could not open a browser: {e}"),
    }
}

fn chat_launch() -> Result<(Chat, Duration), String> {
    if cfg!(not(unix)) {
        return Err("--chat is not supported on this platform yet".to_string());
    }
    chat::find_on_path("claude", std::env::var_os("PATH"))?;
    let timeout = chat::turn_timeout(|name| std::env::var_os(name))?;
    let dirs = Dirs::from_env().map_err(|e| e.to_string());
    let chat = Chat::launch(
        |name| std::env::var_os(name),
        dirs.as_ref()
            .map(|dirs| dirs.config.as_path())
            .map_err(Clone::clone),
    )?;
    Ok((chat, timeout))
}

fn serve(cli: &Cli, chat: Option<(Chat, Duration)>) -> Result<bool, String> {
    let local_every = local_every()?;
    let listener = server::bind(cli.port)?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("listener address: {e}"))?
        .port();
    let zone = TimeZone::try_system().map_err(|e| format!("host time zone: {e}"))?;
    let now = clock_source()?;
    let shared = Shared::new();
    let collectors = Collectors::start(
        &shared,
        Runner::new(),
        Dirs::from_env(),
        now.clone(),
        local_every,
    );
    let mut config = Config::new(now, zone);
    let root_line = chat
        .as_ref()
        .map(|(chat, _)| format!("chat on, root {}", chat.root.display()));
    let link = chat.as_ref().map(|(chat, _)| chat.link().to_string());
    if let Some((chat, timeout)) = chat {
        config.chat = Some(chat);
        config.turn_timeout = timeout;
    }
    let server = Server::start(listener, &shared, config)?;
    let mut plan = launch::plan(|name| std::env::var(name).ok(), port, cli.no_open);
    let link_line = link.map(|link| {
        let chat = plan.chat_link(&link);
        if let Some(failure) = &chat.failure {
            eprintln!(
                "team-watch: no browser opened, the chat link stays on the terminal: {failure}"
            );
        }
        chat.line
    });
    #[cfg(unix)]
    if let Some(dir) = plan.page_dir() {
        launch::remove_at_exit(dir)
            .map_err(|e| format!("removing the opener page at exit: {e}"))?;
    }
    #[cfg(unix)]
    if root_line.is_some() {
        team_watch::turns::exit_on_signal(server.turns())
            .map_err(|e| format!("installing the signal handler: {e}"))?;
    }
    let mut stdout = std::io::stdout().lock();
    for line in plan
        .lines
        .iter()
        .chain(root_line.as_ref())
        .chain(link_line.as_ref())
    {
        writeln!(stdout, "{line}").map_err(|e| format!("stdout: {e}"))?;
    }
    drop(stdout);
    if let Some(opener) = &plan.open {
        open_browser(opener);
    }
    let served = server.wait();
    shared.stop();
    server.stop();
    Ok(finish_run(served, collectors, |failure| {
        eprintln!("team-watch: {failure}");
    }))
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let one_shot = match &cli.snapshot {
        Some(file) => Some(snapshot(file)),
        None if cli.once => Some(once()),
        None => None,
    };
    if let Some(result) = one_shot {
        return match result {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(e) => {
                eprintln!("team-watch: {e}");
                ExitCode::from(2)
            }
        };
    }
    let chat = if cli.chat {
        match chat_launch() {
            Ok(chat) => Some(chat),
            Err(e) => {
                eprintln!("team-watch: {e}");
                return ExitCode::from(2);
            }
        }
    } else {
        None
    };
    match serve(&cli, chat) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("team-watch: {e}");
            ExitCode::FAILURE
        }
    }
}
