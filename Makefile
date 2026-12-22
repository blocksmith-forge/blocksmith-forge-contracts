.PHONY: build test fmt fmt-fix lint coverage audit deny bench api-docs shell docs check clean demo deploy-testnet interact-testnet demo-testnet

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
	cargo llvm-cov --workspace --locked --lcov --output-path lcov.info
	cargo llvm-cov report --summary-only --fail-under-lines 90

audit:
	cargo audit --target-arch wasm32 --ignore RUSTSEC-2026-0387

deny:
	cargo deny --target $(WASM_TARGET) --exclude-dev check

bench:
	BENCHMARK_REPORT_PATH="$(CURDIR)/target/benchmark-report/benchmark-report.md" cargo test -p amm_pool --test benchmark --locked -- --ignored --nocapture

api-docs:
	python3 scripts/check-api-reference.py

shell:
	git ls-files -z 'scripts/*.sh' | xargs -0 -n1 bash -n
	git ls-files -z 'scripts/*.sh' | xargs -0 shellcheck
	pipx run --spec 'check-jsonschema[format]' check-jsonschema --schemafile deployments.schema.json deployments.json

docs:
	npx markdownlint-cli2 '**/*.md' '!target/**'
	lychee --config lychee.toml --verbose --no-progress '**/*.md'

check: fmt lint test build

# Exercise create-pool, add, swap, remove, and token-conservation behavior locally.
demo:
	cargo test -p amm_pool --test integration test_full_user_flow_lifecycle_and_token_conservation --locked -- --nocapture

clean:
	cargo clean

deploy-testnet:
	./scripts/deploy-testnet.sh

interact-testnet:
	./scripts/interact-testnet.sh

demo-testnet:
	./scripts/demo-testnet.sh
