# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Read-only `get_pending_admin` entrypoint that returns the proposed administrator or `PendingAdminNotSet` when no transfer is pending.
- Ledger deadlines and token-amount minimums for swap, liquidity addition, and liquidity removal.
- Two-step administrator transfer and a pause state that blocks deposits and swaps while keeping withdrawals available.
- Focused coverage for the new controls and safety invariants.
- Cargo deny policy and weekly Dependabot updates for Cargo and GitHub Actions.
- Repeat-safe, environment-configured Testnet scripts and refreshed security/release documentation.
- Added nightly CI, CodeQL, release-please, stale issue handling, PR labeling, and CODEOWNERS.
- Added a Testnet demo wrapper, generated benchmark documentation, deployment TODO manifest, roadmap, support guide, Pages workflow, and issue drafts.

## [0.1.0] - TODO (release date)

Prepared release entry. Verify CI, coverage, dependency policy, deployment, and release metadata before publishing.
