---
id: b3-31
title: "Publish generated rustdoc to GitHub Pages"
labels: ci, docs
wave: 4
---

**Complexity:** Medium · **Estimated effort:** 3 h

## Context
API docs are only available by running `cargo doc` locally.

## Work
1. Extend `pages.yml` to run `cargo doc --no-deps` for `amm_pool` and publish it under `/api/` on the Pages site.
2. Link it from `docs/index.md` and the README.

## Acceptance criteria
- The `/api/` path serves the docs after a `main` build.
- The Pages job still passes when rustdoc has warnings denied.
