CSV      ?= data/ledger.csv
DEMO_DIR := data/demo

.PHONY: run
run:
	cargo run -- $(CSV)

.PHONY: demo
demo:
	cargo run -- run $(DEMO_DIR)/ledger.csv

.PHONY: dconfig
dconfig:
	cargo run -- config --data-dir $(DEMO_DIR)

.PHONY: add
add:
ifndef LEDGER
	$(error LEDGER is required: make add LEDGER=path/to/file.csv)
endif
	cargo run -- add $(LEDGER)

.PHONY: install
install:
	cargo install --path .
