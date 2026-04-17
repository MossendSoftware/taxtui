# tax-tui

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
