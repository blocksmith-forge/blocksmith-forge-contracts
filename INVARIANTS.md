# Pool accounting invariants

This inventory maps accounting properties to assertions in the current test
suite. A test mapping records bounded evidence, not a formal proof or an audit.
See [SECURITY.md](SECURITY.md) for the threat model and
[ARCHITECTURE.md](ARCHITECTURE.md) for the formulas and storage layout.

## Scope and notation

- `A = reserve_a`, `B = reserve_b`, `S = lp_token_supply`, and `k = A * B`.
- `L = MINIMUM_LIQUIDITY = 1_000`; `MAX_FEE_BPS = 1_000` (10%). Constants
  live in [math.rs](contracts/amm_pool/src/math.rs).
- Immediately after `initialize`, reserves and supply are zero. The positive
  reserve and locked-supply invariants start with the **first successful deposit**.
- Balance equality assumes exact-transfer, non-rebasing tokens and no external
  mint, burn, clawback, or direct transfer affecting the pool. Conservation assumes
  a closed set of actors with no mint/burn after test funding. See
  [Supported Token Behavior](docs/SUPPORTED_TOKENS.md).
- State comparisons are at invocation boundaries. Token-transfer failures must
  roll back the invocation; intermediate checks-effects-interactions writes are
  not independently committed states.
- The LP sum includes every provider, including archived positions. Existing
  randomized tests enumerate only their known, live actors; archival is a gap
  recorded below. Locked shares have no provider position.

## Invariant-to-test map

Test names below are exact Rust function names. The source column links to the
file containing them; descriptions identify the actual assertion and its scope.

| Invariant | Why it matters | Enforcing tests and evidence | Source |
| --- | --- | --- | --- |
| Initialization sets `A = B = S = 0` and the default fee to 30 bps. | Distinguishes an empty initialized pool from a funded pool. | `test_initialize_success_and_event` asserts each initial field and fee. | [Unit tests](contracts/amm_pool/src/test.rs) |
| Pool token balances equal `A` and `B` under the token assumptions above. | Every accounted reserve is backed by custody. | `test_property_fuzz_invariants_across_random_operations` compares both balances after every iteration; `test_full_user_flow_lifecycle_and_token_conservation` checks them after all providers exit. | [Integration tests](contracts/amm_pool/tests/integration.rs) |
| After first funding, `S = sum(provider.lp_token_balance) + L`. | Prevents unmatched LP claims or accidental allocation of locked shares. | `test_property_fuzz_invariants_across_random_operations` sums all three test actors and checks equality after every iteration. This covers live positions; see the archival gap below. | [Integration tests](contracts/amm_pool/tests/integration.rs) |
| After first funding, `S >= L`; when all providers exit, `S = L`. | The permanently locked supply prevents resetting a funded pool to zero supply. | `test_first_deposit_minimum_liquidity_exact_boundary` rejects deposits at/below the threshold and checks `L + 1` supply above it; `test_remove_liquidity_partial_full_and_after_swaps` asserts `S = L` after full exit. The randomized LP-sum assertion also reconciles supply throughout its sequences. | [Unit tests](contracts/amm_pool/src/test.rs), [integration tests](contracts/amm_pool/tests/integration.rs) |
| After first funding, `A > 0` and `B > 0`, including after all providers exit. | Swaps and proportional quotes require nonzero reserves; withdrawals must leave the locked pool intact. | `test_property_fuzz_invariants_across_random_operations` explicitly checks both reserves after every iteration; `test_remove_liquidity_partial_full_and_after_swaps` checks them after full exit. | [Integration tests](contracts/amm_pool/tests/integration.rs), [unit tests](contracts/amm_pool/src/test.rs) |
| For a successful swap, `k_after >= k_before`. | Swap output and retained fees must not reduce the constant product. This comparison does not apply to withdrawals. | `test_swap_both_directions_fee_k_invariant_and_events` checks both directions; `test_property_fuzz_invariants_across_random_operations` checks every successful generated swap. | [Unit tests](contracts/amm_pool/src/test.rs), [integration tests](contracts/amm_pool/tests/integration.rs) |
| For each token separately, actor balances plus pool balance equal the funded total. | Detects lost or created tokens across deposits, swaps, and withdrawals. | `test_full_user_flow_lifecycle_and_token_conservation` sums four actors plus the pool at the end; `test_property_fuzz_invariants_across_random_operations` sums its three actors plus the pool each iteration. | [Integration tests](contracts/amm_pool/tests/integration.rs) |
| Subsequent deposits use no more than the desired amounts and mint no more than either proportional share estimate. | Rounding must not overcharge a depositor or dilute existing LPs. | `test_quote_deposit_rounding_invariants_bounded_set` checks positive used amounts bounded by requests, one limiting token, and both proportional mint inequalities across bounded reserve/supply/input combinations. | [Math tests](contracts/amm_pool/src/math.rs) |
| `A * B / S^2` never decreases across generated funded-pool operations; `A / S` and `B / S` do not decrease on deposits/withdrawals. | Captures rounding protection for remaining LP shares. These are reserve ratios, not an external-market value guarantee. | `test_property_fuzz_invariants_across_random_operations` checks cross-multiplied inequalities after every iteration, with the individual reserve ratios restricted to liquidity operations. | [Integration tests](contracts/amm_pool/tests/integration.rs) |
| An immediate add/remove round trip with no intervening activity returns no more of either token than was deposited. | Integer rounding must not create a profitable empty-pool deposit/withdraw cycle. | `test_add_then_remove_never_returns_more_than_deposited` checks both payouts against the first depositor's amounts and reconciles the remaining reserves. This test is a single first-deposit scenario. | [Integration tests](contracts/amm_pool/tests/integration.rs) |
| The stored fee is between zero and `MAX_FEE_BPS`, inclusive. | Bounds the fee used for swap pricing. | `test_initialize_success_and_event` checks the default; `test_set_fee_rate_success_bounds_and_permissions` accepts and reads back zero and the cap, and rejects `MAX_FEE_BPS + 1`. | [Unit tests](contracts/amm_pool/src/test.rs) |
| Reverted token transfers leave pool accounting and affected balances unchanged. | A failed external transfer must not leave reserves or LP supply updated without custody moving. | `test_failing_token_transfer_rolls_back_pool_state_atomically` compares pool state for failed add, both swap directions, and removal, with LP/balance checks; `test_insufficient_sender_balance_rolls_back_without_corrupting_reserves` checks an underfunded swap. | [Token behavior tests](contracts/amm_pool/tests/token_behavior.rs) |

## Coverage gap

| Untested invariant scope | Existing evidence and missing check | Follow-up |
| --- | --- | --- |
| Supply reconciliation includes archived LP positions, and restoration preserves each position without losing or duplicating shares. | The [expiry policy](docs/LP_POSITION_EXPIRY_POLICY.md) describes the intended accounting. `test_storage_placement_and_ttl_extension` in [unit tests](contracts/amm_pool/src/test.rs) checks storage placement after a ledger advance; it does not archive and restore a position. A protocol-aware lifecycle test must include inactive shares while other providers and swaps remain active, then reconcile restoration and withdrawal. | [#276](https://github.com/blocksmith-forge/blocksmith-forge-contracts/issues/276) |

The three requested boundary properties (minimum supply, positive reserves, and
the fee cap) already have the tests listed above. They are not untested gaps.

## Exceptions and interpretation

`test_direct_token_transfer_does_not_change_pool_accounting` in
[integration tests](contracts/amm_pool/tests/integration.rs) demonstrates that
unsolicited tokens increase custody without increasing stored reserves or LP
claims. Those surplus tokens are not included in quotes or withdrawals. Thus
unconditional balance/reserve equality would be an incorrect invariant.

`total_liquidity` and `LiquidityPosition.amount` track deposit basis; they are
not interchangeable with token reserves or LP share supply. In particular,
`test_remove_liquidity_partial_full_and_after_swaps` exercises withdrawals after
a swap changes the reserve sum beyond the original deposited basis.

The randomized test defaults to five deterministic seeds and 200 iterations per
seed, with bounded amounts. It does not exhaust the `i128` domain or model token
issuer interventions, archival, or live-network execution.

## Running the mapped tests

From the repository root with the pinned toolchain installed:

```bash
cargo test --workspace --locked
```

To focus on the randomized invariant test:

```bash
cargo test -p amm_pool --test integration test_property_fuzz_invariants_across_random_operations --locked
```

When changing accounting or adding coverage, update this inventory with an exact
test name and its assertion scope. Keep each untested invariant linked to a
follow-up issue until the corresponding regression test exists.
