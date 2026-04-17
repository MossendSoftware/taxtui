use std::time::Duration;

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};

use crate::editor::app::{ADJ_LABELS, CONFIG_LABELS, AdjFormData, EditorApp, EditorTab, Mode};

pub fn handle_events(app: &mut EditorApp) -> Result<()> {
    if !event::poll(Duration::from_millis(250))? {
        return Ok(());
    }
    let Event::Key(key) = event::read()? else {
        return Ok(());
    };
    if key.kind != KeyEventKind::Press {
        return Ok(());
    }

    match app.mode {
        Mode::Normal => handle_normal(app, key.code),
        Mode::EditingConfigField => handle_editing_config(app, key.code),
        Mode::AdjForm => handle_adj_form(app, key.code),
    }

    Ok(())
}

fn handle_normal(app: &mut EditorApp, code: KeyCode) {
    // Tab switching works from either tab
    match code {
        KeyCode::Tab | KeyCode::Right => {
            app.tab = app.tab.next();
            app.status = None;
            return;
        }
        KeyCode::BackTab | KeyCode::Left => {
            app.tab = app.tab.next(); // only 2 tabs, next == prev
            app.status = None;
            return;
        }
        KeyCode::Char('q') => {
            app.running = false;
            return;
        }
        _ => {}
    }

    match app.tab {
        EditorTab::Config => match code {
            KeyCode::Down | KeyCode::Char('j') => {
                if app.config_field_idx < CONFIG_LABELS.len() - 1 {
                    app.config_field_idx += 1;
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if app.config_field_idx > 0 {
                    app.config_field_idx -= 1;
                }
            }
            KeyCode::Enter | KeyCode::Char('e') => {
                app.begin_edit_config_field();
            }
            KeyCode::Char('s') => {
                app.save_config();
            }
            _ => {}
        },

        EditorTab::Forecast => match code {
            KeyCode::Down | KeyCode::Char('j') => {
                let max = app.forecast.adjustments.len().saturating_sub(1);
                if app.forecast_row_idx < max {
                    app.forecast_row_idx += 1;
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if app.forecast_row_idx > 0 {
                    app.forecast_row_idx -= 1;
                }
            }
            KeyCode::Char('a') => {
                app.adj_form = Some(AdjFormData::new());
                app.mode = Mode::AdjForm;
                app.status = None;
            }
            KeyCode::Enter | KeyCode::Char('e') => {
                if !app.forecast.adjustments.is_empty() {
                    let idx = app.forecast_row_idx;
                    let adj = &app.forecast.adjustments[idx];
                    app.adj_form = Some(AdjFormData::from_adj(adj, idx));
                    app.mode = Mode::AdjForm;
                    app.status = None;
                }
            }
            KeyCode::Char('d') => {
                if !app.forecast.adjustments.is_empty() {
                    app.forecast.adjustments.remove(app.forecast_row_idx);
                    let len = app.forecast.adjustments.len();
                    if app.forecast_row_idx >= len && len > 0 {
                        app.forecast_row_idx = len - 1;
                    }
                    app.status = Some(("Adjustment deleted — press s to save.".to_string(), false));
                }
            }
            KeyCode::Char('s') => {
                app.save_forecast();
            }
            _ => {}
        },
    }
}

fn handle_editing_config(app: &mut EditorApp, code: KeyCode) {
    match code {
        KeyCode::Esc => {
            app.mode = Mode::Normal;
            app.input_buffer.clear();
        }
        KeyCode::Enter => {
            app.commit_config_field();
        }
        KeyCode::Backspace => {
            app.input_buffer.pop();
        }
        KeyCode::Char(c) => {
            app.input_buffer.push(c);
        }
        _ => {}
    }
}

fn handle_adj_form(app: &mut EditorApp, code: KeyCode) {
    if app.adj_form.is_none() {
        app.mode = Mode::Normal;
        return;
    }

    match code {
        KeyCode::Esc => {
            app.adj_form = None;
            app.mode = Mode::Normal;
        }
        KeyCode::Enter => {
            let adj = app.adj_form.as_ref().and_then(|f| f.to_adjustment());
            let source_idx = app.adj_form.as_ref().and_then(|f| f.source_idx);
            match adj {
                Some(adj) => {
                    match source_idx {
                        Some(idx) => app.forecast.adjustments[idx] = adj,
                        None => app.forecast.adjustments.push(adj),
                    }
                    app.adj_form = None;
                    app.mode = Mode::Normal;
                    app.status = Some(("Adjustment saved — press s to write to disk.".to_string(), false));
                }
                None => {
                    app.status = Some(("Invalid input — check Amount is a valid number.".to_string(), true));
                }
            }
        }
        KeyCode::Tab | KeyCode::Down => {
            if let Some(f) = &mut app.adj_form {
                f.active_field = (f.active_field + 1) % ADJ_LABELS.len();
            }
        }
        KeyCode::BackTab | KeyCode::Up => {
            if let Some(f) = &mut app.adj_form {
                if f.active_field > 0 {
                    f.active_field -= 1;
                } else {
                    f.active_field = ADJ_LABELS.len() - 1;
                }
            }
        }
        KeyCode::Backspace => {
            if let Some(f) = &mut app.adj_form {
                f.fields[f.active_field].pop();
            }
        }
        KeyCode::Char(c) => {
            if let Some(f) = &mut app.adj_form {
                f.fields[f.active_field].push(c);
            }
        }
        _ => {}
    }
}
