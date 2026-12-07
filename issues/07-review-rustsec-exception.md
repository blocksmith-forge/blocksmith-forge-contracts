# Draft: Remove the native testutils RustSec exception when possible

**Labels:** `security`, `help wanted`

## Context

The production Wasm dependency audit currently ignores `RUSTSEC-2026-0387`
because the affected testutils-only dependency is absent from the Wasm graph.
The full-lock native testutils findings are documented in `SECURITY.md`.

## Work

Investigate upstream fixes or dependency updates that remove the advisory from
the native test graph. Keep the existing narrow production-target audit until
the dependency graph changes.

## Acceptance criteria

- Remove the ignore only when the affected dependency is no longer present or a
  reviewed replacement is in place.
- Run production and native dependency audits and report results separately.
- Do not broaden or silently suppress advisory exceptions.
