---
id: b1-15
title: "Add --dry-run to the testnet scripts and --help to interact and demo"
labels: enhancement, good first issue
wave: 2
difficulty: easy
effort: 2-3 h
---

## Context
`scripts/deploy-testnet.sh` already prints usage with `--help`, but `interact-testnet.sh` and `demo-testnet.sh` do not, and none of the three can show what they would do without sending transactions. A mistyped variable can lead to a real deployment or swap.

## Work
1. Add `-h|--help` to `interact-testnet.sh` and `demo-testnet.sh`, in the same style as `deploy-testnet.sh`, listing every environment variable the script reads and its default.
2. Add `--dry-run` to all three scripts. In dry-run mode the script validates its configuration, prints each `stellar` command it would run (with secrets masked), and exits 0 without any network call and without writing marker files or `deployments.json`.
3. Mention both flags in the README scripts section.

## Acceptance criteria
- `--dry-run` with a valid configuration exits 0 offline and changes no files.
- `--dry-run` with a missing required variable exits non-zero with a clear message.
- `--help` works for all three scripts and runs `shellcheck` clean.
