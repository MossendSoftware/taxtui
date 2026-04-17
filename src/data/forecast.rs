use std::path::Path;

use anyhow::{Context, Result};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Adjustment {
    pub description: String,
    /// Amount in GBP.
    pub amount: Decimal,
    /// Whether the amount includes VAT (20%).
    #[serde(default)]
    pub includes_vat: bool,
    /// "revenue" or "expense".
    #[serde(rename = "type")]
    pub kind: String,
    /// Which VAT quarter end date this falls in (YYYY-MM-DD).
    pub quarter_end: String,
    /// Which corporation tax year this falls in, e.g. "2025-2026".
    /// If omitted, defaults to the current year.
    #[serde(default)]
    pub tax_year: String,
}

impl Adjustment {
    pub fn is_revenue(&self) -> bool {
        self.kind == "revenue"
    }

    pub fn is_expense(&self) -> bool {
        self.kind == "expense"
    }

    /// The amount excluding VAT.
    pub fn net_amount(&self) -> Decimal {
        if self.includes_vat {
            self.amount - self.amount / Decimal::from(6)
        } else {
            self.amount
        }
    }

    /// The VAT component.
    pub fn vat_amount(&self) -> Decimal {
        if self.includes_vat {
            self.amount / Decimal::from(6)
        } else {
            Decimal::ZERO
        }
    }

    /// Parse the quarter_end field into a NaiveDate.
    pub fn quarter_end_date(&self) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(&self.quarter_end, "%Y-%m-%d").ok()
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Forecast {
    #[serde(default)]
    pub adjustments: Vec<Adjustment>,
}

impl Forecast {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Forecast::default());
        }
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let forecast: Forecast = toml::from_str(&content)
            .with_context(|| format!("failed to parse {}", path.display()))?;
        Ok(forecast)
    }

    /// Filter adjustments by tax year.
    fn for_tax_year<'a>(&'a self, tax_year: &'a str) -> impl Iterator<Item = &'a Adjustment> {
        self.adjustments.iter().filter(move |a| a.tax_year == tax_year)
    }

    // --- All adjustments (for VAT, which doesn't care about tax year) ---

    pub fn total_forecast_revenue_gross(&self) -> Decimal {
        self.adjustments.iter().filter(|a| a.is_revenue()).map(|a| a.amount).sum()
    }

    pub fn total_forecast_output_vat(&self) -> Decimal {
        self.adjustments.iter().filter(|a| a.is_revenue()).map(|a| a.vat_amount()).sum()
    }

    pub fn total_forecast_expenses_gross(&self) -> Decimal {
        self.adjustments.iter().filter(|a| a.is_expense()).map(|a| a.amount).sum()
    }

    pub fn total_forecast_input_vat(&self) -> Decimal {
        self.adjustments.iter().filter(|a| a.is_expense()).map(|a| a.vat_amount()).sum()
    }

    // --- Filtered by VAT quarter ---

    /// Output VAT from forecast revenue adjustments for a specific quarter.
    pub fn output_vat_for_quarter(&self, quarter_end: &str) -> Decimal {
        self.adjustments
            .iter()
            .filter(|a| a.is_revenue() && a.quarter_end == quarter_end)
            .map(|a| a.vat_amount())
            .sum()
    }

    // --- Filtered by tax year (for corp tax / P&L) ---

    pub fn revenue_net_for_year(&self, tax_year: &str) -> Decimal {
        self.for_tax_year(tax_year).filter(|a| a.is_revenue()).map(|a| a.net_amount()).sum()
    }

    pub fn revenue_gross_for_year(&self, tax_year: &str) -> Decimal {
        self.for_tax_year(tax_year).filter(|a| a.is_revenue()).map(|a| a.amount).sum()
    }

    /// Expenses at gross (full amount including any VAT paid to suppliers).
    /// We don't reclaim input VAT, so the gross amount is the deductible cost.
    pub fn expenses_gross_for_year(&self, tax_year: &str) -> Decimal {
        self.for_tax_year(tax_year).filter(|a| a.is_expense()).map(|a| a.amount).sum()
    }

    /// Get all unique tax years referenced in adjustments.
    pub fn tax_years(&self) -> Vec<String> {
        let mut years: Vec<String> = self.adjustments
            .iter()
            .map(|a| a.tax_year.clone())
            .filter(|y| !y.is_empty())
            .collect();
        years.sort();
        years.dedup();
        years
    }
}
