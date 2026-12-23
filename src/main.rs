use std::io::Write;
use std::process::ExitCode;

use clap::Parser;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use team_watch::collect::collect_once;
use team_watch::model::{self, Clock};
use team_watch::runner::Runner;
use team_watch::sources::Dirs;

/// Live local web view of the do-no-work team.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Run every collector once, print the model as JSON, exit 0, or 1 when a source failed.
    #[arg(long)]
    once: bool,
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

fn main() -> ExitCode {
    let cli = Cli::parse();
    if !cli.once {
        eprintln!("team-watch: the server is not built yet; use --once");
        return ExitCode::from(2);
    }
    match once() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("team-watch: {e}");
            ExitCode::from(2)
        }
    }
}
