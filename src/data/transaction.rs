use std::fmt;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Deserialize;

/// How an incoming transaction should be classified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IncomeKind {
    /// Payment from a client (real revenue).
    ClientInvoice,
    /// Money put in by a director (loan to the company).
    DirectorLoan,
    /// Internal Monzo pot transfer — not real income.
    PotTransfer,
    /// Small refunds, card checks, etc.
    Other,
}

impl fmt::Display for IncomeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IncomeKind::ClientInvoice => write!(f, "Client Invoice"),
            IncomeKind::DirectorLoan => write!(f, "Director Loan"),
            IncomeKind::PotTransfer => write!(f, "Pot Transfer"),
            IncomeKind::Other => write!(f, "Other"),
        }
    }
}

/// How an outgoing transaction should be classified.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExpenseKind {
    /// Wages paid to directors or employees.
    Wages,
    /// Dividend payments to directors/shareholders.
    Dividends,
    /// Director loan repayment (money returned to directors).
    DirectorLoanRepayment,
    /// Internal Monzo pot transfer — not a real expense.
    PotTransfer,
    /// All other business expenses (rent, software, travel, etc.).
    BusinessExpense,
}

impl fmt::Display for ExpenseKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExpenseKind::Wages => write!(f, "Wages"),
            ExpenseKind::Dividends => write!(f, "Dividends"),
            ExpenseKind::DirectorLoanRepayment => write!(f, "Director Loan Repay"),
            ExpenseKind::PotTransfer => write!(f, "Pot Transfer"),
            ExpenseKind::BusinessExpense => write!(f, "Business Expense"),
        }
    }
}

/// Payee name normalisation rules. Maps a prefix to a canonical name.
/// If a payee name starts with the prefix, it gets replaced.
const NAME_NORMALISATIONS: &[(&str, &str)] = &[
    ("Spotify", "Spotify"),
];

/// Custom deserializer for DD/MM/YYYY date format used by Monzo exports.
mod date_format {
    use chrono::NaiveDate;
    use serde::{self, Deserialize, Deserializer};

    const FORMAT: &str = "%d/%m/%Y";

    pub fn deserialize<'de, D>(deserializer: D) -> Result<NaiveDate, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        NaiveDate::parse_from_str(&s, FORMAT).map_err(serde::de::Error::custom)
    }
}

/// A single transaction from the Monzo business account CSV export.
#[derive(Debug, Deserialize)]
pub struct Transaction {
    #[serde(rename = "Transaction ID")]
    pub id: String,

    #[serde(rename = "Date", with = "date_format")]
    pub date: NaiveDate,

    #[serde(rename = "Time")]
    pub time: String,

    #[serde(rename = "Type")]
    pub transaction_type: String,

    #[serde(rename = "Name")]
    pub name: String,

    #[serde(rename = "Emoji")]
    pub emoji: String,

    #[serde(rename = "Category")]
    pub category: String,

    #[serde(rename = "Amount")]
    pub amount: Decimal,

    #[serde(rename = "Currency")]
    pub currency: String,

    #[serde(rename = "Local amount")]
    pub local_amount: Decimal,

    #[serde(rename = "Local currency")]
    pub local_currency: String,

    #[serde(rename = "Notes and #tags", default)]
    pub notes: String,

    #[serde(rename = "Address", default)]
    pub address: String,

    #[serde(rename = "Receipt", default)]
    pub receipt: String,

    #[serde(rename = "Description", default)]
    pub description: String,

    #[serde(rename = "Category split", default)]
    pub category_split: String,
}

impl Transaction {
    /// Returns true if this transaction represents money coming in.
    pub fn is_income(&self) -> bool {
        self.amount > Decimal::ZERO
    }

    /// Returns true if this transaction represents money going out.
    pub fn is_expense(&self) -> bool {
        self.amount < Decimal::ZERO
    }

    /// Classify what kind of income this transaction is.
    /// Only meaningful when `is_income()` is true.
    pub fn income_kind(&self, directors: &[String]) -> IncomeKind {
        if self.transaction_type == "Pot transfer" {
            IncomeKind::PotTransfer
        } else if self.is_director(directors) {
            IncomeKind::DirectorLoan
        } else if self.transaction_type == "Faster payment" {
            IncomeKind::ClientInvoice
        } else {
            IncomeKind::Other
        }
    }

    /// Helper: check if notes or description contain a string (case-insensitive).
    fn text_contains(&self, needle: &str) -> bool {
        let needle_lower = needle.to_lowercase();
        self.notes.to_lowercase().contains(&needle_lower)
            || self.description.to_lowercase().contains(&needle_lower)
    }

    fn is_director(&self, directors: &[String]) -> bool {
        directors
            .iter()
            .any(|d| d.trim().eq_ignore_ascii_case(self.name.trim()))
    }

    /// Classify what kind of expense this transaction is.
    /// Only meaningful when `is_expense()` is true.
    pub fn expense_kind(&self, directors: &[String]) -> ExpenseKind {
        if self.transaction_type == "Pot transfer" {
            ExpenseKind::PotTransfer
        } else if self.category == "Dividends" || self.text_contains("dividend") {
            ExpenseKind::Dividends
        } else if self.category == "Wages" || self.text_contains("wage") {
            ExpenseKind::Wages
        } else if self.is_director(directors) && self.transaction_type == "Monzo-to-Monzo" {
            // Monzo-to-Monzo payments back to directors = loan repayments
            ExpenseKind::DirectorLoanRepayment
        } else {
            ExpenseKind::BusinessExpense
        }
    }

    /// The grouping key for expenses: for directors, split by expense kind
    /// so wages and dividends show as separate rows. For other payees,
    /// normalise names (e.g. "Spotify P384e3" → "Spotify").
    pub fn expense_display_name(&self, directors: &[String]) -> String {
        let base = self.name.trim();

        // Apply name normalisations
        for (prefix, canonical) in NAME_NORMALISATIONS {
            if base.starts_with(prefix) {
                return canonical.to_string();
            }
        }

        // For directors, append the expense type so they get separate rows
        if self.is_director(directors) && self.is_expense() {
            let kind = self.expense_kind(directors);
            return format!("{base} ({kind})");
        }

        base.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn directors() -> Vec<String> {
        vec!["Alice Smith".to_string(), "Bob Jones".to_string()]
    }

    fn sample_csv() -> &'static str {
        "Transaction ID\tDate\tTime\tType\tName\tEmoji\tCategory\tAmount\tCurrency\tLocal amount\tLocal currency\tNotes and #tags\tAddress\tReceipt\tDescription\n\
         tx_001\t31/03/2025\t20:21:59\tMonzo-to-Monzo\tAlice Smith\t\tTransfers\t1200.00\tGBP\t1200.00\tGBP\tPersonal deposit\t\t\t\n\
         tx_002\t01/04/2025\t18:16:36\tFaster payment\tAcme Client Ltd\t\tGeneral\t-1200.00\tGBP\t-1200.00\tGBP\tRent\t\t\tRent"
    }

    fn parse(csv: &str) -> Vec<Transaction> {
        let mut rdr = csv::ReaderBuilder::new()
            .delimiter(b'\t')
            .flexible(true)
            .from_reader(csv.as_bytes());
        rdr.deserialize()
            .collect::<Result<Vec<_>, _>>()
            .expect("failed to parse CSV")
    }

    #[test]
    fn parse_transactions() {
        let txns = parse(sample_csv());
        assert_eq!(txns.len(), 2);
        assert_eq!(txns[0].amount, dec!(1200.00));
        assert!(txns[0].is_income());
        assert_eq!(txns[1].amount, dec!(-1200.00));
        assert!(txns[1].is_expense());
        assert_eq!(
            txns[0].date,
            NaiveDate::from_ymd_opt(2025, 3, 31).unwrap()
        );
    }

    #[test]
    fn classify_income() {
        let txns = parse(sample_csv());
        // Alice Smith Monzo-to-Monzo = Director Loan
        assert_eq!(txns[0].income_kind(&directors()), IncomeKind::DirectorLoan);
    }

    #[test]
    fn classify_wage() {
        let csv = "Transaction ID\tDate\tTime\tType\tName\tEmoji\tCategory\tAmount\tCurrency\tLocal amount\tLocal currency\tNotes and #tags\tAddress\tReceipt\tDescription\n\
                   tx_050\t30/10/2025\t15:13:07\tBank transfer\tAlice Smith\t\tWages\t-1026.40\tGBP\t-1026.40\tGBP\tWage\t\t\tWage";
        let txns = parse(csv);
        assert_eq!(txns[0].expense_kind(&directors()), ExpenseKind::Wages);
    }

    #[test]
    fn classify_dividend() {
        let csv = "Transaction ID\tDate\tTime\tType\tName\tEmoji\tCategory\tAmount\tCurrency\tLocal amount\tLocal currency\tNotes and #tags\tAddress\tReceipt\tDescription\n\
                   tx_060\t01/12/2025\t08:28:05\tBank transfer\tAlice Smith\t\tDividends\t-1100.00\tGBP\t-1100.00\tGBP\tdividend #1\t\t\tdividend #1";
        let txns = parse(csv);
        assert_eq!(txns[0].expense_kind(&directors()), ExpenseKind::Dividends);
    }

    #[test]
    fn classify_client_invoice() {
        let csv = "Transaction ID\tDate\tTime\tType\tName\tEmoji\tCategory\tAmount\tCurrency\tLocal amount\tLocal currency\tNotes and #tags\tAddress\tReceipt\tDescription\n\
                   tx_099\t10/04/2025\t12:00:00\tFaster payment\tCLIENT CORP LTD\t\tGeneral\t13200.00\tGBP\t13200.00\tGBP\tINVOICE-003\t\t\t";
        let txns = parse(csv);
        assert_eq!(txns[0].income_kind(&directors()), IncomeKind::ClientInvoice);
    }
}
