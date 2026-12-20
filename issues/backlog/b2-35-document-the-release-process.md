---
id: b2-35
title: "Document the release process"
labels: docs, good first issue
wave: 3
---

**Complexity:** Low · **Estimated effort:** 1-2 h

## Context
The repository uses release-please (`release-please-config.json`, `.release-please-manifest.json`, `.github/workflows/release-please.yml`) and Conventional Commits, but no document explains how a release happens or what it contains.

## Work
Add a "Releases" section to `CONTRIBUTING.md` covering: how commit types map to version bumps, how the release PR is created and who merges it, what the changelog contains, and what a release does and does not publish (for example whether the Wasm is attached). Keep claims to what the configuration actually does.

## Acceptance criteria
- A new maintainer can cut a release by following the section.
- Statements match the workflow and config files.
