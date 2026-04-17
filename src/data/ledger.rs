use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use rust_decimal::Decimal;

use super::config::Config;
use super::transaction::{ExpenseKind, IncomeKind};
use super::Transaction;

/// UK Corporation Tax calculation.
/// Small profits rate: 19% on profits <= £50k.
/// Main rate: 25% on profits > £250k.
/// Marginal relief (26.5% effective) in between.
pub fn compute_corp_tax(profit: Decimal) -> Decimal {
    if profit <= Decimal::ZERO {
        return Decimal::ZERO;
    }

    let small_limit = Decimal::new(50_000, 0);
    let main_limit = Decimal::new(250_000, 0);
    let small_rate = Decimal::new(19, 2);
    let main_rate = Decimal::new(25, 2);
    let marginal_rate = Decimal::new(265, 3);

    if profit <= small_limit {
        profit * small_rate
    } else if profit <= main_limit {
        let base = small_limit * small_rate;
        let marginal = (profit - small_limit) * marginal_rate;
        base + marginal
    } else {
        profit * main_rate
    }
}

/// A summary row for expense grouping.
#[derive(Debug, Clone)]
pub struct ExpenseSummary {
    pub name: String,
    pub total: Decimal,
    pub count: usize,
    pub kind: ExpenseKind,
}

/// Sniff the first line to decide if the file is comma- or tab-delimited.
fn detect_delimiter(path: &Path) -> Result<u8> {
    let head = fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    let first_line = head.lines().next().unwrap_or("");
    // If the header contains tabs, it's TSV; otherwise assume CSV.
    if first_line.contains('\t') {
        Ok(b'\t')
    } else {
        Ok(b',')
    }
}

/// The full ledger: a collection of transactions loaded from a CSV file.
pub struct Ledger {
    pub transactions: Vec<Transaction>,
    pub config: Config,
}

impl Ledger {
    /// Load transactions from a Monzo CSV export (comma or tab delimited).
    pub fn from_csv(path: &Path, config: Config) -> Result<Self> {
        let delimiter = detect_delimiter(path)?;
        let mut rdr = csv::ReaderBuilder::new()
            .delimiter(delimiter)
            .flexible(true)
            .from_path(path)
            .with_context(|| format!("failed to open {}", path.display()))?;

        let headers = rdr.headers()
            .with_context(|| format!("failed to read headers from {}", path.display()))?
            .clone();
        let expected_fields = headers.len();

        let mut transactions = Vec::new();
        for result in rdr.records() {
            let record = result
                .with_context(|| format!("failed to read row in {}", path.display()))?;

            // Monzo exports sometimes have fewer trailing fields than the
            // header. Pad short rows with empty strings so serde can
            // deserialize them.
            let padded: csv::StringRecord = if record.len() < expected_fields {
                let mut fields: Vec<&str> = record.iter().collect();
                fields.resize(expected_fields, "");
                csv::StringRecord::from(fields)
            } else {
                record
            };

            let txn: Transaction = padded
                .deserialize(Some(&headers))
                .with_context(|| format!("failed to parse row in {}", path.display()))?;

            // Skip internal money movements — not real income or expenses.
            if txn.transaction_type == "Pot transfer" {
                continue;
            }
            // Skip any payees configured as internal transfers.
            if config.is_internal_payee(txn.name.trim()) {
                continue;
            }

            transactions.push(txn);
        }

        Ok(Ledger { transactions, config })
    }

    /// Sum of all positive (incoming) amounts.
    pub fn total_income(&self) -> Decimal {
        self.transactions
            .iter()
            .filter(|t| t.is_income())
            .map(|t| t.amount)
            .sum()
    }

    /// Sum of all negative (outgoing) amounts. Returned as a positive number.
    pub fn total_outgoings(&self) -> Decimal {
        self.transactions
            .iter()
            .filter(|t| t.is_expense())
            .map(|t| t.amount.abs())
            .sum()
    }

    /// Net position (income - outgoings). Positive = profit, negative = loss.
    pub fn net(&self) -> Decimal {
        self.transactions.iter().map(|t| t.amount).sum()
    }

    /// Total number of transactions.
    pub fn count(&self) -> usize {
        self.transactions.len()
    }

    /// Sum of incoming amounts for a given income classification.
    fn income_by_kind(&self, kind: IncomeKind) -> Decimal {
        self.transactions
            .iter()
            .filter(|t| t.is_income() && t.income_kind(&self.config.directors) == kind)
            .map(|t| t.amount)
            .sum()
    }

    /// Total revenue from client invoices.
    pub fn client_income(&self) -> Decimal {
        self.income_by_kind(IncomeKind::ClientInvoice)
    }

    /// Total director loans (money put in by directors).
    pub fn director_loans(&self) -> Decimal {
        self.income_by_kind(IncomeKind::DirectorLoan)
    }

    /// Other small inflows (refunds, card checks, etc.).
    pub fn other_income(&self) -> Decimal {
        self.income_by_kind(IncomeKind::Other)
    }

    /// Sum of outgoing amounts (as positive) for a given expense classification.
    fn expense_by_kind(&self, kind: ExpenseKind) -> Decimal {
        self.transactions
            .iter()
            .filter(|t| t.is_expense() && t.expense_kind(&self.config.directors) == kind)
            .map(|t| t.amount.abs())
            .sum()
    }

    /// Total wages paid.
    pub fn wages(&self) -> Decimal {
        self.expense_by_kind(ExpenseKind::Wages)
    }

    /// Total dividends paid.
    pub fn dividends(&self) -> Decimal {
        self.expense_by_kind(ExpenseKind::Dividends)
    }

    /// Total director loan repayments.
    pub fn director_loan_repayments(&self) -> Decimal {
        self.expense_by_kind(ExpenseKind::DirectorLoanRepayment)
    }

    /// All other business expenses (rent, software, travel, etc.).
    pub fn business_expenses(&self) -> Decimal {
        self.expense_by_kind(ExpenseKind::BusinessExpense)
    }

    // --- P&L / Tax calculations ---

    /// VAT fraction: 20% standard rate means VAT = gross / 6.
    const VAT_FRACTION: Decimal = Decimal::from_parts(6, 0, 0, false, 0);

    /// Revenue net of VAT (all invoices include 20% VAT).
    pub fn net_revenue(&self) -> Decimal {
        let gross = self.client_income();
        gross - gross / Self::VAT_FRACTION
    }

    /// Output VAT owed on revenue.
    pub fn output_vat(&self) -> Decimal {
        self.client_income() / Self::VAT_FRACTION
    }

    /// Taxable profit for corporation tax.
    /// = Net revenue - wages - business expenses (gross, since we don't reclaim input VAT)
    /// (dividends are NOT deductible — paid from post-tax profit)
    pub fn taxable_profit(&self) -> Decimal {
        self.net_revenue() - self.wages() - self.business_expenses()
    }

    /// Estimated corporation tax on current actuals.
    pub fn estimated_corp_tax(&self) -> Decimal {
        compute_corp_tax(self.taxable_profit())
    }

    /// Post-tax profit (taxable profit minus estimated corporation tax).
    pub fn post_tax_profit(&self) -> Decimal {
        self.taxable_profit() - self.estimated_corp_tax()
    }

    // --- Expense breakdowns ---

    /// Group all expenses by display name (with director splitting and
    /// name normalisation), sorted by total descending.
    pub fn expenses_by_payee(&self) -> Vec<ExpenseSummary> {
        let mut map: HashMap<(String, ExpenseKind), (Decimal, usize)> = HashMap::new();

        for txn in self.transactions.iter().filter(|t| t.is_expense()) {
            let name = txn.expense_display_name(&self.config.directors);
            let kind = txn.expense_kind(&self.config.directors);
            let entry = map.entry((name, kind)).or_insert((Decimal::ZERO, 0));
            entry.0 += txn.amount.abs();
            entry.1 += 1;
        }

        let mut rows: Vec<ExpenseSummary> = map
            .into_iter()
            .map(|((name, kind), (total, count))| ExpenseSummary {
                name,
                total,
                count,
                kind,
            })
            .collect();

        rows.sort_by(|a, b| b.total.cmp(&a.total));
        rows
    }

    /// Group all expenses by Monzo category, sorted by total descending.
    pub fn expenses_by_category(&self) -> Vec<ExpenseSummary> {
        let mut map: HashMap<String, (Decimal, usize)> = HashMap::new();

        for txn in self.transactions.iter().filter(|t| t.is_expense()) {
            let cat = if txn.category.trim().is_empty() {
                "Uncategorised".to_string()
            } else {
                txn.category.trim().to_string()
            };
            let entry = map.entry(cat).or_insert((Decimal::ZERO, 0));
            entry.0 += txn.amount.abs();
            entry.1 += 1;
        }

        let mut rows: Vec<ExpenseSummary> = map
            .into_iter()
            .map(|(name, (total, count))| ExpenseSummary {
                name,
                total,
                count,
                kind: ExpenseKind::BusinessExpense,
            })
            .collect();

        rows.sort_by(|a, b| b.total.cmp(&a.total));
        rows
    }
}
