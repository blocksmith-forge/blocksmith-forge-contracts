.PHONY: build test fmt lint coverage audit check clean deploy-testnet interact-testnet

WASM_TARGET := wasm32-unknown-unknown

build:
	cargo build --target $(WASM_TARGET) --release --locked

test:
	cargo test --workspace --locked

fmt:
	cargo fmt --all -- --check

fmt-fix:
	cargo fmt --all

lint:
	cargo clippy --workspace --all-targets --locked -- -D warnings

coverage:
	cargo llvm-cov --workspace --locked --summary-only

audit:
	cargo audit

check: fmt lint test build

clean:
	cargo clean

deploy-testnet:
	./scripts/deploy-testnet.sh

interact-testnet:
	./scripts/interact-testnet.sh
