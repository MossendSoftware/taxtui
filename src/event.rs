use std::time::Duration;

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};

use crate::app::{App, Tab};

/// Poll for keyboard events and update app state.
pub fn handle_events(app: &mut App) -> Result<()> {
    if event::poll(Duration::from_millis(250))? {
        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                match key.code {
                    KeyCode::Char('q') => app.quit(),
                    KeyCode::Tab | KeyCode::Right => app.next_tab(),
                    KeyCode::BackTab | KeyCode::Left => app.prev_tab(),
                    // Scrolling in scrollable tabs
                    KeyCode::Down | KeyCode::Char('j') => match app.active_tab {
                        Tab::Expenses => {
                            app.expense_scroll = app.expense_scroll.saturating_add(1);
                        }
                        Tab::Vat => {
                            app.vat_scroll = app.vat_scroll.saturating_add(1);
                        }
                        _ => {}
                    },
                    KeyCode::Up | KeyCode::Char('k') => match app.active_tab {
                        Tab::Expenses => {
                            app.expense_scroll = app.expense_scroll.saturating_sub(1);
                        }
                        Tab::Vat => {
                            app.vat_scroll = app.vat_scroll.saturating_sub(1);
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
        }
    }
    Ok(())
}
