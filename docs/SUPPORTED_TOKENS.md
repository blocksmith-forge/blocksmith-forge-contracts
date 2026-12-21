# Supported Token Behavior and Transfer Semantics

This document specifies the token contract assumptions, tested behaviors, and
explicitly unsupported token patterns for `AMMPool`
([`contracts/amm_pool/src/lib.rs`](../contracts/amm_pool/src/lib.rs)).

## Expected Token Transfer Semantics

`AMMPool` interacts with `token_a` and `token_b` exclusively through
`soroban_sdk::token::TokenClient::transfer(&from, &to, &amount)`.

1. **Exact nominal transfer accounting (no balance-delta checks):**
   `AMMPool` updates `reserve_a` and `reserve_b` using the exact nominal
   `amount` passed to `TokenClient::transfer`, following
   checks-effects-interactions (CEI) ordering. It does **not** query
   `TokenClient::balance` before and after a transfer to measure received
   amounts.
2. **Authorization semantics:**
   - Inbound transfers (`add_liquidity`, `swap_exact_tokens_for_tokens`)
     require caller authorization (`provider.require_auth()` /
     `trader.require_auth()`) on the pool entrypoint and rely on the token
     contract enforcing `from.require_auth()` for the same actor.
   - Outbound transfers (`remove_liquidity`, `swap_exact_tokens_for_tokens`)
     pass `env.current_contract_address()` as `from`, which Soroban authorizes
     for the executing pool contract.
3. **Atomic rollback on transfer failure:**
   If a token contract panics or aborts during `TokenClient::transfer` (for
   example, due to insufficient balance, missing authorization, or a contract
   error), the Soroban host reverts the entire transaction—including pool
   reserve updates, LP position changes, and the temporary reentrancy lock.
4. **Raw `i128` base-unit accounting:**
   `AMMPool` never calls `decimals()`, `name()`, or `symbol()`. All reserves,
   quotes, `MINIMUM_LIQUIDITY` (`1_000`), and minimum slippage bounds operate on
   raw `i128` base units. Integrators must handle decimal scaling off-chain.
5. **Initialization checks:**
   `initialize(token_a, token_b, admin)` verifies only that `token_a != token_b`
   (`ContractError::InvalidTokenPair`). It does not probe `token_a` or
   `token_b` on-chain to verify SEP-41 conformance.

## Behavior Matrix: Tested vs. Untested Assumptions

| Category | Behavior / Scenario | Status | Evidence / Reference |
| --- | --- | --- | --- |
| **Tested & Supported** | Stellar Asset Contract (SAC) pairs across full add/swap/remove lifecycle and token conservation | Tested | `test_full_user_flow_lifecycle_and_token_conservation` in `contracts/amm_pool/tests/integration.rs` |
| **Tested & Supported** | Standard SEP-41-compatible custom token pairs and mixed SAC + SEP-41 pairs | Tested | `test_mixed_sac_and_sep41_token_pair_full_lifecycle`, `test_sep41_token_pair_swap_quote_matches_execution_and_rejects_unknown_token` in `contracts/amm_pool/tests/token_behavior.rs` |
| **Tested & Supported** | Atomic state rollback when a token transfer panics or sender balance is insufficient | Tested | `test_failing_token_transfer_rolls_back_pool_state_atomically`, `test_insufficient_sender_balance_rolls_back_without_corrupting_reserves` in `contracts/amm_pool/tests/token_behavior.rs` |
| **Tested & Supported** | Rejection of identical token pair at initialization and unknown `token_in` on swap/quote | Tested | `test::admin::test_initialize_rejects_double_init_and_identical_pair` in `contracts/amm_pool/src/test/admin.rs`; `test_sep41_token_pair_swap_quote_matches_execution_and_rejects_unknown_token` in `contracts/amm_pool/tests/token_behavior.rs` |
| **Tested & Supported** | Reentrant token callback rejection during `transfer` | Tested | `test::storage::test_reentrancy_guard_blocks_callback` in `contracts/amm_pool/src/test/storage.rs` |
| **Tested & Supported** | Direct token transfers (donations) to the pool address do not alter `reserve_a`/`reserve_b` or share pricing | Tested | `test_direct_token_transfer_does_not_change_pool_accounting` in `contracts/amm_pool/tests/integration.rs`; `test_first_depositor_share_inflation_via_direct_transfer_is_not_profitable` in `contracts/amm_pool/tests/share_inflation.rs` |
| **Tested & Unsupported** | Fee-on-transfer tokens (recipient receives less than `amount`) | Unsupported (causes reserve divergence & withdrawal insolvency) | `test_unsupported_fee_on_transfer_token_causes_reserve_divergence_and_withdrawal_failure` in `contracts/amm_pool/tests/token_behavior.rs` |
| **Tested & Unsupported** | Rebasing tokens (balances change outside `transfer`) | Unsupported (positive rebase strands surplus; negative rebase causes withdrawal insolvency) | `test_unsupported_rebasing_token_causes_balance_reserve_divergence` in `contracts/amm_pool/tests/token_behavior.rs` |
| **Untested Assumptions** | Live Stellar Testnet/Mainnet SAC issuer flags (`AUTH_REQUIRED`, `AUTH_REVOCABLE`, `AUTH_CLAWBACK_ENABLED`), trustline limits, or mid-lifetime freezes/clawbacks | Untested external assumption | Rely on issuer/asset configuration off-chain |
| **Untested Assumptions** | Arbitrary third-party SEP-41 contracts (upgradeable, pausable, denylist/allowlist, custom transfer hooks) | Untested external assumption | Passing tests with minimal mocks does not imply compatibility with arbitrary token contracts |
| **Untested Assumptions** | Token metadata (`decimals`, `name`, `symbol`) and off-chain UI/router decimal scaling | Untested external assumption | Off-chain responsibility |

## Policy on Newly Supported Token Behaviors

No non-standard token behavior (such as fee-on-transfer, rebasing, or
hook-based tokens) is currently supported. Any future change that adds support
for non-standard token semantics must include:

1. An update to the threat model and trust assumptions in
   [SECURITY.md](../SECURITY.md).
2. A full reserve, share-pricing, and rounding accounting review covering
   deposits, swaps, withdrawals, and `MINIMUM_LIQUIDITY`.
