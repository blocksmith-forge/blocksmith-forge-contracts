---
id: b3-30
title: "Check Markdown links in CI"
labels: ci, docs
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
The repo has many cross-linked Markdown files and a Pages site, but broken links are not detected.

## Work
1. Add a link-check job using `lychee` (pinned) over `*.md` and `docs/`, caching results and ignoring rate-limited hosts via a config file.
2. Fix every broken link it finds.

## Acceptance criteria
- The job passes on `main`.
- A deliberately broken link fails the job.
