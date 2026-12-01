## Summary
<!-- Describe what this PR changes and why -->

## Checklist
- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --workspace --all-targets --locked -- -D warnings` passes
- [ ] `cargo test --workspace --locked` passes
- [ ] `cargo build --target wasm32-unknown-unknown --release --locked` succeeds
- [ ] Added/updated unit, integration, or property tests for behavior changes
- [ ] Updated rustdoc / markdown documentation where applicable
- [ ] Confirmed no secrets, `.env` values, or build artifacts are staged
