mod app;
mod data;
mod editor;
mod event;
mod ui;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use crossterm::{
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};

use app::App;
use data::Ledger;
use data::config::Config;
use data::forecast::Forecast;

#[derive(Parser)]
#[command(name = "taxtui", about = "UK limited company tax dashboard")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Launch the TUI dashboard
    Run {
        /// Path to ledger CSV (default: ~/.local/share/taxtui/ledger.csv)
        csv: Option<PathBuf>,
    },
    /// Copy a CSV file to ~/.local/share/taxtui/ledger.csv, making it the default ledger
    Add {
        /// Path to the source CSV file
        ledger: PathBuf,
    },
    /// Open the config and forecast editor
    Config {
        /// Override the data directory (default: ~/.local/share/taxtui)
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
}

fn app_data_dir() -> PathBuf {
    let base = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").expect("HOME not set");
            PathBuf::from(home).join(".local/share")
        });
    base.join("taxtui")
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Add { ledger }) => {
            let data_dir = app_data_dir();
            std::fs::create_dir_all(&data_dir)
                .with_context(|| format!("could not create {}", data_dir.display()))?;
            let dest = data_dir.join("ledger.csv");
            std::fs::copy(&ledger, &dest)
                .with_context(|| format!("could not copy {} to {}", ledger.display(), dest.display()))?;
            println!("Ledger set to {}", dest.display());
            return Ok(());
        }
        Some(Commands::Config { data_dir }) => {
            let dir = data_dir.unwrap_or_else(app_data_dir);
            editor::run(dir.join("config.toml"), dir.join("forecast.toml"))
        }
        cmd => {
            let path = match cmd {
                Some(Commands::Run { csv: Some(p) }) => p,
                _ => app_data_dir().join("ledger.csv"),
            };
            run_tui(path)
        }
    }
}

fn run_tui(path: PathBuf) -> Result<()> {

    let data_dir = path.parent().unwrap_or(Path::new("."));

    // Load config from config.toml in the same directory as the ledger.
    // Missing file is fine — defaults are used.
    let config_path = data_dir.join("config.toml");
    let config = Config::load(&config_path)
        .with_context(|| format!("could not load config from {}", config_path.display()))?;

    let ledger = Ledger::from_csv(&path, config)
        .with_context(|| format!("could not load ledger from {}", path.display()))?;

    // Load forecast from data/forecast.toml (optional — missing file is fine)
    let forecast_path = data_dir.join("forecast.toml");
    let forecast = Forecast::load(&forecast_path)
        .with_context(|| format!("could not load forecast from {}", forecast_path.display()))?;

    let mut app = App::new(ledger, forecast);

    // Set up terminal
    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Main loop
    while app.running {
        terminal.draw(|frame| ui::draw(frame, &app))?;
        event::handle_events(&mut app)?;
    }

    // Restore terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    Ok(())
}
