# Contributing to Blocksmith-Forge Contracts

Thank you for contributing! Please follow these guidelines to keep the contracts safe, deterministic, and easy to review. If you are new to AMMs or Soroban terminology used in this repository, see the [Contributor Glossary](docs/GLOSSARY.md).

## Choosing and claiming an issue

Comment on the issue with your approach and wait for a maintainer to assign it
before starting. If several people volunteer, the maintainer selects an assignee.
Check the assignee field before opening a competing PR. Ask for clarification in
the same thread, including the expected behavior and any examples in question.

**Proposed timing pending maintainer confirmation.** After seven days from
assignment without a linked PR, maintainers may release the claim. If you need
more time, post a progress update and request an extension before then. Link
your PR by putting `Closes #N` in its description for each issue it resolves.

The canonical list of labels (name, colour, description) lives in
[`.github/labels.yml`](.github/labels.yml). Prefer those names on issues and PRs;
PR path labels are applied by [`.github/labeler.yml`](.github/labeler.yml).


| Label | Meaning |
| --- | --- |
| `good first issue` | A scoped task suitable for a first contribution. |
| `help wanted` | Maintainers welcome contributors. |
| `bug` | Existing behavior needs correction. |
| `enhancement` | New functionality or an improvement. |
| `documentation`, `docs` | Guides, examples or reference documentation. |
| `tests` | Test coverage or test infrastructure. |
| `scripts` | Changes under `scripts/`. |
| `ci` | Continuous integration and automated checks. |
| `security` | Security review or hardening. Follow SECURITY.md for private reports. |
| `dependencies` | Dependency changes. |
| `github_actions` | GitHub Actions workflow dependencies. |
| `rust` | Rust code or ecosystem updates. |
| `complexity:low`, `complexity:medium`, `complexity:high` | Estimated implementation difficulty, from small changes to substantial work. |
| `Stellar Wave` | Work tracked in the Stellar Wave program. |
| `question` | A request for guidance or clarification. |
| `duplicate` | Another issue already tracks this work. |
| `invalid` | The report does not describe an actionable issue. |
| `wontfix` | Maintainers have declined the change. |

The stale workflow (`.github/workflows/stale.yml`) marks issues stale after 90
days without activity and closes them 30 days later. Issues labelled `pinned`,
`security`, `help wanted` or `good first issue` are exempt, so open invitations
to contributors are not closed for inactivity. A manual run of the workflow
defaults to `debug-only`, which only logs what it would do.

## Development Workflow

1. Fork the repository and create a branch from `main` (e.g., `fix/swap-rounding`, `feat/factory`).
2. Ensure the pinned Rust toolchain from `rust-toolchain.toml` is installed:
   ```bash
   rustup show
   ```
3. Make focused, minimal changes and include unit + integration tests for any modified behavior.
4. Run all local checks before opening a PR:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets --locked -- -D warnings
   cargo test --workspace --locked
   cargo build --target wasm32-unknown-unknown --release --locked
   ```
   (Or run `just check` / `make check`.)

The other CI jobs can be run locally too. Each target works with both `make` and `just`:

| Target | CI job | Requires |
| --- | --- | --- |
| `coverage` | Coverage | `cargo-llvm-cov` |
| `audit` | Dependency Audit | `cargo-audit` |
| `deny` | Dependency Policy | `cargo-deny` |
| `bench` | Contract Benchmarks | |
| `api-docs` | API Reference Check | `python3` |
| `shell` | Shell Scripts | `shellcheck`, `pipx` |
| `docs` | Docs Lint & Links | `npx`, `lychee` |

## Documentation Checks

Pull requests automatically run Markdown linting and link checking in the `Docs Lint & Links` CI job (`.github/workflows/ci.yml`):

- **Markdown lint**: configured in [`.markdownlint.json`](.markdownlint.json) and checked with `markdownlint-cli2`.
- **Link checking**: configured in [`lychee.toml`](lychee.toml) and checked with `lychee`.

You can run both checks locally with `make docs` or `just docs` if you have the tools installed:

```bash
npx markdownlint-cli2 "**/*.md" "!target/**"
lychee --config lychee.toml --verbose --no-progress "**/*.md"
```

## Shell Script Checks

The `Shell Scripts` CI job runs `bash -n` and [ShellCheck](https://www.shellcheck.net/) on every script in `scripts/*.sh`. ShellCheck is pinned to the version and SHA-256 in `.github/workflows/ci.yml`. The job only parses the scripts; it never runs them against a network. To run the same checks locally, use `make shell` or `just shell`, or:

```bash
for f in scripts/*.sh; do bash -n "$f"; done
shellcheck scripts/*.sh
```

## Pinned GitHub Actions

Every `uses:` reference in `.github/workflows/` is pinned to a full commit SHA, with the release it came from in a trailing comment:

```yaml
- uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
```

Dependabot (`.github/dependabot.yml`) opens weekly update PRs for these pins and updates the SHA and the version comment together. When adding or bumping an action by hand, resolve the SHA from the upstream repository's release tag (for example `gh api repos/actions/checkout/commits/v7.0.1 --jq .sha`) rather than copying it from another project.

## Dependency Updates

Dependabot (`.github/dependabot.yml`) checks for updates weekly. GitHub Actions
updates arrive together in one `ci(deps)` PR, and Cargo minor and patch updates
in one `chore(deps)` PR. Cargo major updates still open one PR per dependency.

`soroban-sdk` is pinned exactly in the workspace `Cargo.toml` and Dependabot
ignores its major versions. A major SDK upgrade changes the Wasm target, test
APIs and the matching `stellar-cli`, so it is done as a planned migration in its
own PR: evaluate it first (see `docs/SOROBAN_SDK_30_MIGRATION.md`), then update
the pin, toolchain, scripts and docs together and rerun the full CI and
benchmarks.

## Repository protection recommendations

Configure branch protection (or a ruleset) for `main` to require the complete CI workflow to pass and at least one approving review before merge. Require branches to be up to date if that matches the repository's merge policy. These are recommendations; repository settings have not been inspected or changed here.

The GitHub Actions workflows also include nightly CI, CodeQL scanning,
release-please, stale-issue handling, and PR labeling. Confirm the required
checks and workflow permissions in repository settings before enabling merges.

## Commit Style

We use [Conventional Commits](https://www.conventionalcommits.org/):

- `feat(scope): ...` — new contract capability or tooling
- `fix(scope): ...` — bug or security fix
- `test(scope): ...` — new or updated tests
- `docs(scope): ...` — documentation updates
- `ci(scope): ...` / `chore(scope): ...` — CI, build, or maintenance

## Releases

Releases are automated with [release-please](https://github.com/googleapis/release-please) and driven by [Conventional Commits](#commit-style). The configuration is in [`release-please-config.json`](release-please-config.json), the last released version is tracked in [`.release-please-manifest.json`](.release-please-manifest.json), and the workflow is [`.github/workflows/release-please.yml`](.github/workflows/release-please.yml). The single package is the root Rust crate `amm_pool` (`"release-type": "rust"`).

### How commit types map to version bumps

Release-please reads the commits on `main` since the previous release and picks the largest applicable bump:

| Commit on `main` | Version bump |
| --- | --- |
| Breaking change (`!` after the type or a `BREAKING CHANGE:` footer) | Major (`0.1.0` -> `1.0.0`) |
| `feat(scope): ...` | Minor (`0.1.0` -> `0.2.0`) |
| `fix(scope): ...`, `perf(scope): ...`, `revert(scope): ...` | Patch (`0.1.0` -> `0.1.1`) |
| `docs`, `test`, `ci`, `chore`, `refactor`, `style`, `build` | No release on their own; hidden from the changelog by default |

`release-please-config.json` currently sets `"release-as": "0.1.0"` for the root package. While that override is present, release-please targets version `0.1.0` regardless of the computed bump above. Update or remove `release-as` after the `0.1.0` release is cut so normal Conventional Commit versioning takes over. The default `bumpMinorPreMajor` option is not enabled, so a breaking change requests a major bump even while the version is below `1.0.0`.

### How the release PR is created and merged

1. Merge regular pull requests into `main` with Conventional Commit titles.
2. The `Release Please` workflow runs on every push to `main`. It uses `googleapis/release-please-action` with `release-please-config.json` and `.release-please-manifest.json` and has `contents: write` and `pull-requests: write` permissions.
3. When there are user-facing changes since the last release, the action opens or updates a release PR on `main` containing the version bump, the `CHANGELOG.md` update, and the updated `.release-please-manifest.json` (plus the Cargo version files handled by release-please's `rust` strategy). It does not push the release commit directly to `main`.
4. A maintainer with write access reviews and merges the release PR after CI passes. Contributors do not merge release PRs. The workflow uses the default `GITHUB_TOKEN`, and workflow runs triggered by that token do not start new workflow runs, so automatic CI may not run on the release PR; run the local checks (`just check`) before approving if needed.
5. Merging the release PR triggers the workflow again. Release-please then creates the git tag (for example `v0.1.0`) and a GitHub Release whose notes are taken from the new changelog section.

The `contractmeta!` version string in `contracts/amm_pool/src/lib.rs` is a literal and is not managed by release-please. On the release PR, update that literal to match the new version before merging; see [`docs/RELEASE_PROFILE_METADATA_AND_EVENT_RESERVES.md`](docs/RELEASE_PROFILE_METADATA_AND_EVENT_RESERVES.md) for the version locations that must match.

### What the changelog contains

Release-please updates `CHANGELOG.md` for each version using the Conventional Commit history since the previous release. The generated section lists user-facing changes under their commit types (`Features` for `feat`, `Bug Fixes` for `fix`, `Performance Improvements` for `perf`, `Reverts` for `revert`), calls out breaking changes separately, and links commits and referenced issues. Types such as `docs`, `test`, `ci`, `chore`, `refactor`, `style`, and `build` are hidden from the generated changelog by default. Keep PR titles accurate so the generated notes are useful.

### What a release does and does not publish

The workflow only runs `release-please-action`. A release therefore:

- creates the version bump commit, tag, and GitHub Release, and updates `CHANGELOG.md` and `.release-please-manifest.json` through the release PR, and
- does **not** build or attach `amm_pool.wasm` or any other build artifact to the GitHub Release, publish the crate to crates.io, or deploy the contract to Testnet or Mainnet.

CI's `Build Wasm` job in `.github/workflows/ci.yml` compiles `target/wasm32-unknown-unknown/release/amm_pool.wasm` and enforces the size budget, but it does not upload the file as a release asset. Deployments are separate manual steps covered by [`docs/DEPLOYMENT_PROVENANCE.md`](docs/DEPLOYMENT_PROVENANCE.md) and, if needed, build the Wasm locally with `cargo build --target wasm32-unknown-unknown --release --locked`.

### Release checklist for maintainers

1. Confirm the intended changes are merged to `main` with Conventional Commit messages.
2. Wait for the `Release Please` workflow, or re-run it, and open the release PR.
3. Check that the proposed version matches the commit types and any `release-as` override.
4. Update the `contractmeta!` version literal in `contracts/amm_pool/src/lib.rs` if it differs from the proposed version.
5. Review the `CHANGELOG.md` entry and run `just check` (or the commands in [Development Workflow](#development-workflow)).
6. Merge the release PR as a maintainer and confirm the workflow creates the expected tag and GitHub Release.
7. If a release should ship a Wasm artifact or deployment, handle that separately; the release workflow does not do it automatically.

## Security Expectations

- All public entrypoints, types, fields, and errors must have rustdoc comments.
- Never use `unwrap()` or `panic!` on untrusted user inputs in contract code; return `ContractError`.
  This is enforced: `contracts/amm_pool/src/lib.rs` denies `clippy::unwrap_used`,
  `clippy::expect_used` and `clippy::panic` outside `cfg(test)`, and CI runs
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, so a new `unwrap()`,
  `expect()` or `panic!` in contract code fails the build. Tests may still use them.
- `unsafe` code is forbidden (`#![forbid(unsafe_code)]`).
- `math.rs` warns on `clippy::arithmetic_side_effects` (an error in CI). Use the checked helpers;
  if a plain operator is provably safe, add a scoped `#[allow(clippy::arithmetic_side_effects)]`
  with a comment explaining why it cannot overflow, underflow or divide by zero.
- Keep state mutations before external `TokenClient` calls (Checks-Effects-Interactions).
- Never commit `.env` files, secret keys, or build artifacts (`target/`, `*.wasm`).
