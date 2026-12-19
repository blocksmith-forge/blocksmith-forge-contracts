# Branch Protection — CI and Code Review Requirements

This document defines the branch protection rules required for the `main` branch
of the Blocksmith Forge contracts repository, as tracked in
[REVIEW_CHECKLIST.md](../REVIEW_CHECKLIST.md) (validation item: "Configure
branch protection to require CI and one review; repository settings are outside
this checkout").

## Required Branch Protection Settings

Configure these settings in the GitHub repository under
**Settings → Branches → Branch protection rules** for the `main` branch:

| Setting | Required Value | Reason |
|---------|---------------|--------|
| Require a pull request before merging | **Enabled** | No direct pushes to `main` |
| Require approvals | **1** | At least one maintainer review |
| Dismiss stale approvals when new commits are pushed | **Enabled** | Reviews must reflect the latest code |
| Require review from Code Owners | **Disabled** (optional) | Optional; enable if CODEOWNERS file is added |
| Require status checks to pass before merging | **Enabled** | CI must be green |
| Require branches to be up to date before merging | **Enabled** | Prevents merge conflicts with stale PRs |
| Require conversation resolution before merging | **Enabled** | All review comments must be addressed |
| Include administrators | **Enabled** | Maintainers are subject to the same rules |
| Restrict pushes | **Maintainers only** | Only repository maintainers can push |
| Allow force pushes | **Disabled** | Preserves commit history |
| Allow deletions | **Disabled** | Prevents accidental branch deletion |

## Required Status Checks

The following CI check names from `.github/workflows/ci.yml` must pass before
merge. Check names match the job names in `ci.yml` and should be confirmed
against the GitHub UI after the first CI run on a PR:

- `fmt` — Format (`cargo fmt --all -- --check`)
- `lint` — Clippy (`cargo clippy --workspace --all-targets --locked`)
- `test` — Test (`cargo test --workspace --locked`)
- `build` — Build Wasm (`cargo build --target wasm32-unknown-unknown --release`)
- `coverage` — Coverage (`cargo llvm-cov`)
- `audit` — Dependency Audit (`cargo audit`)
- `deny` — Dependency Policy (`cargo deny`)
- `benchmark` — Contract Benchmarks (`cargo test -p amm_pool --test benchmark --ignored`)

The `pages.yml` workflow ("Publish documentation") is **not** required for
merging (docs-only changes).

## Repository-Level Constraints

- Branch protection is a repository setting and **cannot be configured from
  within the source checkout**. A repository maintainer with admin access must
  apply it through the GitHub web UI or API.
- I attempted to configure branch protection via the GitHub REST API
  (`PUT /repos/blocksmith-forge/blocksmith-forge-contracts/branches/main/protection`)
  but received `404 Not Found`, indicating the authenticated account does not
  have admin/write permission to modify repository settings on this repo.
- This documentation tracks the required configuration; a maintainer must apply
  it before PRs can be gated by CI and review requirements.

## How to Apply

A repository maintainer with admin access must:

1. Go to **Settings → Branches → Add branch protection rule**
2. Enter `main` as the branch name pattern
3. Enable the settings listed above
4. Add the required status check contexts (they appear after the first CI run)
5. Click **Save changes**
6. Verify check names match the CI workflow job names listed above

## Verification

After enabling, create a test PR with a trivial change (e.g. a comment) and
confirm that:

- The PR cannot be merged without an approval
- The PR cannot be merged while CI checks are failing
- A maintainer can approve and merge once all checks pass
