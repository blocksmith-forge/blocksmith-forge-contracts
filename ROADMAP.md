# Roadmap

Milestones reflect the current grant scope and the open work documented in
[AUDIT.md](./AUDIT.md). Dates and external outcomes remain TODO until confirmed.

## M1 — Verifiable contract behavior

- [x] Checked arithmetic, slippage minima, deadlines, pause controls, and
  deterministic lifecycle/invariant tests.
- [x] Reproducible format, lint, test, Wasm build, and dependency checks in CI.
- [ ] Record real CI benchmark output and Soroban simulation read/write counts.
- [ ] Remove the RustSec exception only after the testutils dependency graph no
  longer requires it; do not broaden the production audit exception.

## M2 — Reproducible Testnet demonstration

- [x] Environment-driven Testnet deployment and interaction scripts.
- [ ] Run the scripts with a funded operator account and supported tokens.
- [ ] Record deployed pool/token addresses, transaction hashes, and an
  interaction transcript in `deployments.json` and the README.
- [ ] Confirm deployed-instance upgrade authority and document the result.

## M3 — Independent review and operational confidence

- [ ] Commission and publish the scope/date of an independent security review;
  findings and remediation status are TODO until that work is complete.
- [ ] Add Soroban simulation-based footprint and failure-path tests.
- [ ] Document supported token assumptions and operational recovery procedures.

## M4 — Protocol expansion decision

- [ ] Decide whether a factory and transferable LP shares are in scope.
- [ ] Publish a design and migration analysis before implementing either.
