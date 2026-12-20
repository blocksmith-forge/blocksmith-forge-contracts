---
id: b3-24
title: "Add a Jekyll config and publish the root docs on GitHub Pages"
labels: docs
wave: 4
---

**Complexity:** Medium · **Estimated effort:** 3 h

## Context
`pages.yml` builds `./docs`, but `docs/` has no `_config.yml`, and `docs/index.md` links `ARCHITECTURE`, `SECURITY` and `ROADMAP` to GitHub blob URLs instead of site pages.

## Work
1. Add `docs/_config.yml` with title, description, theme and `baseurl`.
2. Publish ARCHITECTURE, SECURITY and ROADMAP as site pages (copy at build time in `pages.yml` so the root files stay the source of truth).
3. Update `docs/index.md` links to the site paths.

## Acceptance criteria
- The Pages build passes and the three pages render.
- Links on the index resolve on the built site.
