# TaxTUI

A terminal-based financial dashboard for UK limited companies. Built in Rust with [Ratatui](https://ratatui.rs/).

Parses Monzo business account CSV exports and displays income, expenses, VAT, and corporation tax estimates in a fast, keyboard-driven interface. No cloud, no subscriptions — just your bank data and your terminal.

```
╭─ Tax TUI — Acme Ltd ────────────────────────────────────────────────────────╮
│  Dashboard  │  Expenses  │  VAT  │  Forecast          Tab/←→ switch  q quit │
│─────────────────────────────────────────────────────────────────────────────│
│ ┌ Gross Revenue (inc VAT) ┐ ┌ Net Revenue (ex VAT) ┐ ┌ Director Loans In ┐ │
│ │  £132,000.00            │ │  £110,000.00          │ │  £0.00            │ │
│ └─────────────────────────┘ └──────────────────────┘ └───────────────────┘ │
╰─────────────────────────────────────────────────────────────────────────────╯
```

## Screenshots

**Dashboard** — income/expense summary, YTD P&L, and full-year forecast

![Dashboard](data/demo/1.png)

**Expenses** — outgoings grouped by payee with type classification

![Expenses](data/demo/2.png)

**VAT** — quarter-by-quarter VAT breakdown with paid/outstanding status

![VAT](data/demo/3.png)

**Forecast** — projected P&L for the current and next tax year, plus next VAT bill estimate

![Forecast](data/demo/4.png)

**Config editor** — set business name, directors, internal payees, and VAT stagger group

![Config editor](data/demo/5.png)

**Forecast editor** — add, edit, and delete projected revenue and expense adjustments

![Forecast editor](data/demo/6.png)

## Install

```bash
git clone https://github.com/youruser/tax-tui
cd tax-tui
make install
```

This builds and installs `taxtui` to `~/.cargo/bin/`, which should already be on your `$PATH`.

## Usage

### Set your ledger

Export a CSV from your Monzo business account, then set it as the default ledger:

```bash
taxtui add ~/Downloads/monzo_export.csv
```

This copies the file to `~/.local/share/taxtui/ledger.csv`.

### Configure

```bash
taxtui config
```

Opens a TUI editor with two tabs:

- **Config** — set your business name, director names, internal payees to exclude, and VAT stagger group
- **Forecast** — add, edit, and delete projected revenue/expense adjustments

Press `s` to save on either tab. Changes are written to `~/.local/share/taxtui/config.toml` and `~/.local/share/taxtui/forecast.toml`.

### Run the dashboard

```bash
taxtui
```

Or with an explicit CSV path (one-off, does not change the default):

```bash
taxtui run path/to/export.csv
```

## Dashboard tabs

| Tab | Contents |
|-----|----------|
| **Dashboard** | Income/expense summary, YTD P&L, and full-year forecast P&L |
| **Expenses** | Expenses grouped by payee with type classification |
| **VAT** | Quarter-by-quarter VAT breakdown |
| **Forecast** | Projected P&L by tax year and next VAT bill estimate |

## Navigation

| Key | Action |
|-----|--------|
| `Tab` / `→` | Next tab |
| `Shift+Tab` / `←` | Previous tab |
| `j` / `↓` | Scroll down (Expenses, VAT tabs) |
| `k` / `↑` | Scroll up |
| `q` | Quit |

## Tax assumptions

- All client invoices include 20% VAT (standard rate)
- No input VAT is reclaimed on expenses
- Corporation tax: 19% on profits ≤ £50k, 26.5% marginal on £50k–£250k, 25% above £250k
- Completed VAT quarters are assumed fully paid
- Corp tax year ends 31 March

## Contributing

### Prerequisites

- Rust (stable toolchain) — install via [rustup](https://rustup.rs/)
- A Monzo business account CSV export, or use the sample at `data/ledger.csv`

### Running locally

```bash
# Run against the sample ledger
make run

# Run against your own CSV
make run CSV=path/to/export.csv
```

### Project structure

```
src/
  main.rs          # CLI entry point (clap)
  app.rs           # App state and tab logic
  ui.rs            # Top-level Ratatui layout
  event.rs         # Input event loop
  data/
    ledger.rs      # CSV parsing and ledger loading
    transaction.rs # Transaction types and classification
    config.rs      # config.toml and forecast.toml parsing
    forecast.rs    # Forecast calculations
    vat.rs         # VAT quarter aggregation
  editor/
    app.rs         # Config editor state
    ui.rs          # Config editor layout
    event.rs       # Config editor input handling
```

### Tests

```bash
cargo test
```

Tests live alongside their modules. The main coverage is in `src/data/transaction.rs` — transaction parsing and classification logic.

### Adding a new transaction type

Transaction classification lives in `src/data/transaction.rs`. Add a new variant to `IncomeKind` or `ExpenseKind`, update the `classify_*` functions, and add a corresponding test case.

### Code style

Standard `rustfmt` formatting — run `cargo fmt` before committing. Lint with `cargo clippy`.

### Creating a PR

1. Create a branch off master `$USERNAME-what-the-change-is`
2. Make changes on the branch
3. Submit a PR to master
