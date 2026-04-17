CSV ?= data/ledger.csv

.PHONY: run
run:
	cargo run -- $(CSV)

.PHONY: add
add:
ifndef LEDGER
	$(error LEDGER is required: make add LEDGER=path/to/file.csv)
endif
	cargo run -- add $(LEDGER)

.PHONY: install
install:
	cargo install --path .
