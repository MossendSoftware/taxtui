use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table, Tabs},
};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;

use crate::app::{App, Tab};
use crate::data::{ExpenseKind, compute_corp_tax};

/// Format a Decimal as £X,XXX.XX with thousands separators.
fn gbp(d: Decimal) -> String {
    let rounded = d.round_dp(2);
    let is_negative = rounded < Decimal::ZERO;
    let abs_val = rounded.abs().to_f64().unwrap_or(0.0);

    let whole = abs_val as u64;
    let frac = ((abs_val - whole as f64) * 100.0).round() as u64;

    let whole_str = {
        let s = whole.to_string();
        let mut result = String::new();
        for (i, c) in s.chars().rev().enumerate() {
            if i > 0 && i % 3 == 0 {
                result.push(',');
            }
            result.push(c);
        }
        result.chars().rev().collect::<String>()
    };

    if is_negative {
        format!("-£{whole_str}.{frac:02}")
    } else {
        format!("£{whole_str}.{frac:02}")
    }
}

fn color_for_amount(amount: Decimal) -> Color {
    if amount >= Decimal::ZERO {
        Color::Green
    } else {
        Color::Red
    }
}

/// Render a row of cards from (title, value, color) tuples.
fn draw_card_row(frame: &mut Frame, area: Rect, cards: &[(&str, String, Color)]) {
    let constraints: Vec<Constraint> = cards
        .iter()
        .map(|_| Constraint::Ratio(1, cards.len() as u32))
        .collect();
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(area);

    for (i, (title, value, color)) in cards.iter().enumerate() {
        let card = Paragraph::new(Line::from(Span::styled(
            value.clone(),
            Style::default()
                .fg(*color)
                .add_modifier(Modifier::BOLD),
        )))
        .block(
            Block::default()
                .title(format!(" {title} "))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray)),
        );
        frame.render_widget(card, cols[i]);
    }
}

// ── Main draw ──

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();

    let title = {
        let name = app.ledger.config.business_name.trim();
        if name.is_empty() {
            " Tax TUI ".to_string()
        } else {
            format!(" Tax TUI — {name} ")
        }
    };
    let outer = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    // Tab bar + content
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([Constraint::Length(3), Constraint::Min(1)])
        .split(inner);

    draw_tabs(frame, layout[0], app);

    match app.active_tab {
        Tab::Dashboard => draw_dashboard(frame, layout[1], app),
        Tab::Expenses => draw_expenses(frame, layout[1], app),
        Tab::Vat => draw_vat_tab(frame, layout[1], app),
        Tab::Forecast => draw_forecast_tab(frame, layout[1], app),
    }
}

fn draw_tabs(frame: &mut Frame, area: Rect, app: &App) {
    let titles: Vec<Line> = Tab::ALL
        .iter()
        .map(|t| Line::from(t.title()))
        .collect();

    let idx = Tab::ALL.iter().position(|t| *t == app.active_tab).unwrap_or(0);

    let tabs = Tabs::new(titles)
        .select(idx)
        .style(Style::default().fg(Color::DarkGray))
        .highlight_style(
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )
        .divider("│");

    let hint = Paragraph::new(Line::from(vec![
        Span::styled("Tab", Style::default().fg(Color::Yellow)),
        Span::raw("/"),
        Span::styled("←→", Style::default().fg(Color::Yellow)),
        Span::raw(" switch  "),
        Span::styled("q", Style::default().fg(Color::Yellow)),
        Span::raw(" quit"),
    ]))
    .alignment(ratatui::layout::Alignment::Right);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    frame.render_widget(tabs, cols[0]);
    frame.render_widget(hint, cols[1]);
}

// ── Dashboard tab ──

fn draw_dashboard(frame: &mut Frame, area: Rect, app: &App) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5), // income
            Constraint::Length(5), // expenses
            Constraint::Length(5), // YTD P&L
            Constraint::Length(5), // forecast P&L
            Constraint::Min(0),   // spacer
        ])
        .split(area);

    draw_income_breakdown(frame, rows[0], app);
    draw_expense_breakdown(frame, rows[1], app);
    draw_pnl_ytd(frame, rows[2], app);
    draw_pnl_forecast(frame, rows[3], app);
}

fn draw_income_breakdown(frame: &mut Frame, area: Rect, app: &App) {
    let ledger = &app.ledger;
    let gross = ledger.client_income();
    let net = ledger.net_revenue();
    let director = ledger.director_loans();

    draw_card_row(frame, area, &[
        ("Gross Revenue (inc VAT)", gbp(gross), Color::Green),
        ("Net Revenue (ex VAT)", gbp(net), Color::Green),
        ("Director Loans In", gbp(director), Color::Yellow),
        ("Transactions", ledger.count().to_string(), Color::Cyan),
    ]);
}

fn draw_expense_breakdown(frame: &mut Frame, area: Rect, app: &App) {
    let ledger = &app.ledger;
    let wages = ledger.wages();
    let dividends = ledger.dividends();
    let loan_repay = ledger.director_loan_repayments();
    let business = ledger.business_expenses();

    draw_card_row(frame, area, &[
        ("Wages", gbp(wages), Color::Magenta),
        ("Dividends (post-tax)", gbp(dividends), Color::LightRed),
        ("Loan Repayments", gbp(loan_repay), Color::Yellow),
        ("Business Expenses", gbp(business), Color::Red),
    ]);
}

fn draw_pnl_ytd(frame: &mut Frame, area: Rect, app: &App) {
    let ledger = &app.ledger;
    let taxable = ledger.taxable_profit();
    let corp_tax = ledger.estimated_corp_tax();
    let post_tax = ledger.post_tax_profit();
    let dividends = ledger.dividends();
    let retained = post_tax - dividends;

    draw_card_row(frame, area, &[
        ("YTD Taxable Profit", gbp(taxable), color_for_amount(taxable)),
        ("YTD Corp Tax", gbp(corp_tax), Color::Red),
        ("YTD Post-Tax", gbp(post_tax), color_for_amount(post_tax)),
        ("YTD Retained", gbp(retained), color_for_amount(retained)),
    ]);
}

fn draw_pnl_forecast(frame: &mut Frame, area: Rect, app: &App) {
    let ledger = &app.ledger;
    let forecast = &app.forecast;
    let current_year = "2025-2026";

    let actual_net_rev = ledger.net_revenue();
    let actual_wages = ledger.wages();
    let actual_biz = ledger.business_expenses();

    // Forecast expenses at gross — we don't reclaim input VAT
    let fc_rev = forecast.revenue_net_for_year(current_year);
    let fc_exp = forecast.expenses_gross_for_year(current_year);

    let taxable = (actual_net_rev + fc_rev) - actual_wages - actual_biz - fc_exp;
    let corp_tax = compute_corp_tax(taxable);
    let post_tax = taxable - corp_tax;
    let dividends = ledger.dividends();
    let retained = post_tax - dividends;

    draw_card_row(frame, area, &[
        ("25-26 Taxable (w/ forecast)", gbp(taxable), color_for_amount(taxable)),
        ("25-26 Corp Tax", gbp(corp_tax), Color::Red),
        ("25-26 Post-Tax", gbp(post_tax), color_for_amount(post_tax)),
        ("25-26 Retained", gbp(retained), color_for_amount(retained)),
    ]);
}

// ── Expenses tab ──

fn kind_color(kind: &ExpenseKind) -> Color {
    match kind {
        ExpenseKind::Wages => Color::Magenta,
        ExpenseKind::Dividends => Color::LightRed,
        ExpenseKind::DirectorLoanRepayment => Color::Yellow,
        ExpenseKind::PotTransfer => Color::DarkGray,
        ExpenseKind::BusinessExpense => Color::Red,
    }
}

fn draw_expenses(frame: &mut Frame, area: Rect, app: &App) {
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5), // summary cards
            Constraint::Min(5),   // table
        ])
        .split(area);

    // Summary row
    let ledger = &app.ledger;
    let total = ledger.total_outgoings();
    let wages = ledger.wages();
    let dividends = ledger.dividends();
    let business = ledger.business_expenses();
    let loan_repay = ledger.director_loan_repayments();

    draw_card_row(frame, layout[0], &[
        ("Total Outgoings", gbp(total), Color::Red),
        ("Wages", gbp(wages), Color::Magenta),
        ("Dividends", gbp(dividends), Color::LightRed),
        ("Loan Repayments", gbp(loan_repay), Color::Yellow),
        ("Business Expenses", gbp(business), Color::Red),
    ]);

    // Expense table by payee
    let expenses = ledger.expenses_by_payee();
    let total_rows = expenses.len();

    let visible_height = layout[1].height.saturating_sub(4) as usize;
    let max_scroll = total_rows.saturating_sub(visible_height);
    let scroll = app.expense_scroll.min(max_scroll);

    let header = Row::new(vec![
        Cell::from("Payee"),
        Cell::from("Type"),
        Cell::from("Count"),
        Cell::from("Total"),
    ])
    .style(
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD),
    )
    .bottom_margin(1);

    let rows: Vec<Row> = expenses
        .iter()
        .skip(scroll)
        .map(|e| {
            let color = kind_color(&e.kind);
            Row::new(vec![
                Cell::from(e.name.clone()),
                Cell::from(e.kind.to_string()).style(Style::default().fg(color)),
                Cell::from(e.count.to_string()),
                Cell::from(gbp(e.total)).style(Style::default().fg(color)),
            ])
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Percentage(40),
            Constraint::Percentage(20),
            Constraint::Percentage(10),
            Constraint::Percentage(30),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .title(format!(
                " Expenses by Payee ({total_rows} payees) — ↑↓/jk to scroll "
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray)),
    );

    frame.render_widget(table, layout[1]);
}

// ── VAT tab ──

fn draw_vat_tab(frame: &mut Frame, area: Rect, app: &App) {
    let quarters = &app.vat_quarters;

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5), // totals summary
            Constraint::Min(5),   // quarter table
        ])
        .split(area);

    // Only the current in-progress quarter has outstanding VAT.
    // All completed quarters are assumed paid.
    let current_q_vat: Decimal = quarters
        .iter()
        .filter(|q| !q.complete)
        .map(|q| q.net_vat)
        .sum();
    let total_net: Decimal = quarters.iter().map(|q| q.net_vat).sum();
    let total_paid = total_net - current_q_vat; // everything except current quarter

    draw_card_row(frame, layout[0], &[
        ("Total Net VAT (all time)", gbp(total_net), Color::Yellow),
        ("Paid (completed Qs)", gbp(total_paid), Color::Green),
        ("Current Q VAT", gbp(current_q_vat), Color::Red),
    ]);

    // Quarter-by-quarter table
    let total_rows = quarters.len();
    let visible_height = layout[1].height.saturating_sub(4) as usize;
    let max_scroll = total_rows.saturating_sub(visible_height);
    let scroll = app.vat_scroll.min(max_scroll);

    let header = Row::new(vec![
        Cell::from("Quarter"),
        Cell::from("Status"),
        Cell::from("Revenue (inc VAT)"),
        Cell::from("VAT Owed"),
        Cell::from("Remaining"),
    ])
    .style(
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD),
    )
    .bottom_margin(1);

    let rows: Vec<Row> = quarters
        .iter()
        .skip(scroll)
        .map(|q| {
            let status = if !q.complete { "In Progress" } else { "Paid" };
            let remaining = if q.complete { Decimal::ZERO } else { q.net_vat };
            let status_color = if q.complete { Color::Green } else { Color::Yellow };
            let remaining_color = if remaining <= Decimal::ZERO { Color::Green } else { Color::Red };

            Row::new(vec![
                Cell::from(q.quarter.to_string()),
                Cell::from(status).style(Style::default().fg(status_color)),
                Cell::from(gbp(q.gross_revenue)),
                Cell::from(gbp(q.net_vat)).style(Style::default().fg(Color::Red)),
                Cell::from(gbp(remaining)).style(Style::default().fg(remaining_color)),
            ])
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Percentage(30),
            Constraint::Percentage(15),
            Constraint::Percentage(20),
            Constraint::Percentage(15),
            Constraint::Percentage(20),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .title(format!(
                " VAT by Quarter ({total_rows} quarters) — ↑↓/jk to scroll "
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray)),
    );

    frame.render_widget(table, layout[1]);
}

// ── Forecast tab ──

fn draw_forecast_tab(frame: &mut Frame, area: Rect, app: &App) {
    let ledger = &app.ledger;
    let forecast = &app.forecast;
    let current_year = "2025-2026";

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5), // this year's P&L (actuals + forecast for 2025-2026)
            Constraint::Length(5), // next year preview
            Constraint::Length(5), // VAT (all quarters, all adjustments)
            Constraint::Min(3),   // adjustments list
        ])
        .split(area);

    // --- Row 1: This year's corp tax P&L (2025-2026) ---
    let actual_net_rev = ledger.net_revenue();
    let actual_wages = ledger.wages();
    let actual_biz = ledger.business_expenses();

    // Expenses at gross — we don't reclaim input VAT
    let fc_rev_this_year = forecast.revenue_net_for_year(current_year);
    let fc_exp_this_year = forecast.expenses_gross_for_year(current_year);

    let this_year_revenue = actual_net_rev + fc_rev_this_year;
    let this_year_taxable = this_year_revenue - actual_wages - actual_biz - fc_exp_this_year;
    let this_year_corp_tax = compute_corp_tax(this_year_taxable);
    let this_year_post_tax = this_year_taxable - this_year_corp_tax;
    let dividends = ledger.dividends();
    let this_year_retained = this_year_post_tax - dividends;

    draw_card_row(frame, layout[0], &[
        ("2025-26 Taxable Profit", gbp(this_year_taxable), color_for_amount(this_year_taxable)),
        ("2025-26 Corp Tax", gbp(this_year_corp_tax), Color::Red),
        ("2025-26 Post-Tax", gbp(this_year_post_tax), color_for_amount(this_year_post_tax)),
        ("2025-26 Retained", gbp(this_year_retained), color_for_amount(this_year_retained)),
    ]);

    // --- Row 2: Next year preview (2026-2027) ---
    let next_year = "2026-2027";
    let fc_rev_next = forecast.revenue_net_for_year(next_year);
    let fc_rev_next_gross = forecast.revenue_gross_for_year(next_year);
    let fc_exp_next = forecast.expenses_gross_for_year(next_year);

    // Next year only has forecast data so far — no actuals yet
    let next_year_taxable = fc_rev_next - fc_exp_next;
    let next_year_corp_tax = compute_corp_tax(next_year_taxable);

    draw_card_row(frame, layout[1], &[
        ("2026-27 Revenue (inc VAT)", gbp(fc_rev_next_gross), Color::LightCyan),
        ("2026-27 Revenue (ex VAT)", gbp(fc_rev_next), Color::LightCyan),
        ("2026-27 Taxable (so far)", gbp(next_year_taxable), color_for_amount(next_year_taxable)),
        ("2026-27 Corp Tax (so far)", gbp(next_year_corp_tax), Color::Red),
    ]);

    // --- Row 3: VAT — only forecast adjustments for the current quarter.
    let current_q = app.vat_quarters.iter().find(|q| !q.complete);

    let current_q_vat: Decimal = current_q.map(|q| q.net_vat).unwrap_or(Decimal::ZERO);
    let current_q_end = current_q
        .map(|q| q.quarter.end.format("%Y-%m-%d").to_string())
        .unwrap_or_default();
    let current_q_label = current_q
        .map(|q| q.quarter.to_string())
        .unwrap_or_else(|| "N/A".to_string());

    // Only include forecast VAT for adjustments in THIS quarter
    let fc_vat = forecast.output_vat_for_quarter(&current_q_end);
    let next_vat_bill = current_q_vat + fc_vat;

    draw_card_row(frame, layout[2], &[
        ("Current Quarter", current_q_label, Color::Cyan),
        ("Quarter VAT (actuals)", gbp(current_q_vat), Color::Yellow),
        ("+ Forecast VAT", gbp(fc_vat), Color::LightCyan),
        ("Next VAT Bill", gbp(next_vat_bill), Color::Red),
    ]);

    // --- Row 4: List of adjustments ---
    let adjustments = &forecast.adjustments;

    let header = Row::new(vec![
        Cell::from("Description"),
        Cell::from("Type"),
        Cell::from("Amount (gross)"),
        Cell::from("Ex VAT"),
        Cell::from("VAT"),
        Cell::from("Quarter"),
        Cell::from("Tax Year"),
    ])
    .style(
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD),
    )
    .bottom_margin(1);

    let rows: Vec<Row> = adjustments
        .iter()
        .map(|a| {
            let type_color = if a.is_revenue() { Color::Green } else { Color::Red };
            let year_color = if a.tax_year == current_year { Color::White } else { Color::LightCyan };
            Row::new(vec![
                Cell::from(a.description.clone()),
                Cell::from(a.kind.clone()).style(Style::default().fg(type_color)),
                Cell::from(gbp(a.amount)).style(Style::default().fg(Color::LightCyan)),
                Cell::from(gbp(a.net_amount())),
                Cell::from(gbp(a.vat_amount())),
                Cell::from(a.quarter_end.clone()),
                Cell::from(a.tax_year.clone()).style(Style::default().fg(year_color)),
            ])
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Percentage(25),
            Constraint::Percentage(8),
            Constraint::Percentage(13),
            Constraint::Percentage(13),
            Constraint::Percentage(11),
            Constraint::Percentage(15),
            Constraint::Percentage(15),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .title(" Forecast Adjustments ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::LightCyan)),
    );

    frame.render_widget(table, layout[3]);
}
