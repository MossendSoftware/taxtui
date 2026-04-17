use std::fmt;

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;

use super::transaction::IncomeKind;
use super::Transaction;

/// Derive the VAT quarter start month from the end month.
/// VAT quarters span exactly 3 months, so the start is 2 months before the end.
/// When the result would be ≤ 0, it wraps into the previous year (e.g. Jan → Nov).
fn quarter_start_month(end_month: u32) -> u32 {
    if end_month > 2 {
        end_month - 2
    } else {
        end_month + 10 // Jan → 11 (Nov), Feb → 12 (Dec)
    }
}

/// A VAT quarter with start and end dates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VatQuarter {
    pub start: NaiveDate,
    pub end: NaiveDate,
}

impl VatQuarter {
    /// Generate all VAT quarters that overlap with the given date range.
    /// `quarter_end_months` is a slice of month numbers when your VAT quarters
    /// end — e.g. `&[1, 4, 7, 10]` for the Jan/Apr/Jul/Oct HMRC stagger.
    pub fn quarters_for_range(
        first: NaiveDate,
        last: NaiveDate,
        quarter_end_months: &[u32],
    ) -> Vec<VatQuarter> {
        let mut quarters = Vec::new();

        // Start from the year before the first date to catch quarters
        // that straddle year boundaries (e.g. Nov-Jan).
        let start_year = first.year() - 1;
        let end_year = last.year() + 1;

        for year in start_year..=end_year {
            for &end_month in quarter_end_months {
                let start_month = quarter_start_month(end_month);
                let start_year_adj = if start_month > end_month {
                    year - 1 // quarter starts in the previous year
                } else {
                    year
                };

                let start = match NaiveDate::from_ymd_opt(start_year_adj, start_month, 1) {
                    Some(d) => d,
                    None => continue,
                };

                // End date is last day of end_month
                let end = last_day_of_month(year, end_month);
                let end = match end {
                    Some(d) => d,
                    None => continue,
                };

                // Only include quarters that overlap with our data range
                if end >= first && start <= last {
                    quarters.push(VatQuarter { start, end });
                }
            }
        }

        quarters.sort_by_key(|q| q.start);
        quarters.dedup();
        quarters
    }

    /// Check if a date falls within this quarter.
    pub fn contains(&self, date: NaiveDate) -> bool {
        date >= self.start && date <= self.end
    }

    /// Is this quarter fully in the past?
    pub fn is_complete(&self, today: NaiveDate) -> bool {
        self.end < today
    }
}

impl fmt::Display for VatQuarter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} – {}",
            self.start.format("%d %b %Y"),
            self.end.format("%d %b %Y"),
        )
    }
}

fn last_day_of_month(year: i32, month: u32) -> Option<NaiveDate> {
    if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
            .map(|d| d.pred_opt().unwrap())
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
            .map(|d| d.pred_opt().unwrap())
    }
}

/// VAT summary for a single quarter.
/// We only track output VAT (on revenue). No input VAT is reclaimed.
#[derive(Debug, Clone)]
pub struct VatQuarterSummary {
    pub quarter: VatQuarter,
    /// Output VAT: VAT charged on client invoices (revenue / 6).
    pub output_vat: Decimal,
    /// Net VAT owed = output VAT (no input VAT reclaimed).
    pub net_vat: Decimal,
    /// HMRC VAT payments made for this quarter.
    pub hmrc_paid: Decimal,
    /// Gross revenue (inc VAT) for this quarter.
    pub gross_revenue: Decimal,
    /// Whether this quarter is fully in the past.
    pub complete: bool,
}

const VAT_DIVISOR: Decimal = Decimal::from_parts(6, 0, 0, false, 0);

/// Compute VAT summaries per quarter from the full transaction list.
/// `quarter_end_months` controls which months end each VAT quarter
/// (e.g. `&[1, 4, 7, 10]` for the Jan/Apr/Jul/Oct HMRC stagger).
/// `directors` is used to distinguish client revenue from director loans.
pub fn compute_vat_quarters(
    transactions: &[Transaction],
    today: NaiveDate,
    quarter_end_months: &[u32],
    directors: &[String],
) -> Vec<VatQuarterSummary> {
    if transactions.is_empty() {
        return Vec::new();
    }

    let first = transactions.iter().map(|t| t.date).min().unwrap();
    let last = transactions.iter().map(|t| t.date).max().unwrap();
    let quarters = VatQuarter::quarters_for_range(first, last, quarter_end_months);

    // Collect HMRC VAT payments and assign each to the most recent
    // completed quarter before the payment date. VAT payments are made
    // *after* the quarter they cover.
    let hmrc_payments: Vec<(NaiveDate, Decimal)> = transactions
        .iter()
        .filter(|t| t.is_expense() && t.name.trim().eq_ignore_ascii_case("HMRC VAT"))
        .map(|t| (t.date, t.amount.abs()))
        .collect();

    let mut hmrc_by_quarter: std::collections::HashMap<usize, Decimal> =
        std::collections::HashMap::new();

    for (pay_date, amount) in &hmrc_payments {
        // Find the latest quarter that ended before this payment date
        if let Some((idx, _)) = quarters
            .iter()
            .enumerate()
            .filter(|(_, q)| q.end < *pay_date)
            .last()
        {
            *hmrc_by_quarter.entry(idx).or_insert(Decimal::ZERO) += amount;
        }
    }

    quarters
        .iter()
        .enumerate()
        .map(|(idx, q)| {
            let txns_in_q: Vec<&Transaction> = transactions
                .iter()
                .filter(|t| q.contains(t.date))
                // Exclude HMRC VAT payments from expense calculations —
                // they're tracked separately in the Paid column.
                .filter(|t| !t.name.trim().eq_ignore_ascii_case("HMRC VAT"))
                .collect();

            let gross_revenue: Decimal = txns_in_q
                .iter()
                .filter(|t| t.is_income() && t.income_kind(directors) == IncomeKind::ClientInvoice)
                .map(|t| t.amount)
                .sum();

            // VAT owed = output VAT on revenue only.
            // We don't reclaim input VAT on expenses.
            let output_vat = gross_revenue / VAT_DIVISOR;

            let hmrc_paid = hmrc_by_quarter.get(&idx).copied().unwrap_or(Decimal::ZERO);

            VatQuarterSummary {
                complete: q.is_complete(today),
                quarter: q.clone(),
                output_vat,
                net_vat: output_vat,
                hmrc_paid,
                gross_revenue,
            }
        })
        .collect()
}
