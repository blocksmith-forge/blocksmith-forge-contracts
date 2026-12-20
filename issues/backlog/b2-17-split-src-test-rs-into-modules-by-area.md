---
id: b2-17
title: "Split src/test.rs into modules by area"
labels: tests, good first issue
wave: 3
---

**Complexity:** Low · **Estimated effort:** 2-3 h

## Context
`contracts/amm_pool/src/test.rs` is a single file of more than 1,100 lines covering initialization, admin, liquidity, swaps, storage and math. Finding and reviewing tests is slow, and merge conflicts are likely when several contributors add tests.

## Work
Turn it into `src/test/mod.rs` (holding `TestContext` and shared helpers) plus submodules such as `admin.rs`, `liquidity.rs`, `swap.rs`, `storage.rs` and `math.rs`. Do not change any test body. Check where `SECURITY.md`, `REVIEW_CHECKLIST.md` and the docs refer to test names, because the module path will change in test output, and update those references.

## Acceptance criteria
- The same number of tests run and pass before and after.
- `cargo fmt` and clippy pass.
- Documentation references to tests still resolve.
