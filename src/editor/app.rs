use std::path::PathBuf;

use rust_decimal::Decimal;
use std::str::FromStr;

use crate::data::config::Config;
use crate::data::forecast::{Adjustment, Forecast};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EditorTab {
    Config,
    Forecast,
}

impl EditorTab {
    pub const ALL: &'static [EditorTab] = &[EditorTab::Config, EditorTab::Forecast];

    pub fn title(self) -> &'static str {
        match self {
            EditorTab::Config => "Config",
            EditorTab::Forecast => "Forecast",
        }
    }

    pub fn next(self) -> Self {
        match self {
            EditorTab::Config => EditorTab::Forecast,
            EditorTab::Forecast => EditorTab::Config,
        }
    }
}

pub const CONFIG_LABELS: &[&str] = &[
    "Business Name",
    "Directors",
    "Internal Payees",
    "VAT Quarter End Months",
];

pub const CONFIG_HINTS: &[&str] = &[
    "e.g. Acme Ltd",
    "Comma-separated: Alice Smith, Bob Jones",
    "Comma-separated: Acme Holdings Ltd",
    "Comma-separated month numbers: 1, 4, 7, 10",
];

pub const ADJ_LABELS: &[&str] = &[
    "Description",
    "Amount (£)",
    "Type",
    "Includes VAT",
    "Quarter End",
    "Tax Year",
];

pub const ADJ_HINTS: &[&str] = &[
    "e.g. Q1 client invoices",
    "Gross amount, e.g. 24000.00",
    "revenue  or  expense",
    "y or n",
    "Last day of VAT quarter: YYYY-MM-DD",
    "Corp tax year: YYYY-YYYY",
];

#[derive(PartialEq, Eq)]
pub enum Mode {
    Normal,
    EditingConfigField,
    AdjForm,
}

pub struct AdjFormData {
    pub fields: Vec<String>,
    pub active_field: usize,
    pub source_idx: Option<usize>,
}

impl AdjFormData {
    pub fn new() -> Self {
        Self {
            fields: vec![String::new(); ADJ_LABELS.len()],
            active_field: 0,
            source_idx: None,
        }
    }

    pub fn from_adj(adj: &Adjustment, idx: usize) -> Self {
        Self {
            fields: vec![
                adj.description.clone(),
                adj.amount.to_string(),
                adj.kind.clone(),
                if adj.includes_vat { "y".to_string() } else { "n".to_string() },
                adj.quarter_end.clone(),
                adj.tax_year.clone(),
            ],
            active_field: 0,
            source_idx: Some(idx),
        }
    }

    pub fn to_adjustment(&self) -> Option<Adjustment> {
        let amount = Decimal::from_str(self.fields[1].trim()).ok()?;
        Some(Adjustment {
            description: self.fields[0].clone(),
            amount,
            kind: self.fields[2].clone(),
            includes_vat: self.fields[3].trim().to_lowercase().starts_with('y'),
            quarter_end: self.fields[4].clone(),
            tax_year: self.fields[5].clone(),
        })
    }
}

pub struct EditorApp {
    pub running: bool,
    pub tab: EditorTab,

    pub config: Config,
    pub forecast: Forecast,
    pub config_path: PathBuf,
    pub forecast_path: PathBuf,

    pub config_field_idx: usize,
    pub input_buffer: String,
    pub mode: Mode,

    pub forecast_row_idx: usize,
    pub adj_form: Option<AdjFormData>,

    pub status: Option<(String, bool)>,
}

impl EditorApp {
    pub fn new(
        config: Config,
        forecast: Forecast,
        config_path: PathBuf,
        forecast_path: PathBuf,
    ) -> Self {
        Self {
            running: true,
            tab: EditorTab::Config,
            config,
            forecast,
            config_path,
            forecast_path,
            config_field_idx: 0,
            input_buffer: String::new(),
            mode: Mode::Normal,
            forecast_row_idx: 0,
            adj_form: None,
            status: None,
        }
    }

    pub fn config_field_value(&self, idx: usize) -> String {
        match idx {
            0 => self.config.business_name.clone(),
            1 => self.config.directors.join(", "),
            2 => self.config.internal_payees.join(", "),
            3 => self
                .config
                .vat_quarter_end_months
                .iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(", "),
            _ => String::new(),
        }
    }

    pub fn begin_edit_config_field(&mut self) {
        self.input_buffer = self.config_field_value(self.config_field_idx);
        self.mode = Mode::EditingConfigField;
    }

    pub fn commit_config_field(&mut self) {
        let val = self.input_buffer.trim().to_string();
        match self.config_field_idx {
            0 => self.config.business_name = val,
            1 => self.config.directors = split_csv(&val),
            2 => self.config.internal_payees = split_csv(&val),
            3 => {
                self.config.vat_quarter_end_months = val
                    .split(',')
                    .filter_map(|s| s.trim().parse::<u32>().ok())
                    .collect();
            }
            _ => {}
        }
        self.mode = Mode::Normal;
        self.input_buffer.clear();
    }

    pub fn save_config(&mut self) {
        if let Some(parent) = self.config_path.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                self.status = Some((format!("Error creating directory: {e}"), true));
                return;
            }
        }
        match std::fs::write(&self.config_path, serialize_config(&self.config)) {
            Ok(_) => self.status = Some(("Config saved.".to_string(), false)),
            Err(e) => self.status = Some((format!("Save error: {e}"), true)),
        }
    }

    pub fn save_forecast(&mut self) {
        if let Some(parent) = self.forecast_path.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                self.status = Some((format!("Error creating directory: {e}"), true));
                return;
            }
        }
        match std::fs::write(&self.forecast_path, serialize_forecast(&self.forecast)) {
            Ok(_) => self.status = Some(("Forecast saved.".to_string(), false)),
            Err(e) => self.status = Some((format!("Save error: {e}"), true)),
        }
    }
}

fn split_csv(s: &str) -> Vec<String> {
    s.split(',')
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .collect()
}

pub fn serialize_config(config: &Config) -> String {
    let mut out = String::new();
    out += &format!("business_name = {:?}\n\n", config.business_name);
    if config.directors.is_empty() {
        out += "directors = []\n\n";
    } else {
        out += "directors = [\n";
        for d in &config.directors {
            out += &format!("    {:?},\n", d);
        }
        out += "]\n\n";
    }
    if config.internal_payees.is_empty() {
        out += "internal_payees = []\n\n";
    } else {
        out += "internal_payees = [\n";
        for p in &config.internal_payees {
            out += &format!("    {:?},\n", p);
        }
        out += "]\n\n";
    }
    out += &format!(
        "vat_quarter_end_months = [{}]\n",
        config
            .vat_quarter_end_months
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
    out
}

pub fn serialize_forecast(forecast: &Forecast) -> String {
    let mut out = String::new();
    for adj in &forecast.adjustments {
        out += "[[adjustments]]\n";
        out += &format!("description = {:?}\n", adj.description);
        let s = adj.amount.to_string();
        let amount_display = if s.contains('.') { s } else { format!("{}.00", s) };
        out += &format!("amount = {}\n", amount_display);
        out += &format!("includes_vat = {}\n", adj.includes_vat);
        out += &format!("type = {:?}\n", adj.kind);
        out += &format!("quarter_end = {:?}\n", adj.quarter_end);
        out += &format!("tax_year = {:?}\n", adj.tax_year);
        out += "\n";
    }
    out
}
