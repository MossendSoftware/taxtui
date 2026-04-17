use crate::data::Ledger;
use crate::data::forecast::Forecast;
use crate::data::vat::{VatQuarterSummary, compute_vat_quarters};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Dashboard,
    Expenses,
    Vat,
    Forecast,
}

impl Tab {
    pub const ALL: &[Tab] = &[Tab::Dashboard, Tab::Expenses, Tab::Vat, Tab::Forecast];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Dashboard => "Dashboard",
            Tab::Expenses => "Expenses",
            Tab::Vat => "VAT",
            Tab::Forecast => "Forecast",
        }
    }

    pub fn next(self) -> Tab {
        let all = Self::ALL;
        let idx = all.iter().position(|t| *t == self).unwrap_or(0);
        all[(idx + 1) % all.len()]
    }

    pub fn prev(self) -> Tab {
        let all = Self::ALL;
        let idx = all.iter().position(|t| *t == self).unwrap_or(0);
        all[(idx + all.len() - 1) % all.len()]
    }
}

/// Top-level application state.
pub struct App {
    pub ledger: Ledger,
    pub forecast: Forecast,
    pub running: bool,
    pub active_tab: Tab,
    pub expense_scroll: usize,
    pub vat_scroll: usize,
    pub vat_quarters: Vec<VatQuarterSummary>,
}

impl App {
    pub fn new(ledger: Ledger, forecast: Forecast) -> Self {
        let today = chrono::Local::now().date_naive();
        let vat_quarters = compute_vat_quarters(
            &ledger.transactions,
            today,
            &ledger.config.vat_quarter_end_months,
            &ledger.config.directors,
        );

        Self {
            ledger,
            forecast,
            running: true,
            active_tab: Tab::Dashboard,
            expense_scroll: 0,
            vat_scroll: 0,
            vat_quarters,
        }
    }

    pub fn quit(&mut self) {
        self.running = false;
    }

    pub fn next_tab(&mut self) {
        self.active_tab = self.active_tab.next();
    }

    pub fn prev_tab(&mut self) {
        self.active_tab = self.active_tab.prev();
    }
}
