---
id: b1-20
title: "Enable the missing_docs lint for the amm_pool crate"
labels: ci, docs
wave: 2
difficulty: easy
effort: 2 h
---

## Context
`CONTRIBUTING.md` requires rustdoc on all public entrypoints, types, fields and errors, but nothing enforces it. A new public item without docs would pass CI.

## Work
1. Add `#![warn(missing_docs)]` to `contracts/amm_pool/src/lib.rs`. CI already runs clippy with `-D warnings`, so warnings fail the build.
2. Run `cargo clippy --workspace --all-targets --locked -- -D warnings`, and add a doc comment for every item it reports (public fields, enum variants, constants, modules).
3. Check that the contract-generated client items do not trigger the lint, and allow it narrowly with a comment if they do.

## Acceptance criteria
- Removing a doc comment from any public item fails clippy.
- No blanket `allow(missing_docs)` is added.
- `cargo test --workspace --locked` passes.
