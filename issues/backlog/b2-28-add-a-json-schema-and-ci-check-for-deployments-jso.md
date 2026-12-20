---
id: b2-28
title: "Add a JSON schema and CI check for deployments.json"
labels: ci, help wanted
wave: 3
---

**Complexity:** Medium · **Estimated effort:** 2-3 h

## Context
`deployments.json` currently holds `TODO` placeholders and a note to fill it only after a verified deployment. Nothing stops a half-filled file from being committed.

## Work
1. Add `deployments.schema.json` that accepts either the all-`TODO` placeholder state or a complete record: contract ID (56-character Stellar contract address starting with `C`), token addresses, deployer account (`G...`), a 64-character hex transaction hash and an ISO-8601 `deployed_at`.
2. Add a CI step that validates the file against the schema (for example with `check-jsonschema`).
3. Document the format in the README deployment section.

## Acceptance criteria
- The current file passes.
- A file with some real values and some `TODO` values fails with a clear message.
