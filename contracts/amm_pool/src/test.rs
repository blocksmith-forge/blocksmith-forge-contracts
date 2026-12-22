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

#[test]
fn test_initialize_success_and_event() {
    let ctx = setup();
    ctx.pool
        .initialize(&ctx.token_a_id, &ctx.token_b_id, &ctx.admin);

    let info = ctx.pool.get_pool_info();
    assert_eq!(info.token_a, ctx.token_a_id);
    assert_eq!(info.token_b, ctx.token_b_id);
    assert_eq!(info.reserve_a, 0);
    assert_eq!(info.reserve_b, 0);
    assert_eq!(info.total_liquidity, 0);
    assert_eq!(info.lp_token_supply, 0);
    assert_eq!(ctx.pool.get_admin(), ctx.admin);
    assert_eq!(ctx.pool.get_fee_rate(), DEFAULT_FEE_BPS);

    let events = ctx.env.events().all();
    assert!(!events.is_empty());
    let (contract, topics, data) = events.last().unwrap();
    assert_eq!(contract, ctx.pool_id);
    let topic0 = Symbol::try_from_val(&ctx.env, &topics.get(0).unwrap()).unwrap();
    assert_eq!(topic0, Symbol::new(&ctx.env, "init"));
    let payload = InitializedEvent::try_from_val(&ctx.env, &data).unwrap();
    assert_eq!(
        payload,
        InitializedEvent {
            token_a: ctx.token_a_id,
            token_b: ctx.token_b_id,
            admin: ctx.admin,
            fee_rate: DEFAULT_FEE_BPS,
        }
    );
}

#[test]
fn test_api_reference_worked_examples() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    let trader = Address::generate(&ctx.env);

    ctx.token_a_admin.mint(&lp, &2_000_000);
    ctx.token_b_admin.mint(&lp, &2_000_000);
    ctx.token_a_admin.mint(&trader, &100_000);

    // Swap worked example: reserves 1_000_000 / 1_000_000, input 10_000, fee 30 bps -> 9_871.
    ctx.pool
        .add_liquidity(&lp, &1_000_000, &1_000_000, &0, &0, &u32::MAX);
    let out = ctx.pool.swap_exact_tokens_for_tokens(
        &trader,
        &ctx.token_a_id,
        &10_000,
        &9_871,
        &u32::MAX,
    );
    assert_eq!(out, 9_871);
    let after_swap = ctx.pool.get_pool_info();
    assert_eq!(after_swap.reserve_a, 1_010_000);
    assert_eq!(after_swap.reserve_b, 990_129);

    // remove_liquidity worked example on a fresh (100_000, 100_000) pool.
    let ctx_lp = setup_initialized();
    let provider = Address::generate(&ctx_lp.env);
    ctx_lp.token_a_admin.mint(&provider, &100_000);
    ctx_lp.token_b_admin.mint(&provider, &100_000);
    let minted = ctx_lp
        .pool
        .add_liquidity(&provider, &100_000, &100_000, &0, &0, &u32::MAX);
    assert_eq!(minted, 99_000);
    let (rem_a, rem_b) = ctx_lp
        .pool
        .remove_liquidity(&provider, &49_500, &0, &0, &u32::MAX);
    assert_eq!((rem_a, rem_b), (49_500, 49_500));
    assert_eq!(
        ctx_lp.pool.get_liquidity_position(&provider).lp_token_balance,
        49_500
    );
}

#[test]
fn test_initialize_rejects_double_init_and_identical_pair() {
    let ctx = setup();
    let dup_err = ctx
        .pool
        .try_initialize(&ctx.token_a_id, &ctx.token_a_id, &ctx.admin);
    assert_eq!(dup_err, Err(Ok(ContractError::InvalidTokenPair)));

    ctx.pool
        .initialize(&ctx.token_a_id, &ctx.token_b_id, &ctx.admin);
    let reinit_err = ctx
        .pool
        .try_initialize(&ctx.token_a_id, &ctx.token_b_id, &ctx.admin);
    assert_eq!(reinit_err, Err(Ok(ContractError::AlreadyInitialized)));
}

#[test]
#[should_panic]
fn test_initialize_requires_admin_auth() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let token_a = Address::generate(&env);
    let token_b = Address::generate(&env);
    let pool_id = env.register_contract(None, AMMPool);
    let pool = AMMPoolClient::new(&env, &pool_id);
    pool.initialize(&token_a, &token_b, &admin);
}

#[test]
fn test_uninitialized_state_errors_and_defaults() {
    let ctx = setup();
    assert_eq!(
        ctx.pool.try_get_pool_info(),
        Err(Ok(ContractError::NotInitialized))
    );
    assert_eq!(
        ctx.pool.try_get_admin(),
        Err(Ok(ContractError::AdminNotSet))
    );
    assert_eq!(ctx.pool.get_fee_rate(), DEFAULT_FEE_BPS);

    let stranger = Address::generate(&ctx.env);
    let pos = ctx.pool.get_liquidity_position(&stranger);
    assert_eq!(pos.amount, 0);
    assert_eq!(pos.lp_token_balance, 0);

    assert_eq!(
        ctx.pool.try_set_fee_rate(&ctx.admin, &50),
        Err(Ok(ContractError::NotInitialized))
    );
    assert_eq!(
        ctx.pool
            .try_add_liquidity(&stranger, &10_000, &10_000, &0, &0, &u32::MAX),
        Err(Ok(ContractError::NotInitialized))
    );
    assert_eq!(
        ctx.pool
            .try_remove_liquidity(&stranger, &1_000, &0, &0, &u32::MAX),
        Err(Ok(ContractError::NotInitialized))
    );
    assert_eq!(
        ctx.pool.try_swap_exact_tokens_for_tokens(
            &stranger,
            &ctx.token_a_id,
            &1_000,
            &1,
            &u32::MAX
        ),
        Err(Ok(ContractError::NotInitialized))
    );
}

#[test]
fn test_set_fee_rate_success_bounds_and_permissions() {
    let ctx = setup_initialized();
    let other = Address::generate(&ctx.env);

    assert_eq!(
        ctx.pool.try_set_fee_rate(&other, &50),
        Err(Ok(ContractError::NotAuthorized))
    );
    assert_eq!(
        ctx.pool.try_set_fee_rate(&ctx.admin, &(MAX_FEE_BPS + 1)),
        Err(Ok(ContractError::InvalidFeeRate))
    );

    ctx.pool.set_fee_rate(&ctx.admin, &0);
    assert_eq!(ctx.pool.get_fee_rate(), 0);

    ctx.pool.set_fee_rate(&ctx.admin, &MAX_FEE_BPS);
    assert_eq!(ctx.pool.get_fee_rate(), MAX_FEE_BPS);

    let events = ctx.env.events().all();
    let (_, topics, data) = events.last().unwrap();
    let topic0 = Symbol::try_from_val(&ctx.env, &topics.get(0).unwrap()).unwrap();
    assert_eq!(topic0, Symbol::new(&ctx.env, "fee_upd"));
    let payload = FeeRateUpdatedEvent::try_from_val(&ctx.env, &data).unwrap();
    assert_eq!(
        payload,
        FeeRateUpdatedEvent {
            admin: ctx.admin,
            old_fee_rate: 0,
            new_fee_rate: MAX_FEE_BPS,
        }
    );
}

#[test]
fn test_set_fee_rate_missing_admin_returns_admin_not_set() {
    let ctx = setup_initialized();
    ctx.env.as_contract(&ctx.pool_id, || {
        ctx.env.storage().instance().remove(&PoolDataKey::Admin);
    });
    assert_eq!(
        ctx.pool.try_set_fee_rate(&ctx.admin, &50),
        Err(Ok(ContractError::AdminNotSet))
    );
}

#[test]
#[should_panic]
fn test_set_fee_rate_requires_auth() {
    let ctx = setup_initialized();
    ctx.env.mock_auths(&[]);
    ctx.pool.set_fee_rate(&ctx.admin, &50);
}

#[test]
fn test_two_step_admin_transfer_and_authentication() {
    let ctx = setup_initialized();
    let next_admin = Address::generate(&ctx.env);
    let stranger = Address::generate(&ctx.env);

    assert_eq!(
        ctx.pool.try_accept_admin(&next_admin),
        Err(Ok(ContractError::PendingAdminNotSet))
    );
    assert_eq!(
        ctx.pool.try_propose_admin(&stranger, &next_admin),
        Err(Ok(ContractError::NotAuthorized))
    );

    ctx.pool.propose_admin(&ctx.admin, &next_admin);
    assert_eq!(
        ctx.pool.try_accept_admin(&stranger),
        Err(Ok(ContractError::NotAuthorized))
    );
    ctx.pool.accept_admin(&next_admin);
    assert_eq!(ctx.pool.get_admin(), next_admin);
    assert_eq!(
        ctx.pool.try_set_fee_rate(&ctx.admin, &50),
        Err(Ok(ContractError::NotAuthorized))
    );
    ctx.pool.set_fee_rate(&next_admin, &50);
    assert_eq!(ctx.pool.get_fee_rate(), 50);
    assert_eq!(
        ctx.pool.try_accept_admin(&next_admin),
        Err(Ok(ContractError::PendingAdminNotSet))
    );
}

#[test]
fn test_get_pending_admin_none_proposed() {
    let ctx = setup_initialized();
    assert_eq!(
        ctx.pool.try_get_pending_admin(),
        Err(Ok(ContractError::PendingAdminNotSet))
    );
}

#[test]
fn test_get_pending_admin_after_proposal() {
    let ctx = setup_initialized();
    let next_admin = Address::generate(&ctx.env);

    ctx.pool.propose_admin(&ctx.admin, &next_admin);
    assert_eq!(ctx.pool.get_pending_admin(), next_admin);
    assert_eq!(ctx.pool.get_admin(), ctx.admin);
}

#[test]
fn test_get_pending_admin_cleared_after_accept() {
    let ctx = setup_initialized();
    let next_admin = Address::generate(&ctx.env);

    ctx.pool.propose_admin(&ctx.admin, &next_admin);
    ctx.pool.accept_admin(&next_admin);
    assert_eq!(ctx.pool.get_admin(), next_admin);
    assert_eq!(
        ctx.pool.try_get_pending_admin(),
        Err(Ok(ContractError::PendingAdminNotSet))
    );
}

#[test]
fn test_get_pending_admin_reflects_overwrite() {
    let ctx = setup_initialized();
    let first_candidate = Address::generate(&ctx.env);
    let second_candidate = Address::generate(&ctx.env);

    ctx.pool.propose_admin(&ctx.admin, &first_candidate);
    ctx.pool.propose_admin(&ctx.admin, &second_candidate);
    assert_eq!(ctx.pool.get_pending_admin(), second_candidate);
    assert_eq!(ctx.pool.get_admin(), ctx.admin);
}

#[test]
#[should_panic]
fn test_propose_admin_requires_current_admin_auth() {
    let ctx = setup_initialized();
    let next_admin = Address::generate(&ctx.env);
    ctx.env.mock_auths(&[]);
    ctx.pool.propose_admin(&ctx.admin, &next_admin);
}

#[test]
#[should_panic]
fn test_accept_admin_requires_proposed_admin_auth() {
    let ctx = setup_initialized();
    let next_admin = Address::generate(&ctx.env);
    ctx.pool.propose_admin(&ctx.admin, &next_admin);
    ctx.env.mock_auths(&[]);
    ctx.pool.accept_admin(&next_admin);
}

#[test]
#[should_panic]
fn test_pause_requires_admin_auth() {
    let ctx = setup_initialized();
    ctx.env.mock_auths(&[]);
    ctx.pool.pause(&ctx.admin);
}

#[test]
#[should_panic]
fn test_unpause_requires_admin_auth() {
    let ctx = setup_initialized();
    ctx.pool.pause(&ctx.admin);
    ctx.env.mock_auths(&[]);
    ctx.pool.unpause(&ctx.admin);
}

#[test]
fn test_pause_blocks_adds_and_swaps_but_allows_withdrawals() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    let trader = Address::generate(&ctx.env);
    ctx.token_a_admin.mint(&lp, &100_000);
    ctx.token_b_admin.mint(&lp, &100_000);
    ctx.token_a_admin.mint(&trader, &10_000);
    ctx.token_b_admin.mint(&trader, &10_000);
    let shares = ctx
        .pool
        .add_liquidity(&lp, &10_000, &10_000, &0, &0, &u32::MAX);

    assert_eq!(
        ctx.pool.try_pause(&Address::generate(&ctx.env)),
        Err(Ok(ContractError::NotAuthorized))
    );
    ctx.pool.pause(&ctx.admin);
    assert!(ctx.pool.get_paused());
    assert_eq!(
        ctx.pool
            .try_add_liquidity(&lp, &1_000, &1_000, &0, &0, &u32::MAX),
        Err(Ok(ContractError::Paused))
    );
    assert_eq!(
        ctx.pool
            .try_swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &100, &0, &u32::MAX),
        Err(Ok(ContractError::Paused))
    );

    assert!(ctx.pool.remove_liquidity(&lp, &shares, &0, &0, &u32::MAX).0 > 0);
    ctx.pool.unpause(&ctx.admin);
    assert!(!ctx.pool.get_paused());
}

#[test]
fn test_add_liquidity_initial_and_subsequent_optimal_matching() {
    let ctx = setup_initialized();
    let lp1 = Address::generate(&ctx.env);
    let lp2 = Address::generate(&ctx.env);

    ctx.token_a_admin.mint(&lp1, &500_000);
    ctx.token_b_admin.mint(&lp1, &500_000);
    ctx.token_a_admin.mint(&lp2, &500_000);
    ctx.token_b_admin.mint(&lp2, &500_000);

    // Initial deposit: sqrt(100_000 * 100_000) = 100_000; 1_000 locked, 99_000 minted.
    let minted1 = ctx
        .pool
        .add_liquidity(&lp1, &100_000, &100_000, &0, &0, &u32::MAX);
    assert_eq!(minted1, 99_000);

    let info = ctx.pool.get_pool_info();
    assert_eq!(info.reserve_a, 100_000);
    assert_eq!(info.reserve_b, 100_000);
    assert_eq!(info.lp_token_supply, 100_000);
    assert_eq!(ctx.token_a.balance(&ctx.pool_id), 100_000);
    assert_eq!(ctx.token_b.balance(&ctx.pool_id), 100_000);

    // Verify LiquidityEvent payload.
    let events = ctx.env.events().all();
    let (_, topics, data) = events.last().unwrap();
    let topic0 = Symbol::try_from_val(&ctx.env, &topics.get(0).unwrap()).unwrap();
    assert_eq!(topic0, Symbol::new(&ctx.env, "liq_add"));
    let payload = LiquidityEvent::try_from_val(&ctx.env, &data).unwrap();
    assert_eq!(
        payload,
        LiquidityEvent {
            provider: lp1.clone(),
            token_a_amount: 100_000,
            token_b_amount: 100_000,
            lp_tokens: 99_000,
            is_add: true,
        }
    );

    // Subsequent skewed deposit: max (40_000, 90_000) -> optimal matched (40_000, 40_000).
    let minted2 = ctx
        .pool
        .add_liquidity(&lp2, &40_000, &90_000, &0, &0, &u32::MAX);
    assert_eq!(minted2, 40_000);
    assert_eq!(ctx.token_a.balance(&lp2), 500_000 - 40_000);
    assert_eq!(ctx.token_b.balance(&lp2), 500_000 - 40_000);

    // Subsequent deposit limited on token_a side: max (80_000, 20_000) -> optimal (20_000, 20_000).
    let minted3 = ctx
        .pool
        .add_liquidity(&lp2, &80_000, &20_000, &0, &0, &u32::MAX);
    assert_eq!(minted3, 20_000);
    assert_eq!(
        ctx.pool.get_liquidity_position(&lp2).lp_token_balance,
        60_000
    );
}

#[test]
fn test_add_liquidity_after_swap_skewed_coprime_reserves() {
    let ctx = setup_initialized();
    let lp1 = Address::generate(&ctx.env);
    let lp2 = Address::generate(&ctx.env);
    let trader = Address::generate(&ctx.env);

    ctx.token_a_admin.mint(&lp1, &1_000_000);
    ctx.token_b_admin.mint(&lp1, &1_000_000);
    ctx.token_a_admin.mint(&lp2, &1_000_000);
    ctx.token_b_admin.mint(&lp2, &1_000_000);
    ctx.token_a_admin.mint(&trader, &100_000);

    ctx.pool
        .add_liquidity(&lp1, &100_000, &100_000, &0, &0, &u32::MAX);
    let out =
        ctx.pool
            .swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &17_321, &1, &u32::MAX);
    assert!(out > 0);

    // Reserves are now skewed/likely coprime; lp2 can still deposit without exact-gcd math.
    let minted = ctx
        .pool
        .add_liquidity(&lp2, &50_000, &50_000, &0, &0, &u32::MAX);
    assert!(minted > 0);
    let info = ctx.pool.get_pool_info();
    assert_eq!(ctx.token_a.balance(&ctx.pool_id), info.reserve_a);
    assert_eq!(ctx.token_b.balance(&ctx.pool_id), info.reserve_b);
}

#[test]
fn test_add_liquidity_validation_and_edge_errors() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    ctx.token_a_admin.mint(&lp, &10_000_000);
    ctx.token_b_admin.mint(&lp, &10_000_000);

    assert_eq!(
        ctx.pool
            .try_add_liquidity(&lp, &0, &10_000, &0, &0, &u32::MAX),
        Err(Ok(ContractError::InvalidAmount))
    );
    assert_eq!(
        ctx.pool
            .try_add_liquidity(&lp, &10_000, &-1, &0, &0, &u32::MAX),
        Err(Ok(ContractError::InvalidAmount))
    );
    // Initial liquidity <= MINIMUM_LIQUIDITY (1_000) is rejected.
    assert_eq!(
        ctx.pool
            .try_add_liquidity(&lp, &1_000, &1_000, &0, &0, &u32::MAX),
        Err(Ok(ContractError::InsufficientLiquidity))
    );

    // Valid initial skewed pool (1_000_000 : 10_000) -> 100:1 ratio.
    ctx.pool
        .add_liquidity(&lp, &1_000_000, &10_000, &0, &0, &u32::MAX);
    // Tiny amount_a = 1 -> optimal_b = 0 -> InvalidPoolRatio.
    assert_eq!(
        ctx.pool
            .try_add_liquidity(&lp, &1, &1_000, &0, &0, &u32::MAX),
        Err(Ok(ContractError::InsufficientLiquidity))
    );
}

#[test]
fn test_first_deposit_minimum_liquidity_exact_boundary() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    let initial_mint = 10_000i128;
    ctx.token_a_admin.mint(&lp, &initial_mint);
    ctx.token_b_admin.mint(&lp, &initial_mint);

    let empty_pool = ctx.pool.get_pool_info();

    // Below boundary: floor(sqrt(999 * 999)) = 999 < MINIMUM_LIQUIDITY (1_000).
    assert_eq!(
        quote_deposit(&empty_pool, MINIMUM_LIQUIDITY - 1, MINIMUM_LIQUIDITY - 1),
        Err(ContractError::InsufficientLiquidity)
    );
    assert_eq!(
        ctx.pool.try_add_liquidity(
            &lp,
            &(MINIMUM_LIQUIDITY - 1),
            &(MINIMUM_LIQUIDITY - 1),
            &0,
            &0,
            &u32::MAX,
        ),
        Err(Ok(ContractError::InsufficientLiquidity))
    );

    // Exact equality boundary: floor(sqrt(1_000 * 1_000)) = 1_000 == MINIMUM_LIQUIDITY.
    // Equality must be rejected because MINIMUM_LIQUIDITY (1_000) shares are permanently
    // locked on pool creation to defend against first-depositor share-inflation attacks;
    // allowing liquidity == 1_000 would leave `liquidity - MINIMUM_LIQUIDITY == 0` LP shares
    // for the provider, permanently donating their deposit with zero claimable shares.
    assert_eq!(
        quote_deposit(&empty_pool, MINIMUM_LIQUIDITY, MINIMUM_LIQUIDITY),
        Err(ContractError::InsufficientLiquidity)
    );
    // Asymmetric pair whose geometric mean still floors to exactly 1_000:
    // floor(sqrt(1_000 * 1_002)) = floor(sqrt(1_002_000)) = 1_000 (since 1_001^2 = 1_002_001).
    assert_eq!(
        quote_deposit(&empty_pool, MINIMUM_LIQUIDITY, MINIMUM_LIQUIDITY + 2),
        Err(ContractError::InsufficientLiquidity)
    );
    assert_eq!(
        ctx.pool.try_add_liquidity(
            &lp,
            &MINIMUM_LIQUIDITY,
            &MINIMUM_LIQUIDITY,
            &0,
            &0,
            &u32::MAX,
        ),
        Err(Ok(ContractError::InsufficientLiquidity))
    );
    assert_eq!(
        ctx.pool.try_add_liquidity(
            &lp,
            &MINIMUM_LIQUIDITY,
            &(MINIMUM_LIQUIDITY + 2),
            &0,
            &0,
            &u32::MAX,
        ),
        Err(Ok(ContractError::InsufficientLiquidity))
    );

    // Pool state and provider balances remain completely untouched after rejected deposits.
    let info_before = ctx.pool.get_pool_info();
    assert_eq!(info_before.lp_token_supply, 0);
    assert_eq!(info_before.reserve_a, 0);
    assert_eq!(info_before.reserve_b, 0);
    assert_eq!(ctx.pool.get_liquidity_position(&lp).lp_token_balance, 0);
    assert_eq!(ctx.token_a.balance(&lp), initial_mint);
    assert_eq!(ctx.token_b.balance(&lp), initial_mint);

    // Above boundary: floor(sqrt(1_001 * 1_001)) = 1_001 == MINIMUM_LIQUIDITY + 1.
    // 1_000 shares are permanently locked and exactly 1 LP share is minted to the provider.
    let quote_ok = quote_deposit(&empty_pool, MINIMUM_LIQUIDITY + 1, MINIMUM_LIQUIDITY + 1)
        .expect("geometric mean of 1_001 must succeed");
    assert_eq!(quote_ok.used_a, MINIMUM_LIQUIDITY + 1);
    assert_eq!(quote_ok.used_b, MINIMUM_LIQUIDITY + 1);
    assert_eq!(quote_ok.lp_tokens, 1);
    assert_eq!(quote_ok.new_lp_supply, MINIMUM_LIQUIDITY + 1);

    // Asymmetric pair crossing 1_001^2 = 1_002_001: floor(sqrt(1_000 * 1_003)) = 1_001.
    let quote_asym_ok = quote_deposit(&empty_pool, MINIMUM_LIQUIDITY, MINIMUM_LIQUIDITY + 3)
        .expect("geometric mean flooring to 1_001 must succeed");
    assert_eq!(quote_asym_ok.lp_tokens, 1);
    assert_eq!(quote_asym_ok.new_lp_supply, MINIMUM_LIQUIDITY + 1);

    let minted = ctx.pool.add_liquidity(
        &lp,
        &(MINIMUM_LIQUIDITY + 1),
        &(MINIMUM_LIQUIDITY + 1),
        &0,
        &0,
        &u32::MAX,
    );
    assert_eq!(minted, 1);

    // Verify lp_token_supply (1_000 locked + 1 minted) and provider position.
    let info_after = ctx.pool.get_pool_info();
    assert_eq!(info_after.lp_token_supply, MINIMUM_LIQUIDITY + 1);
    assert_eq!(info_after.reserve_a, MINIMUM_LIQUIDITY + 1);
    assert_eq!(info_after.reserve_b, MINIMUM_LIQUIDITY + 1);
    assert_eq!(info_after.total_liquidity, (MINIMUM_LIQUIDITY + 1) * 2);

    let position = ctx.pool.get_liquidity_position(&lp);
    assert_eq!(position.lp_token_balance, 1);
    assert_eq!(position.amount, (MINIMUM_LIQUIDITY + 1) * 2);
    assert_eq!(ctx.token_a.balance(&ctx.pool_id), MINIMUM_LIQUIDITY + 1);
    assert_eq!(ctx.token_b.balance(&ctx.pool_id), MINIMUM_LIQUIDITY + 1);
}

#[test]
fn test_liquidity_minimums_and_deadlines() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    let trader = Address::generate(&ctx.env);
    ctx.token_a_admin.mint(&lp, &100_000);
    ctx.token_b_admin.mint(&lp, &100_000);
    ctx.token_a_admin.mint(&trader, &10_000);
    ctx.token_b_admin.mint(&trader, &10_000);
    let shares = ctx
        .pool
        .add_liquidity(&lp, &10_000, &10_000, &0, &0, &u32::MAX);

    assert_eq!(
        ctx.pool
            .try_add_liquidity(&lp, &1_000, &1_000, &1_001, &1_001, &u32::MAX),
        Err(Ok(ContractError::SlippageExceeded))
    );
    assert_eq!(
        ctx.pool
            .try_add_liquidity(&lp, &1_000, &1_000, &-1, &0, &u32::MAX),
        Err(Ok(ContractError::InvalidAmount))
    );
    assert_eq!(
        ctx.pool
            .try_remove_liquidity(&lp, &shares, &10_001, &10_001, &u32::MAX),
        Err(Ok(ContractError::SlippageExceeded))
    );

    ctx.env
        .ledger()
        .with_mut(|ledger| ledger.sequence_number = 10);
    assert_eq!(
        ctx.pool.try_add_liquidity(&lp, &1_000, &1_000, &0, &0, &9),
        Err(Ok(ContractError::DeadlineExpired))
    );
    assert_eq!(
        ctx.pool.try_remove_liquidity(&lp, &shares, &0, &0, &9),
        Err(Ok(ContractError::DeadlineExpired))
    );
    assert_eq!(
        ctx.pool
            .try_swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &100, &0, &9),
        Err(Ok(ContractError::DeadlineExpired))
    );
}

#[test]
#[should_panic]
fn test_add_liquidity_requires_provider_auth() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    ctx.env.mock_auths(&[]);
    ctx.pool
        .add_liquidity(&lp, &10_000, &10_000, &0, &0, &u32::MAX);
}

#[test]
fn test_remove_liquidity_partial_full_and_after_swaps() {
    let ctx = setup_initialized();
    let lp1 = Address::generate(&ctx.env);
    let trader = Address::generate(&ctx.env);

    ctx.token_a_admin.mint(&lp1, &100_000);
    ctx.token_b_admin.mint(&lp1, &100_000);
    ctx.token_a_admin.mint(&trader, &500_000);

    let minted = ctx
        .pool
        .add_liquidity(&lp1, &100_000, &100_000, &0, &0, &u32::MAX);
    assert_eq!(minted, 99_000);

    // Massive swap increases reserve_a + reserve_b far beyond initial deposit sum (200_000).
    let out =
        ctx.pool
            .swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &500_000, &1, &u32::MAX);
    assert!(out > 0);
    let info_after_swap = ctx.pool.get_pool_info();
    assert!(info_after_swap.reserve_a + info_after_swap.reserve_b > 200_000);

    // Partial withdrawal of 49_500 LP shares (50% of lp1's shares).
    let (withdrawn_a1, withdrawn_b1) = ctx.pool.remove_liquidity(&lp1, &49_500, &0, &0, &u32::MAX);
    assert!(withdrawn_a1 > 0 && withdrawn_b1 > 0);

    // Remaining withdrawal succeeds without ArithmeticOverflow and prunes storage.
    let (withdrawn_a2, withdrawn_b2) = ctx.pool.remove_liquidity(&lp1, &49_500, &0, &0, &u32::MAX);
    assert!(withdrawn_a2 > 0 && withdrawn_b2 > 0);
    assert_eq!(ctx.pool.get_liquidity_position(&lp1).lp_token_balance, 0);

    // Verify MINIMUM_LIQUIDITY (1_000 shares) remains locked in lp_token_supply.
    let final_info = ctx.pool.get_pool_info();
    assert_eq!(final_info.lp_token_supply, MINIMUM_LIQUIDITY);
    assert!(final_info.reserve_a > 0 && final_info.reserve_b > 0);

    // Persistent entry was pruned after full exit.
    ctx.env.as_contract(&ctx.pool_id, || {
        assert!(!ctx
            .env
            .storage()
            .persistent()
            .has(&PoolDataKey::LiquidityProvider(lp1.clone())));
    });
}

#[test]
fn test_remove_liquidity_failure_cases() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    let stranger = Address::generate(&ctx.env);
    ctx.token_a_admin.mint(&lp, &100_000);
    ctx.token_b_admin.mint(&lp, &100_000);
    let minted = ctx
        .pool
        .add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX);

    assert_eq!(
        ctx.pool.try_remove_liquidity(&lp, &0, &0, &0, &u32::MAX),
        Err(Ok(ContractError::InvalidAmount))
    );
    assert_eq!(
        ctx.pool.try_remove_liquidity(&lp, &-5, &0, &0, &u32::MAX),
        Err(Ok(ContractError::InvalidAmount))
    );
    assert_eq!(
        ctx.pool
            .try_remove_liquidity(&stranger, &1, &0, &0, &u32::MAX),
        Err(Ok(ContractError::NoLiquidityPosition))
    );
    assert_eq!(
        ctx.pool
            .try_remove_liquidity(&lp, &(minted + 1), &0, &0, &u32::MAX),
        Err(Ok(ContractError::InsufficientLpBalance))
    );

    // Burning 1 share when reserve_a=100_000, supply=100_000 -> amount=1; test AmountOutTooSmall
    // via a 10:100_000 skewed deposit where 1 share < 1 unit of token_a.
    let ctx2 = setup_initialized();
    let lp2 = Address::generate(&ctx2.env);
    ctx2.token_a_admin.mint(&lp2, &10_000);
    ctx2.token_b_admin.mint(&lp2, &1_000_000_000);
    ctx2.pool
        .add_liquidity(&lp2, &10_000, &1_000_000_000, &0, &0, &u32::MAX);
    // supply = sqrt(10^13) = 3_162_277; burning 1 share yields 10_000 * 1 / 3_162_277 = 0 token_a.
    assert_eq!(
        ctx2.pool.try_remove_liquidity(&lp2, &1, &0, &0, &u32::MAX),
        Err(Ok(ContractError::AmountOutTooSmall))
    );
}

#[test]
#[should_panic]
fn test_remove_liquidity_requires_provider_auth() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    ctx.token_a_admin.mint(&lp, &100_000);
    ctx.token_b_admin.mint(&lp, &100_000);
    ctx.pool
        .add_liquidity(&lp, &10_000, &10_000, &0, &0, &u32::MAX);
    ctx.env.mock_auths(&[]);
    ctx.pool.remove_liquidity(&lp, &1_000, &0, &0, &u32::MAX);
}

#[test]
fn test_swap_both_directions_fee_k_invariant_and_events() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    let trader = Address::generate(&ctx.env);

    ctx.token_a_admin.mint(&lp, &1_000_000);
    ctx.token_b_admin.mint(&lp, &1_000_000);
    ctx.token_a_admin.mint(&trader, &100_000);
    ctx.token_b_admin.mint(&trader, &100_000);

    ctx.pool
        .add_liquidity(&lp, &1_000_000, &1_000_000, &0, &0, &u32::MAX);
    let k_before = 1_000_000i128 * 1_000_000i128;

    // Swap A -> B: expected = floor(1_000_000 * 10_000 * 9970 / (1_000_000 * 10_000 + 10_000 * 9970)) = 9871
    let out_b =
        ctx.pool
            .swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &10_000, &9_871, &u32::MAX);
    assert_eq!(out_b, 9_871);

    let info_mid = ctx.pool.get_pool_info();
    assert_eq!(info_mid.reserve_a, 1_010_000);
    assert_eq!(info_mid.reserve_b, 1_000_000 - 9_871);
    assert!(info_mid.reserve_a * info_mid.reserve_b >= k_before);

    let events = ctx.env.events().all();
    let (_, topics, data) = events.last().unwrap();
    let topic0 = Symbol::try_from_val(&ctx.env, &topics.get(0).unwrap()).unwrap();
    assert_eq!(topic0, Symbol::new(&ctx.env, "swap"));
    let payload = SwapEvent::try_from_val(&ctx.env, &data).unwrap();
    assert_eq!(
        payload,
        SwapEvent {
            trader: trader.clone(),
            token_in: ctx.token_a_id.clone(),
            amount_in: 10_000,
            token_out: ctx.token_b_id.clone(),
            amount_out: 9_871,
        }
    );

    // Swap B -> A.
    let out_a =
        ctx.pool
            .swap_exact_tokens_for_tokens(&trader, &ctx.token_b_id, &10_000, &1, &u32::MAX);
    assert!(out_a > 0);
    let info_end = ctx.pool.get_pool_info();
    assert!(info_end.reserve_a * info_end.reserve_b >= info_mid.reserve_a * info_mid.reserve_b);
}

#[test]
fn test_swap_failures_and_slippage() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    let trader = Address::generate(&ctx.env);
    let fake_token = Address::generate(&ctx.env);

    ctx.token_a_admin.mint(&lp, &100_000);
    ctx.token_b_admin.mint(&lp, &100_000);
    ctx.token_a_admin.mint(&trader, &10_000);

    // Swap against empty reserves fails with InvalidReserve.
    assert_eq!(
        ctx.pool
            .try_swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &100, &1, &u32::MAX),
        Err(Ok(ContractError::InvalidReserve))
    );

    ctx.pool
        .add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX);

    assert_eq!(
        ctx.pool
            .try_swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &0, &0, &u32::MAX),
        Err(Ok(ContractError::InvalidAmount))
    );
    assert_eq!(
        ctx.pool
            .try_swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &100, &-1, &u32::MAX),
        Err(Ok(ContractError::InvalidAmount))
    );
    assert_eq!(
        ctx.pool
            .try_swap_exact_tokens_for_tokens(&trader, &fake_token, &100, &1, &u32::MAX),
        Err(Ok(ContractError::InvalidToken))
    );
    // Slippage exceeded.
    assert_eq!(
        ctx.pool.try_swap_exact_tokens_for_tokens(
            &trader,
            &ctx.token_a_id,
            &1_000,
            &1_000,
            &u32::MAX
        ),
        Err(Ok(ContractError::SlippageExceeded))
    );
    // Micro-swap where output rounds to 0 -> InvalidOutput.
    assert_eq!(
        ctx.pool
            .try_swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &1, &0, &u32::MAX),
        Err(Ok(ContractError::InvalidOutput))
    );
}

#[test]
#[should_panic]
fn test_swap_requires_trader_auth() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    let trader = Address::generate(&ctx.env);
    ctx.token_a_admin.mint(&lp, &100_000);
    ctx.token_b_admin.mint(&lp, &100_000);
    ctx.token_a_admin.mint(&trader, &1_000);
    ctx.pool
        .add_liquidity(&lp, &10_000, &10_000, &0, &0, &u32::MAX);
    ctx.env.mock_auths(&[]);
    ctx.pool
        .swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &100, &0, &u32::MAX);
}

#[test]
fn test_storage_placement_and_ttl_extension() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    ctx.token_a_admin.mint(&lp, &100_000);
    ctx.token_b_admin.mint(&lp, &100_000);
    ctx.pool
        .add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX);

    // Advance ledger close to TTL threshold and invoke a mutation to extend TTLs.
    ctx.env.ledger().with_mut(|li| {
        li.sequence_number += 200_000;
    });
    ctx.pool.set_fee_rate(&ctx.admin, &50);

    ctx.env.as_contract(&ctx.pool_id, || {
        let key = PoolDataKey::LiquidityProvider(lp.clone());
        assert!(ctx.env.storage().persistent().has(&key));
        assert!(!ctx.env.storage().instance().has(&key));
        assert!(ctx.env.storage().instance().has(&PoolDataKey::PoolInfo));
    });
}

#[contract]
pub struct ReentrantToken;

#[contractimpl]
impl ReentrantToken {
    pub fn set_target(env: Env, target: Address) {
        env.storage()
            .instance()
            .set(&Symbol::new(&env, "target"), &target);
    }

    pub fn transfer(env: Env, from: Address, _to: Address, _amount: i128) {
        let target: Address = env
            .storage()
            .instance()
            .get(&Symbol::new(&env, "target"))
            .unwrap();
        let pool = AMMPoolClient::new(&env, &target);
        // Attempt reentrancy during token transfer: Soroban host aborts re-entry.
        let res = pool.try_remove_liquidity(&from, &1, &0, &0, &u32::MAX);
        assert!(res.is_err());
    }
}

#[test]
fn test_reentrancy_guard_blocks_callback() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let lp = Address::generate(&env);
    let reentrant_token_id = env.register_contract(None, ReentrantToken);
    let token_b_id = env
        .register_stellar_asset_contract_v2(admin.clone())
        .address();
    let pool_id = env.register_contract(None, AMMPool);

    ReentrantTokenClient::new(&env, &reentrant_token_id).set_target(&pool_id);
    StellarAssetClient::new(&env, &token_b_id).mint(&lp, &100_000);

    let pool = AMMPoolClient::new(&env, &pool_id);
    pool.initialize(&reentrant_token_id, &token_b_id, &admin);
    let minted = pool.add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX);
    assert_eq!(minted, 99_000);

    // Also verify contract-level reentrancy lock returns ContractError::Reentrancy.
    env.as_contract(&pool_id, || {
        crate::storage::enter_non_reentrant(&env).unwrap();
        assert_eq!(
            crate::storage::enter_non_reentrant(&env),
            Err(ContractError::Reentrancy)
        );
        crate::storage::exit_non_reentrant(&env);
        assert_eq!(crate::storage::enter_non_reentrant(&env), Ok(()));
        crate::storage::exit_non_reentrant(&env);
    });
}

#[test]
fn test_math_unit_edge_cases() {
    assert_eq!(
        checked_add(i128::MAX, 1),
        Err(ContractError::ArithmeticOverflow)
    );
    assert_eq!(
        checked_sub(i128::MIN, 1),
        Err(ContractError::ArithmeticOverflow)
    );
    assert_eq!(
        checked_mul(i128::MAX, 2),
        Err(ContractError::ArithmeticOverflow)
    );
    assert_eq!(checked_div(10, 0), Err(ContractError::DivisionByZero));
    assert_eq!(
        checked_div(i128::MIN, -1),
        Err(ContractError::ArithmeticOverflow)
    );

    assert_eq!(integer_sqrt(-5), 0);
    assert_eq!(integer_sqrt(0), 0);
    assert_eq!(integer_sqrt(1), 1);
    assert_eq!(integer_sqrt(16), 4);
    assert_eq!(integer_sqrt(17), 4);
    assert!(integer_sqrt(i128::MAX) > 0);

    let bad_pool = PoolInfo {
        token_a: Address::generate(&Env::default()),
        token_b: Address::generate(&Env::default()),
        reserve_a: 100,
        reserve_b: 0,
        total_liquidity: 0,
        lp_token_supply: 0,
    };
    assert_eq!(
        quote_deposit(&bad_pool, 10_000, 10_000),
        Err(ContractError::InvalidReserve)
    );

    let bad_pool2 = PoolInfo {
        lp_token_supply: 100,
        ..bad_pool
    };
    assert_eq!(
        quote_deposit(&bad_pool2, 10_000, 10_000),
        Err(ContractError::InvalidReserve)
    );

    let rounding_pool = PoolInfo {
        reserve_a: 3,
        reserve_b: 2,
        lp_token_supply: 6,
        ..bad_pool2.clone()
    };
    let deposit = quote_deposit(&rounding_pool, 2, 2).unwrap();
    assert_eq!(
        (deposit.used_a, deposit.used_b, deposit.lp_tokens),
        (2, 2, 4)
    );
    assert_eq!(
        quote_deposit(&rounding_pool, 0, 1),
        Err(ContractError::InvalidPoolRatio)
    );

    assert_eq!(
        quote_withdrawal(0, 100, 100, 10),
        Err(ContractError::InvalidReserve)
    );
    assert_eq!(
        quote_swap_output(0, 100, 10, 30),
        Err(ContractError::InvalidReserve)
    );
    assert_eq!(
        quote_swap_output(100, 100, 10, MAX_FEE_BPS + 1),
        Err(ContractError::InvalidFeeRate)
    );
    assert_eq!(
        quote_swap_output(100, 100, 0, 30),
        Err(Ok(ContractError::InvalidAmount)
            .err()
            .unwrap_or(ContractError::InvalidAmount))
    );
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

#[test]
fn test_quote_deposit_near_i128_limits() {
    // Initial deposit: `amount_a * amount_b` lands exactly on or just past i128::MAX.
    let empty = quote_pool(0, 0, 0);
    assert_eq!(
        quote_deposit(&empty, 1 << 64, 1 << 63),
        Err(ContractError::ArithmeticOverflow)
    );
    let deposit = quote_deposit(&empty, 1 << 64, (1 << 63) - 1).unwrap();
    assert_eq!(deposit.new_lp_supply, 13_043_817_825_332_782_211);
    assert_eq!(
        deposit.lp_tokens,
        13_043_817_825_332_782_211 - MINIMUM_LIQUIDITY
    );
    let deposit = quote_deposit(&empty, i128::MAX, 1).unwrap();
    assert_eq!(deposit.new_lp_supply, 13_043_817_825_332_782_212);

    // Subsequent deposit: reserve matching overflows.
    assert_eq!(
        quote_deposit(&quote_pool(1, i128::MAX, 1_000), 2, 2),
        Err(ContractError::ArithmeticOverflow)
    );
    // Subsequent deposit: share calculation overflows.
    assert_eq!(
        quote_deposit(&quote_pool(1_000, 1_000, i128::MAX), 2, 2),
        Err(ContractError::ArithmeticOverflow)
    );
    // Subsequent deposit: the new LP supply overflows.
    assert_eq!(
        quote_deposit(&quote_pool(i128::MAX, i128::MAX, i128::MAX), 1, 1),
        Err(ContractError::ArithmeticOverflow)
    );
    // Products stay in range, but one share rounds down to zero.
    assert_eq!(
        quote_deposit(&quote_pool(i128::MAX, i128::MAX, i128::MAX - 1), 1, 1),
        Err(ContractError::InsufficientLiquidity)
    );
    let half = i128::MAX / 2;
    let deposit = quote_deposit(&quote_pool(half, half, half), 1, 1).unwrap();
    assert_eq!(
        (deposit.used_a, deposit.used_b, deposit.lp_tokens),
        (1, 1, 1)
    );
    assert_eq!(deposit.new_lp_supply, half + 1);
}

#[test]
fn test_quote_withdrawal_near_i128_limits() {
    // `reserve * lp_token_amount` is 2^126 here and 2^127 below.
    assert_eq!(
        quote_withdrawal(1 << 63, 1 << 63, 1 << 64, 1 << 63),
        Ok((1 << 62, 1 << 62))
    );
    assert_eq!(
        quote_withdrawal(1 << 63, 1 << 63, 1 << 64, 1 << 64),
        Err(ContractError::ArithmeticOverflow)
    );
    // Only the token B product overflows.
    assert_eq!(
        quote_withdrawal(1, i128::MAX, 2, 2),
        Err(ContractError::ArithmeticOverflow)
    );
    assert_eq!(
        quote_withdrawal(i128::MAX, i128::MAX, i128::MAX, 1),
        Ok((1, 1))
    );
}

#[test]
fn test_quote_swap_output_near_i128_limits() {
    // `amount_in * (10_000 - fee)` overflows.
    assert_eq!(
        quote_swap_output(1_000, 1_000, i128::MAX / 9_970 + 1, 30),
        Err(ContractError::ArithmeticOverflow)
    );

    // `output_reserve * amount_in_with_fee` just fits, then just overflows.
    let reserve = 1_000_000_000_000_000_000_000_000_000_000i128;
    assert_eq!(quote_swap_output(reserve, reserve, 17_000, 30), Ok(16_948));
    assert_eq!(
        quote_swap_output(reserve, reserve, 17_100, 30),
        Err(ContractError::ArithmeticOverflow)
    );

    // `input_reserve * 10_000` overflows.
    let max_scalable = i128::MAX / BPS_DENOMINATOR;
    assert_eq!(
        quote_swap_output(max_scalable + 1, 1_000, 1, 30),
        Err(ContractError::ArithmeticOverflow)
    );
    // The scaled reserve fits, but adding the fee-adjusted input overflows.
    assert_eq!(
        quote_swap_output(max_scalable, 1_000, 1, 30),
        Err(ContractError::ArithmeticOverflow)
    );
    // Everything fits; the quote rounds down to zero output.
    assert_eq!(
        quote_swap_output(max_scalable - 1, 1_000, 1, 30),
        Err(ContractError::InvalidOutput)
    );
}

#[test]
fn test_wrong_signer_cannot_authorize_admin_set_fee_rate() {
    let ctx = setup_initialized();
    let wrong_signer = Address::generate(&ctx.env);

    // Authorizing an unrelated address instead of `ctx.admin` must fail authentication.
    let res = ctx
        .pool
        .mock_auths(&[MockAuth {
            address: &wrong_signer,
            invoke: &MockAuthInvoke {
                contract: &ctx.pool_id,
                fn_name: "set_fee_rate",
                args: (ctx.admin.clone(), 50u32).into_val(&ctx.env),
                sub_invokes: &[],
            },
        }])
        .try_set_fee_rate(&ctx.admin, &50);
    assert!(res.is_err());
    assert_eq!(ctx.pool.get_fee_rate(), DEFAULT_FEE_BPS);

    // Positive control: authorizing the supplied `ctx.admin` succeeds.
    ctx.pool
        .mock_auths(&[MockAuth {
            address: &ctx.admin,
            invoke: &MockAuthInvoke {
                contract: &ctx.pool_id,
                fn_name: "set_fee_rate",
                args: (ctx.admin.clone(), 50u32).into_val(&ctx.env),
                sub_invokes: &[],
            },
        }])
        .set_fee_rate(&ctx.admin, &50);
    assert_eq!(ctx.pool.get_fee_rate(), 50);
}

#[test]
fn test_wrong_signer_cannot_authorize_add_liquidity() {
    let ctx = setup_initialized();
    let provider = Address::generate(&ctx.env);
    let wrong_signer = Address::generate(&ctx.env);

    ctx.token_a_admin.mint(&provider, &20_000);
    ctx.token_b_admin.mint(&provider, &20_000);

    // Authorizing `wrong_signer` instead of `provider` must fail authentication.
    let res = ctx
        .pool
        .mock_auths(&[MockAuth {
            address: &wrong_signer,
            invoke: &MockAuthInvoke {
                contract: &ctx.pool_id,
                fn_name: "add_liquidity",
                args: (
                    provider.clone(),
                    10_000i128,
                    10_000i128,
                    0i128,
                    0i128,
                    u32::MAX,
                )
                    .into_val(&ctx.env),
                sub_invokes: &[],
            },
        }])
        .try_add_liquidity(&provider, &10_000, &10_000, &0, &0, &u32::MAX);
    assert!(res.is_err());
    assert_eq!(ctx.pool.get_pool_info().lp_token_supply, 0);

    // Positive control: authorizing the supplied `provider` (and token transfer sub-invokes) succeeds.
    let minted = ctx
        .pool
        .mock_auths(&[MockAuth {
            address: &provider,
            invoke: &MockAuthInvoke {
                contract: &ctx.pool_id,
                fn_name: "add_liquidity",
                args: (
                    provider.clone(),
                    10_000i128,
                    10_000i128,
                    0i128,
                    0i128,
                    u32::MAX,
                )
                    .into_val(&ctx.env),
                sub_invokes: &[
                    MockAuthInvoke {
                        contract: &ctx.token_a_id,
                        fn_name: "transfer",
                        args: (provider.clone(), ctx.pool_id.clone(), 10_000i128)
                            .into_val(&ctx.env),
                        sub_invokes: &[],
                    },
                    MockAuthInvoke {
                        contract: &ctx.token_b_id,
                        fn_name: "transfer",
                        args: (provider.clone(), ctx.pool_id.clone(), 10_000i128)
                            .into_val(&ctx.env),
                        sub_invokes: &[],
                    },
                ],
            },
        }])
        .add_liquidity(&provider, &10_000, &10_000, &0, &0, &u32::MAX);
    assert_eq!(minted, 9_000);
}

#[test]
fn test_wrong_signer_cannot_authorize_remove_liquidity() {
    let ctx = setup_initialized();
    let provider = Address::generate(&ctx.env);
    let wrong_signer = Address::generate(&ctx.env);

    ctx.token_a_admin.mint(&provider, &20_000);
    ctx.token_b_admin.mint(&provider, &20_000);
    let minted = ctx
        .pool
        .add_liquidity(&provider, &10_000, &10_000, &0, &0, &u32::MAX);

    let burn_shares = minted / 2;

    // Authorizing `wrong_signer` instead of `provider` must fail authentication.
    let res = ctx
        .pool
        .mock_auths(&[MockAuth {
            address: &wrong_signer,
            invoke: &MockAuthInvoke {
                contract: &ctx.pool_id,
                fn_name: "remove_liquidity",
                args: (provider.clone(), burn_shares, 0i128, 0i128, u32::MAX).into_val(&ctx.env),
                sub_invokes: &[],
            },
        }])
        .try_remove_liquidity(&provider, &burn_shares, &0, &0, &u32::MAX);
    assert!(res.is_err());
    assert_eq!(
        ctx.pool.get_liquidity_position(&provider).lp_token_balance,
        minted
    );

    // Positive control: authorizing the supplied `provider` succeeds.
    let (out_a, out_b) = ctx
        .pool
        .mock_auths(&[MockAuth {
            address: &provider,
            invoke: &MockAuthInvoke {
                contract: &ctx.pool_id,
                fn_name: "remove_liquidity",
                args: (provider.clone(), burn_shares, 0i128, 0i128, u32::MAX).into_val(&ctx.env),
                sub_invokes: &[],
            },
        }])
        .remove_liquidity(&provider, &burn_shares, &0, &0, &u32::MAX);
    assert!(out_a > 0 && out_b > 0);
    assert_eq!(
        ctx.pool.get_liquidity_position(&provider).lp_token_balance,
        minted - burn_shares
    );
}

#[test]
fn test_wrong_signer_cannot_authorize_swap_exact_tokens_for_tokens() {
    let ctx = setup_initialized();
    let provider = Address::generate(&ctx.env);
    let trader = Address::generate(&ctx.env);
    let wrong_signer = Address::generate(&ctx.env);

    ctx.token_a_admin.mint(&provider, &100_000);
    ctx.token_b_admin.mint(&provider, &100_000);
    ctx.token_a_admin.mint(&trader, &10_000);
    ctx.pool
        .add_liquidity(&provider, &100_000, &100_000, &0, &0, &u32::MAX);

    // Authorizing `wrong_signer` instead of `trader` must fail authentication.
    let res = ctx
        .pool
        .mock_auths(&[MockAuth {
            address: &wrong_signer,
            invoke: &MockAuthInvoke {
                contract: &ctx.pool_id,
                fn_name: "swap_exact_tokens_for_tokens",
                args: (
                    trader.clone(),
                    ctx.token_a_id.clone(),
                    1_000i128,
                    1i128,
                    u32::MAX,
                )
                    .into_val(&ctx.env),
                sub_invokes: &[],
            },
        }])
        .try_swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &1_000, &1, &u32::MAX);
    assert!(res.is_err());
    assert_eq!(ctx.token_b.balance(&trader), 0);

    // Positive control: authorizing the supplied `trader` (and token transfer sub-invoke) succeeds.
    let out = ctx
        .pool
        .mock_auths(&[MockAuth {
            address: &trader,
            invoke: &MockAuthInvoke {
                contract: &ctx.pool_id,
                fn_name: "swap_exact_tokens_for_tokens",
                args: (
                    trader.clone(),
                    ctx.token_a_id.clone(),
                    1_000i128,
                    1i128,
                    u32::MAX,
                )
                    .into_val(&ctx.env),
                sub_invokes: &[MockAuthInvoke {
                    contract: &ctx.token_a_id,
                    fn_name: "transfer",
                    args: (trader.clone(), ctx.pool_id.clone(), 1_000i128).into_val(&ctx.env),
                    sub_invokes: &[],
                }],
            },
        }])
        .swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &1_000, &1, &u32::MAX);
    assert!(out > 0);
    assert_eq!(ctx.token_b.balance(&trader), out);
}

#[test]
fn test_get_swap_quote_matches_swap_output_both_directions_and_fee_rates() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    let trader = Address::generate(&ctx.env);

    ctx.token_a_admin.mint(&lp, &1_000_000);
    ctx.token_b_admin.mint(&lp, &2_000_000);
    ctx.token_a_admin.mint(&trader, &500_000);
    ctx.token_b_admin.mint(&trader, &500_000);

    ctx.pool
        .add_liquidity(&lp, &1_000_000, &2_000_000, &0, &0, &u32::MAX);

    for fee_rate in [0u32, DEFAULT_FEE_BPS, 100, MAX_FEE_BPS] {
        ctx.pool.set_fee_rate(&ctx.admin, &fee_rate);

        // Direction A -> B
        let info_before_ab = ctx.pool.get_pool_info();
        let quote_ab = ctx.pool.get_swap_quote(&ctx.token_a_id, &25_000);
        assert_eq!(ctx.pool.get_pool_info(), info_before_ab);
        let actual_ab = ctx.pool.swap_exact_tokens_for_tokens(
            &trader,
            &ctx.token_a_id,
            &25_000,
            &quote_ab,
            &u32::MAX,
        );
        assert_eq!(quote_ab, actual_ab);

        // Direction B -> A
        let info_before_ba = ctx.pool.get_pool_info();
        let quote_ba = ctx.pool.get_swap_quote(&ctx.token_b_id, &40_000);
        assert_eq!(ctx.pool.get_pool_info(), info_before_ba);
        let actual_ba = ctx.pool.swap_exact_tokens_for_tokens(
            &trader,
            &ctx.token_b_id,
            &40_000,
            &quote_ba,
            &u32::MAX,
        );
        assert_eq!(quote_ba, actual_ba);
    }
}

#[test]
fn test_public_entrypoints_return_arithmetic_overflow() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    let trader = Address::generate(&ctx.env);

    // Initial deposit overflows `checked_mul(amount_a, amount_b)` before any token transfer.
    assert_eq!(
        ctx.pool
            .try_add_liquidity(&lp, &i128::MAX, &2, &0, &0, &u32::MAX),
        Err(Ok(ContractError::ArithmeticOverflow))
    );

    // Seed a valid pool and verify swap quote + swap overflow `checked_mul(amount_in, fee_multiplier)`.
    ctx.token_a_admin.mint(&lp, &100_000);
    ctx.token_b_admin.mint(&lp, &100_000);
    ctx.pool
        .add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX);

    assert_eq!(
        ctx.pool.try_get_swap_quote(&ctx.token_a_id, &i128::MAX),
        Err(Ok(ContractError::ArithmeticOverflow))
    );
    assert_eq!(
        ctx.pool.try_swap_exact_tokens_for_tokens(
            &trader,
            &ctx.token_a_id,
            &i128::MAX,
            &0,
            &u32::MAX,
        ),
        Err(Ok(ContractError::ArithmeticOverflow))
    );
}

#[test]
fn test_public_entrypoints_return_reentrancy_when_lock_held() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    let trader = Address::generate(&ctx.env);

    ctx.token_a_admin.mint(&lp, &100_000);
    ctx.token_b_admin.mint(&lp, &100_000);
    ctx.token_a_admin.mint(&trader, &10_000);
    let shares = ctx
        .pool
        .add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX);

    // Pre-acquire the temporary reentrancy lock to verify every guarded public entrypoint
    // surfaces `ContractError::Reentrancy` (live callbacks are aborted earlier by the Soroban host).
    ctx.env.as_contract(&ctx.pool_id, || {
        crate::storage::enter_non_reentrant(&ctx.env).unwrap();
    });

    assert_eq!(
        ctx.pool
            .try_add_liquidity(&lp, &1_000, &1_000, &0, &0, &u32::MAX),
        Err(Ok(ContractError::Reentrancy))
    );
    assert_eq!(
        ctx.pool
            .try_remove_liquidity(&lp, &shares, &0, &0, &u32::MAX),
        Err(Ok(ContractError::Reentrancy))
    );
    assert_eq!(
        ctx.pool
            .try_swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &1_000, &0, &u32::MAX),
        Err(Ok(ContractError::Reentrancy))
    );

    ctx.env.as_contract(&ctx.pool_id, || {
        crate::storage::exit_non_reentrant(&ctx.env);
    });
}

#[test]
fn test_unreachable_math_error_helpers() {
    // DivisionByZero: every public caller checks divisors > 0 first; cover checked_div directly.
    assert_eq!(checked_div(10, 0), Err(ContractError::DivisionByZero));
    assert_eq!(checked_div(0, 0), Err(ContractError::DivisionByZero));

    // InvalidPoolRatio: add_liquidity rejects non-positive amounts and div_ceil on positive
    // inputs is always >= 1; cover both branches of compute_optimal_amounts via quote_deposit.
    let env = Env::default();
    let pool = PoolInfo {
        token_a: Address::generate(&env),
        token_b: Address::generate(&env),
        reserve_a: 100,
        reserve_b: 100,
        total_liquidity: 200,
        lp_token_supply: 100,
    };
    // First branch: optimal_b = div_ceil(0 * 100, 100) = 0 <= amount_b -> InvalidPoolRatio.
    assert_eq!(
        quote_deposit(&pool, 0, 10),
        Err(ContractError::InvalidPoolRatio)
    );
    // Second branch: optimal_b = 10 > amount_b (0), optimal_a = div_ceil(0 * 100, 100) = 0 -> InvalidPoolRatio.
    assert_eq!(
        quote_deposit(&pool, 10, 0),
        Err(ContractError::InvalidPoolRatio)
    );
}

#[test]
fn test_get_swap_quote_errors_and_does_not_modify_state_or_extend_ttl() {
    let ctx = setup();
    let fake_token = Address::generate(&ctx.env);

    // Uninitialized pool returns NotInitialized.
    assert_eq!(
        ctx.pool.try_get_swap_quote(&ctx.token_a_id, &1_000),
        Err(Ok(ContractError::NotInitialized))
    );

    ctx.pool
        .initialize(&ctx.token_a_id, &ctx.token_b_id, &ctx.admin);

    // Empty reserves return InvalidReserve.
    assert_eq!(
        ctx.pool.try_get_swap_quote(&ctx.token_a_id, &1_000),
        Err(Ok(ContractError::InvalidReserve))
    );

    let lp = Address::generate(&ctx.env);
    ctx.token_a_admin.mint(&lp, &100_000);
    ctx.token_b_admin.mint(&lp, &100_000);
    ctx.pool
        .add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX);

    // Input validation and token checks match swap_exact_tokens_for_tokens.
    assert_eq!(
        ctx.pool.try_get_swap_quote(&ctx.token_a_id, &0),
        Err(Ok(ContractError::InvalidAmount))
    );
    assert_eq!(
        ctx.pool.try_get_swap_quote(&ctx.token_a_id, &-50),
        Err(Ok(ContractError::InvalidAmount))
    );
    assert_eq!(
        ctx.pool.try_get_swap_quote(&fake_token, &1_000),
        Err(Ok(ContractError::InvalidToken))
    );
    assert_eq!(
        ctx.pool.try_get_swap_quote(&ctx.token_a_id, &1),
        Err(Ok(ContractError::InvalidOutput))
    );

    // Verify no auth is required, state is unchanged, and instance TTL is not extended.
    ctx.env.mock_auths(&[]);
    let initial_ttl = ctx
        .env
        .as_contract(&ctx.pool_id, || ctx.env.storage().instance().get_ttl());
    let advance = initial_ttl.saturating_sub(100);
    ctx.env.ledger().with_mut(|li| {
        li.sequence_number += advance;
    });

    let ttl_before = ctx
        .env
        .as_contract(&ctx.pool_id, || ctx.env.storage().instance().get_ttl());
    let info_before = ctx.pool.get_pool_info();

    let quote = ctx.pool.get_swap_quote(&ctx.token_a_id, &1_000);
    assert!(quote > 0);

    let ttl_after = ctx
        .env
        .as_contract(&ctx.pool_id, || ctx.env.storage().instance().get_ttl());
    assert_eq!(ttl_after, ttl_before);
    assert_eq!(ctx.pool.get_pool_info(), info_before);

}
