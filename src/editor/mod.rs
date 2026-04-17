pub mod app;
pub mod event;
pub mod ui;

use std::path::PathBuf;

use anyhow::{Context, Result};
use crossterm::{
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};

use crate::data::config::Config;
use crate::data::forecast::Forecast;

pub fn run(config_path: PathBuf, forecast_path: PathBuf) -> Result<()> {
    let config = Config::load(&config_path)
        .with_context(|| format!("could not load config from {}", config_path.display()))?;
    let forecast = Forecast::load(&forecast_path)
        .with_context(|| format!("could not load forecast from {}", forecast_path.display()))?;

    let mut editor = app::EditorApp::new(config, forecast, config_path, forecast_path);

    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    while editor.running {
        terminal.draw(|frame| ui::draw(frame, &editor))?;
        event::handle_events(&mut editor)?;
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    Ok(())
}
