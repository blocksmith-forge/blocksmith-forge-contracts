//! Unit tests for [`crate::AMMPool`], math helpers, and typed [`ContractError`] coverage.
//!
//! # `ContractError` Coverage Matrix
//!
//! | Variant (code) | Entrypoint / Helper | Test(s) |
//! | --- | --- | --- |
//! | `AlreadyInitialized` (1) | `initialize` | `test_initialize_rejects_double_init_and_identical_pair` |
//! | `NotInitialized` (2) | `get_pool_info`, `set_fee_rate`, `add_liquidity`, `remove_liquidity`, `swap_exact_tokens_for_tokens`, `get_swap_quote` | `test_uninitialized_state_errors_and_defaults`, `test_get_swap_quote_errors_and_does_not_modify_state_or_extend_ttl` |
//! | `NotAuthorized` (3) | `set_fee_rate`, `propose_admin`, `accept_admin`, `pause` | `test_set_fee_rate_success_bounds_and_permissions`, `test_two_step_admin_transfer_and_authentication`, `test_pause_blocks_adds_and_swaps_but_allows_withdrawals` |
//! | `AdminNotSet` (4) | `get_admin`, `set_fee_rate` | `test_uninitialized_state_errors_and_defaults`, `test_set_fee_rate_missing_admin_returns_admin_not_set` |
//! | `InvalidFeeRate` (5) | `set_fee_rate` | `test_set_fee_rate_success_bounds_and_permissions` |
//! | `InvalidAmount` (6) | `add_liquidity`, `remove_liquidity`, `swap_exact_tokens_for_tokens`, `get_swap_quote` | `test_add_liquidity_validation_and_edge_errors`, `test_liquidity_minimums_and_deadlines`, `test_remove_liquidity_failure_cases`, `test_swap_failures_and_slippage`, `test_get_swap_quote_errors_and_does_not_modify_state_or_extend_ttl` |
//! | `InvalidTokenPair` (7) | `initialize` | `test_initialize_rejects_double_init_and_identical_pair` |
//! | `InvalidToken` (8) | `swap_exact_tokens_for_tokens`, `get_swap_quote` | `test_swap_failures_and_slippage`, `test_get_swap_quote_errors_and_does_not_modify_state_or_extend_ttl` |
//! | `InsufficientLpBalance` (9) | `remove_liquidity` | `test_remove_liquidity_failure_cases` |
//! | `NoLiquidityPosition` (10) | `remove_liquidity` | `test_remove_liquidity_failure_cases` |
//! | `SlippageExceeded` (11) | `add_liquidity`, `remove_liquidity`, `swap_exact_tokens_for_tokens` | `test_liquidity_minimums_and_deadlines`, `test_swap_failures_and_slippage` |
//! | `ArithmeticOverflow` (12) | `add_liquidity`, `swap_exact_tokens_for_tokens`, `get_swap_quote` | `test_public_entrypoints_return_arithmetic_overflow`, `test_math_unit_edge_cases` |
//! | `DivisionByZero` (13) | Unreachable via public entrypoints (`math::checked_div` helper) | `test_unreachable_math_error_helpers`, `test_math_unit_edge_cases` |
//! | `InvalidReserve` (14) | `swap_exact_tokens_for_tokens`, `get_swap_quote` | `test_swap_failures_and_slippage`, `test_get_swap_quote_errors_and_does_not_modify_state_or_extend_ttl` |
//! | `InvalidPoolRatio` (15) | Unreachable via public entrypoints (`math::quote_deposit` helper) | `test_unreachable_math_error_helpers`, `test_math_unit_edge_cases` |
//! | `InsufficientLiquidity` (16) | `add_liquidity` | `test_add_liquidity_validation_and_edge_errors` |
//! | `InvalidOutput` (17) | `swap_exact_tokens_for_tokens`, `get_swap_quote` | `test_swap_failures_and_slippage`, `test_get_swap_quote_errors_and_does_not_modify_state_or_extend_ttl` |
//! | `AmountOutTooSmall` (18) | `remove_liquidity` | `test_remove_liquidity_failure_cases` |
//! | `Reentrancy` (19) | Host-blocked on live callback; `add_liquidity`, `remove_liquidity`, `swap_exact_tokens_for_tokens` with lock held | `test_reentrancy_guard_blocks_callback`, `test_public_entrypoints_return_reentrancy_when_lock_held` |
//! | `DeadlineExpired` (20) | `add_liquidity`, `remove_liquidity`, `swap_exact_tokens_for_tokens` | `test_liquidity_minimums_and_deadlines` |
//! | `Paused` (21) | `add_liquidity`, `swap_exact_tokens_for_tokens` | `test_pause_blocks_adds_and_swaps_but_allows_withdrawals` |
//! | `PendingAdminNotSet` (22) | `accept_admin`, `get_pending_admin` | `test_two_step_admin_transfer_and_authentication`, `test_get_pending_admin_none_proposed`, `test_get_pending_admin_cleared_after_accept` |

use soroban_sdk::{
    contract, contractimpl,
    testutils::{storage::Instance as _, Address as _, Events, Ledger, MockAuth, MockAuthInvoke},
    token::{StellarAssetClient, TokenClient},
    Address, Env, IntoVal, Symbol, TryFromVal,
};

use crate::errors::ContractError;
use crate::math::{
    checked_add, checked_div, checked_mul, checked_sub, integer_sqrt, quote_deposit,
    quote_swap_output, quote_withdrawal, BPS_DENOMINATOR, DEFAULT_FEE_BPS, MAX_FEE_BPS,
    MINIMUM_LIQUIDITY,
};
use crate::types::{
    FeeRateUpdatedEvent, InitializedEvent, LiquidityEvent, PoolDataKey, PoolInfo, SwapEvent,
};
use crate::{AMMPool, AMMPoolClient};

struct TestContext<'a> {
    env: Env,
    admin: Address,
    token_a_id: Address,
    token_b_id: Address,
    token_a: TokenClient<'a>,
    token_b: TokenClient<'a>,
    token_a_admin: StellarAssetClient<'a>,
    token_b_admin: StellarAssetClient<'a>,
    pool_id: Address,
    pool: AMMPoolClient<'a>,
}

fn setup<'a>() -> TestContext<'a> {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let issuer = Address::generate(&env);

    let sac_a = env.register_stellar_asset_contract_v2(issuer.clone());
    let sac_b = env.register_stellar_asset_contract_v2(issuer);
    let token_a_id = sac_a.address();
    let token_b_id = sac_b.address();

    let token_a = TokenClient::new(&env, &token_a_id);
    let token_b = TokenClient::new(&env, &token_b_id);
    let token_a_admin = StellarAssetClient::new(&env, &token_a_id);
    let token_b_admin = StellarAssetClient::new(&env, &token_b_id);

    let pool_id = env.register_contract(None, AMMPool);
    let pool = AMMPoolClient::new(&env, &pool_id);

    TestContext {
        env,
        admin,
        token_a_id,
        token_b_id,
        token_a,
        token_b,
        token_a_admin,
        token_b_admin,
        pool_id,
        pool,
    }
}

fn setup_initialized<'a>() -> TestContext<'a> {
    let ctx = setup();
    ctx.pool
        .initialize(&ctx.token_a_id, &ctx.token_b_id, &ctx.admin);
    ctx
}

fn quote_pool(reserve_a: i128, reserve_b: i128, lp_token_supply: i128) -> PoolInfo {
    let env = Env::default();
    PoolInfo {
        token_a: Address::generate(&env),
        token_b: Address::generate(&env),
        reserve_a,
        reserve_b,
        total_liquidity: 0,
        lp_token_supply,
    }
}

mod admin;
mod liquidity;
mod swap;
mod storage;
mod math;
