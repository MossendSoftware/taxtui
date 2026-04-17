use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Clear, Paragraph, Row, Table, Tabs},
};

use crate::editor::app::{
    ADJ_HINTS, ADJ_LABELS, CONFIG_HINTS, CONFIG_LABELS, AdjFormData, EditorApp, EditorTab, Mode,
};

pub fn draw(frame: &mut Frame, app: &EditorApp) {
    let area = frame.area();

    let outer = Block::default()
        .title(" Tax TUI — Config Editor ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(inner);

    draw_tabs(frame, layout[0], app);

    match app.tab {
        EditorTab::Config => draw_config_tab(frame, layout[1], app),
        EditorTab::Forecast => draw_forecast_tab(frame, layout[1], app),
    }

    draw_status(frame, layout[2], app);

    if app.mode == Mode::AdjForm {
        if let Some(form) = &app.adj_form {
            draw_adj_form_popup(frame, area, form, app);
        }
    }
}

fn draw_tabs(frame: &mut Frame, area: Rect, app: &EditorApp) {
    let titles: Vec<Line> = EditorTab::ALL.iter().map(|t| Line::from(t.title())).collect();
    let idx = EditorTab::ALL.iter().position(|t| *t == app.tab).unwrap_or(0);

    let tabs = Tabs::new(titles)
        .select(idx)
        .style(Style::default().fg(Color::DarkGray))
        .highlight_style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD))
        .divider("│");

    let hint_spans: Vec<Span> = match app.tab {
        EditorTab::Config => vec![
            Span::styled("↑↓", Style::default().fg(Color::Yellow)),
            Span::raw(" navigate  "),
            Span::styled("Enter", Style::default().fg(Color::Yellow)),
            Span::raw(" edit  "),
            Span::styled("s", Style::default().fg(Color::Yellow)),
            Span::raw(" save  "),
            Span::styled("Tab", Style::default().fg(Color::Yellow)),
            Span::raw(" switch  "),
            Span::styled("q", Style::default().fg(Color::Yellow)),
            Span::raw(" quit"),
        ],
        EditorTab::Forecast => vec![
            Span::styled("↑↓", Style::default().fg(Color::Yellow)),
            Span::raw(" navigate  "),
            Span::styled("a", Style::default().fg(Color::Yellow)),
            Span::raw(" add  "),
            Span::styled("e", Style::default().fg(Color::Yellow)),
            Span::raw(" edit  "),
            Span::styled("d", Style::default().fg(Color::Yellow)),
            Span::raw(" delete  "),
            Span::styled("s", Style::default().fg(Color::Yellow)),
            Span::raw(" save  "),
            Span::styled("q", Style::default().fg(Color::Yellow)),
            Span::raw(" quit"),
        ],
    };

    let hint = Paragraph::new(Line::from(hint_spans)).alignment(Alignment::Right);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(area);

    frame.render_widget(tabs, cols[0]);
    frame.render_widget(hint, cols[1]);
}

fn draw_status(frame: &mut Frame, area: Rect, app: &EditorApp) {
    let (text, color) = match &app.status {
        Some((msg, true)) => (msg.as_str(), Color::Red),
        Some((msg, false)) => (msg.as_str(), Color::Green),
        None => ("", Color::DarkGray),
    };
    frame.render_widget(Paragraph::new(text).style(Style::default().fg(color)), area);
}

// ── Config tab ──

fn draw_config_tab(frame: &mut Frame, area: Rect, app: &EditorApp) {
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(3)])
        .split(area);

    let header = Row::new(vec![Cell::from("Field"), Cell::from("Value")])
        .style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD))
        .bottom_margin(1);

    let rows: Vec<Row> = CONFIG_LABELS
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let value = app.config_field_value(i);
            let is_selected = i == app.config_field_idx;
            let style = if is_selected {
                Style::default().fg(Color::Black).bg(Color::White)
            } else {
                Style::default()
            };
            Row::new(vec![
                Cell::from(*label).style(style),
                Cell::from(value).style(style),
            ])
        })
        .collect();

    let table = Table::new(rows, [Constraint::Percentage(30), Constraint::Percentage(70)])
        .header(header)
        .block(
            Block::default()
                .title(" Configuration ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray)),
        );

    frame.render_widget(table, layout[0]);

    if app.mode == Mode::EditingConfigField {
        let label = CONFIG_LABELS[app.config_field_idx];
        let hint = CONFIG_HINTS[app.config_field_idx];
        let display = format!("{}_", app.input_buffer);
        let input = Paragraph::new(display)
            .style(Style::default().fg(Color::White))
            .block(
                Block::default()
                    .title(format!(" {label} ({hint}) — Enter confirm · Esc cancel "))
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Yellow)),
            );
        frame.render_widget(input, layout[1]);
    } else {
        let hint = CONFIG_HINTS[app.config_field_idx];
        let p = Paragraph::new(format!("  {hint}"))
            .style(Style::default().fg(Color::DarkGray));
        frame.render_widget(p, layout[1]);
    }
}

// ── Forecast tab ──

fn draw_forecast_tab(frame: &mut Frame, area: Rect, app: &EditorApp) {
    let adjustments = &app.forecast.adjustments;
    let total = adjustments.len();

    let header = Row::new(vec![
        Cell::from("Description"),
        Cell::from("Type"),
        Cell::from("Amount"),
        Cell::from("Inc. VAT"),
        Cell::from("Quarter End"),
        Cell::from("Tax Year"),
    ])
    .style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD))
    .bottom_margin(1);

    let rows: Vec<Row> = adjustments
        .iter()
        .enumerate()
        .map(|(i, adj)| {
            let is_selected = i == app.forecast_row_idx;
            let type_color = if adj.is_revenue() { Color::Green } else { Color::Red };
            let vat_str = if adj.includes_vat { "yes" } else { "no" };

            if is_selected {
                let sel = Style::default().fg(Color::Black).bg(Color::White);
                Row::new(vec![
                    Cell::from(adj.description.clone()).style(sel),
                    Cell::from(adj.kind.clone()).style(sel),
                    Cell::from(adj.amount.to_string()).style(sel),
                    Cell::from(vat_str).style(sel),
                    Cell::from(adj.quarter_end.clone()).style(sel),
                    Cell::from(adj.tax_year.clone()).style(sel),
                ])
            } else {
                Row::new(vec![
                    Cell::from(adj.description.clone()),
                    Cell::from(adj.kind.clone()).style(Style::default().fg(type_color)),
                    Cell::from(adj.amount.to_string()),
                    Cell::from(vat_str),
                    Cell::from(adj.quarter_end.clone()),
                    Cell::from(adj.tax_year.clone()),
                ])
            }
        })
        .collect();

    let title = format!(" Forecast Adjustments ({total}) ");
    let table = Table::new(
        rows,
        [
            Constraint::Percentage(30),
            Constraint::Percentage(10),
            Constraint::Percentage(13),
            Constraint::Percentage(9),
            Constraint::Percentage(18),
            Constraint::Percentage(20),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .title(title)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray)),
    );

    frame.render_widget(table, area);
}

// ── Adjustment form popup ──

fn draw_adj_form_popup(frame: &mut Frame, area: Rect, form: &AdjFormData, app: &EditorApp) {
    let popup_width = 64u16;
    let popup_height = (ADJ_LABELS.len() as u16 * 3) + 5;
    let popup_area = centered_rect(popup_width, popup_height, area);

    frame.render_widget(Clear, popup_area);

    let title = if form.source_idx.is_some() {
        " Edit Adjustment "
    } else {
        " Add Adjustment "
    };

    let outer = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));
    let inner = outer.inner(popup_area);
    frame.render_widget(outer, popup_area);

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    let form_area = layout[0];
    let hint_area = layout[1];

    let field_constraints: Vec<Constraint> =
        ADJ_LABELS.iter().map(|_| Constraint::Length(3)).collect();

    let field_areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints(field_constraints)
        .split(form_area);

    for (i, label) in ADJ_LABELS.iter().enumerate() {
        if i >= field_areas.len() {
            break;
        }
        let is_active = i == form.active_field;
        let value = &form.fields[i];
        let display = if is_active {
            format!("{}_", value)
        } else {
            value.clone()
        };
        let border_color = if is_active { Color::Yellow } else { Color::DarkGray };
        let title_str = if is_active {
            format!(" {} — {} ", label, ADJ_HINTS[i])
        } else {
            format!(" {} ", label)
        };
        let field_widget = Paragraph::new(display)
            .style(Style::default().fg(if is_active { Color::White } else { Color::Gray }))
            .block(
                Block::default()
                    .title(title_str)
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(border_color)),
            );
        frame.render_widget(field_widget, field_areas[i]);
    }

    // Error or hint at bottom
    let bottom_content = if let Some((msg, true)) = &app.status {
        Line::from(Span::styled(msg.as_str(), Style::default().fg(Color::Red)))
    } else {
        Line::from(vec![
            Span::styled("Tab/↑↓", Style::default().fg(Color::Yellow)),
            Span::raw(" next field  "),
            Span::styled("Enter", Style::default().fg(Color::Yellow)),
            Span::raw(" confirm  "),
            Span::styled("Esc", Style::default().fg(Color::Yellow)),
            Span::raw(" cancel"),
        ])
    };
    frame.render_widget(Paragraph::new(bottom_content), hint_area);
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    Rect {
        x,
        y,
        width: width.min(area.width),
        height: height.min(area.height),
    }
}
