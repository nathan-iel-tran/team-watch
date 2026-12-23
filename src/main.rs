use std::process::ExitCode;

use clap::Parser;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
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

fn now() -> Result<Zoned, String> {
    match std::env::var("TEAM_WATCH_NOW") {
        Ok(text) => {
            let at: Timestamp = text
                .parse()
                .map_err(|e| format!("TEAM_WATCH_NOW {text:?}: {e}"))?;
            Ok(at.to_zoned(TimeZone::system()))
        }
        Err(std::env::VarError::NotPresent) => Ok(Zoned::now()),
        Err(e) => Err(format!("TEAM_WATCH_NOW: {e}")),
    }
}

fn once() -> Result<bool, String> {
    let now = now()?;
    let clock = Clock::new(&now).map_err(|e| format!("clock: {e}"))?;
    let sources = collect_once(&Runner::new(), &Dirs::from_env(), now.timestamp());
    let model = model::build(&sources, &clock);
    let json = serde_json::to_string_pretty(&model).map_err(|e| format!("model: {e}"))?;
    println!("{json}");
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
