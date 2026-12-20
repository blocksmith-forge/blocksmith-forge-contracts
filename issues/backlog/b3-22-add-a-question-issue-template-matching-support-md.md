---
id: b3-22
title: "Add a question issue template matching SUPPORT.md"
labels: docs, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 1 h

## Context
`SUPPORT.md` tells users to open an issue with the `question` label, but blank issues are disabled and only bug and feature templates exist.

## Work
1. Add `.github/ISSUE_TEMPLATE/question.md` that applies the `question` label.
2. Make sure the label exists in the label list documented in `CONTRIBUTING.md`.
3. Make the `config.yml` contact links and `SUPPORT.md` consistent.

## Acceptance criteria
- A user can file a question from the New Issue page.
- `SUPPORT.md` describes only paths that exist.
