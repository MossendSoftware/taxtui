use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

/// Business configuration for tax-tui.
/// Loaded from `config.toml` in the same directory as your ledger CSV.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct Config {
    /// Your business name — shown in the TUI title bar.
    #[serde(default)]
    pub business_name: String,

    /// Names of directors/shareholders.
    /// Incoming transfers from these names are classified as director loans
    /// (not revenue). Outgoing transfers are split into wages, dividends,
    /// or loan repayments based on the transaction category and notes.
    #[serde(default)]
    pub directors: Vec<String>,

    /// Payee names to exclude from the ledger entirely.
    /// Useful for holding companies or investment vehicles that appear in
    /// your bank feed but represent internal money movements, not real
    /// income or expenses.
    #[serde(default)]
    pub internal_payees: Vec<String>,

    /// Month numbers when your VAT quarters end.
    /// HMRC assigns one of three stagger groups — pick the one that matches
    /// your VAT registration:
    ///   [1, 4, 7, 10]  →  Jan / Apr / Jul / Oct  (default)
    ///   [2, 5, 8, 11]  →  Feb / May / Aug / Nov
    ///   [3, 6, 9, 12]  →  Mar / Jun / Sep / Dec
    #[serde(default = "default_vat_quarter_end_months")]
    pub vat_quarter_end_months: Vec<u32>,
}

fn default_vat_quarter_end_months() -> Vec<u32> {
    vec![1, 4, 7, 10]
}

impl Config {
    /// Load config from `path`. If the file does not exist, returns a
    /// default config (empty directors/internal_payees, Jan/Apr/Jul/Oct VAT).
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Config::default());
        }
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let config: Config = toml::from_str(&content)
            .with_context(|| format!("failed to parse {}", path.display()))?;
        Ok(config)
    }

    /// Returns true if `name` matches a configured director (case-insensitive).
    pub fn is_director(&self, name: &str) -> bool {
        self.directors
            .iter()
            .any(|d| d.trim().eq_ignore_ascii_case(name.trim()))
    }

    /// Returns true if `name` matches a configured internal payee that
    /// should be excluded from the ledger entirely.
    pub fn is_internal_payee(&self, name: &str) -> bool {
        self.internal_payees
            .iter()
            .any(|p| p.trim().eq_ignore_ascii_case(name.trim()))
    }
}
