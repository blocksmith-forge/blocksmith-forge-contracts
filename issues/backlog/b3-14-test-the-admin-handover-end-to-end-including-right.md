---
id: b3-14
title: "Test the admin handover end to end, including rights of the old admin"
labels: tests, security
wave: 4
---

**Complexity:** Medium · **Estimated effort:** 3 h

## Context
Tests cover propose and accept separately. Nothing asserts that after `accept_admin` the previous admin loses `pause`, `set_fee_rate` and `propose_admin` rights while the new admin gains them.

## Work
1. Propose, accept, then assert old-admin calls return `NotAuthorized` (or fail auth) and new-admin calls succeed for `pause`, `unpause`, `set_fee_rate` and `propose_admin`.
2. Also assert that a pending proposal does not give the proposed address any rights before acceptance.

## Acceptance criteria
- Both directions are asserted for all four entrypoints.
- Events emitted by the handover are asserted.
