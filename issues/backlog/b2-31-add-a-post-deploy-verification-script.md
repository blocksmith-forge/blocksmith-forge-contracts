---
id: b2-31
title: "Add a post-deploy verification script"
labels: enhancement, help wanted
wave: 3
---

**Complexity:** Medium · **Estimated effort:** 3-4 h

## Context
After a deployment, a reviewer has no one-step way to confirm that the on-chain pool matches what `deployments.json` and the README claim.

## Work
Add `scripts/verify-deployment.sh` that reads `deployments.json`, queries the contract with read-only calls (`get_admin`, `get_fee_rate`, `get_paused`, `get_pool_info`; use simulation only, for example `--send=no`), and compares the admin, token addresses and default fee (`30`) with the recorded values. It should print each check and exit non-zero on any mismatch or on placeholder values.

## Acceptance criteria
- No transaction is ever submitted by the script.
- Clear output for pass, fail and "not yet deployed".
- Documented in the README.
