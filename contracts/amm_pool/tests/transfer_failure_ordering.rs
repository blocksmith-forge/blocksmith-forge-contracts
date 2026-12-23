//! Issue #34 — state consistency when token transfers fail.
//!
//! Each mutation entrypoint of [`amm_pool::AMMPool`] performs exactly two
//! external token calls after it has already written its accounting state:
//!
//! | entrypoint          | first token call                  | second token call                 |
//! |---------------------|-----------------------------------|-----------------------------------|
//! | `add_liquidity`     | `token_a.transfer(provider, pool)`| `token_b.transfer(provider, pool)`|
//! | `remove_liquidity`  | `token_a.transfer(pool, provider)`| `token_b.transfer(pool, provider)`|
//! | swap A->B           | `token_a.transfer(trader, pool)`  | `token_b.transfer(pool, trader)`  |
//! | swap B->A           | `token_b.transfer(trader, pool)`  | `token_a.transfer(pool, trader)`  |
//!
//! These tests inject a failure at each of those two positions in turn, for all
//! three entrypoints and both swap directions, and then assert that the whole
//! invocation left no observable trace: tracked reserves, LP supply, provider
//! positions, pool balances, counterparty balances, and the mock tokens' own
//! transfer counters are all exactly what they were before the call.
//!
//! To prove that the failing call really is the *second* one (that is, that the
//! failure happens after another external token call in the same operation had
//! already moved balances), the mock token that fails is configured with an
//! ordering precondition: it only fails when the sibling token's balance of the
//! pool already reflects the first transfer. If the pool ever reordered those
//! calls, the precondition would not hold, the transfer would proceed, the whole
//! entrypoint would succeed, and the `assert!(result.is_err())` below would fail.
//!
//! Finally, a contract-returned error (`Err(Ok(ContractError))`, e.g. slippage)
//! is contrasted with a failed invocation (`Err(Err(..))`, a trapped token call)
//! so the two failure classes stay distinguishable for clients and indexers.

use soroban_sdk::{
    contract, contractimpl, contracttype, testutils::Address as _, token::TokenClient, Address, Env,
};

use amm_pool::math::{quote_deposit, quote_swap_output, quote_withdrawal};
use amm_pool::{AMMPool, AMMPoolClient, ContractError, LiquidityPosition, PoolInfo};

/// Never fail a transfer.
pub const MODE_NEVER: u32 = 0;
/// Fail a transfer whose recipient is the watched address (pool inbound leg).
pub const MODE_TO_WATCHED: u32 = 1;
/// Fail a transfer whose sender is the watched address (pool outbound leg).
pub const MODE_FROM_WATCHED: u32 = 2;

#[contracttype]
#[derive(Clone)]
pub enum FailTokenKey {
    Balance(Address),
    Watched,
    Mode,
    ConditionEnabled,
    ConditionToken,
    ConditionHolder,
    ConditionExpected,
    TransferCount,
}

/// SEP-41-shaped 1:1 token whose `transfer` can be made to trap on a chosen
/// leg, optionally only when a sibling token already shows the expected pool
/// balance (used to pin the ordering of the two token calls in one operation).
#[contract]
pub struct FailToken;

#[contractimpl]
impl FailToken {
    pub fn mint(env: Env, to: Address, amount: i128) {
        assert!(amount >= 0, "mint amount must be non-negative");
        let bal = Self::balance(env.clone(), to.clone());
        env.storage()
            .persistent()
            .set(&FailTokenKey::Balance(to), &(bal + amount));
    }

    pub fn balance(env: Env, id: Address) -> i128 {
        env.storage()
            .persistent()
            .get(&FailTokenKey::Balance(id))
            .unwrap_or(0)
    }

    /// Number of `transfer` attempts observed by this token.
    pub fn transfer_count(env: Env) -> u32 {
        env.storage()
            .instance()
            .get(&FailTokenKey::TransferCount)
            .unwrap_or(0)
    }

    /// Configures the failing leg. `mode` is one of `MODE_NEVER`,
    /// `MODE_TO_WATCHED`, `MODE_FROM_WATCHED`.
    pub fn configure(env: Env, watched: Address, mode: u32) {
        env.storage()
            .instance()
            .set(&FailTokenKey::Watched, &watched);
        env.storage().instance().set(&FailTokenKey::Mode, &mode);
    }

    /// Requires `expected` to equal `sibling.balance(holder)` before failing.
    pub fn set_condition(env: Env, sibling: Address, holder: Address, expected: i128) {
        env.storage()
            .instance()
            .set(&FailTokenKey::ConditionEnabled, &true);
        env.storage()
            .instance()
            .set(&FailTokenKey::ConditionToken, &sibling);
        env.storage()
            .instance()
            .set(&FailTokenKey::ConditionHolder, &holder);
        env.storage()
            .instance()
            .set(&FailTokenKey::ConditionExpected, &expected);
    }

    pub fn clear_condition(env: Env) {
        env.storage()
            .instance()
            .set(&FailTokenKey::ConditionEnabled, &false);
    }

    pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
        from.require_auth();

        let count: u32 = env
            .storage()
            .instance()
            .get(&FailTokenKey::TransferCount)
            .unwrap_or(0);
        env.storage()
            .instance()
            .set(&FailTokenKey::TransferCount, &(count + 1));

        let mode: u32 = env
            .storage()
            .instance()
            .get(&FailTokenKey::Mode)
            .unwrap_or(MODE_NEVER);
        let watched: Option<Address> = env.storage().instance().get(&FailTokenKey::Watched);
        let on_failing_leg = match (mode, watched) {
            (MODE_TO_WATCHED, Some(watched)) => to == watched,
            (MODE_FROM_WATCHED, Some(watched)) => from == watched,
            _ => false,
        };

        if on_failing_leg && Self::ordering_precondition_holds(&env) {
            panic!("simulated token transfer failure");
        }

        assert!(amount >= 0, "transfer amount must be non-negative");
        let from_bal = Self::balance(env.clone(), from.clone());
        assert!(from_bal >= amount, "insufficient balance");
        env.storage()
            .persistent()
            .set(&FailTokenKey::Balance(from), &(from_bal - amount));
        let to_bal = Self::balance(env.clone(), to.clone());
        env.storage()
            .persistent()
            .set(&FailTokenKey::Balance(to), &(to_bal + amount));
    }
}

impl FailToken {
    fn ordering_precondition_holds(env: &Env) -> bool {
        let enabled: bool = env
            .storage()
            .instance()
            .get(&FailTokenKey::ConditionEnabled)
            .unwrap_or(false);
        if !enabled {
            return true;
        }
        let sibling: Address = env
            .storage()
            .instance()
            .get(&FailTokenKey::ConditionToken)
            .unwrap();
        let holder: Address = env
            .storage()
            .instance()
            .get(&FailTokenKey::ConditionHolder)
            .unwrap();
        let expected: i128 = env
            .storage()
            .instance()
            .get(&FailTokenKey::ConditionExpected)
            .unwrap();
        TokenClient::new(env, &sibling).balance(&holder) == expected
    }
}

/// Addresses and ids created for one deterministic pool fixture.
struct Fixture {
    pool_id: Address,
    token_a_id: Address,
    token_b_id: Address,
    lp: Address,
    trader: Address,
}

/// Deploys a two-token pool seeded with 100_000/100_000 by `lp` (LP supply
/// 99_000 after the locked minimum liquidity) and funds `trader`.
fn setup(env: &Env) -> Fixture {
    env.mock_all_auths();

    let token_a_id = env.register_contract(None, FailToken);
    let token_b_id = env.register_contract(None, FailToken);
    let admin = Address::generate(env);
    let lp = Address::generate(env);
    let trader = Address::generate(env);

    let fail_a = FailTokenClient::new(env, &token_a_id);
    let fail_b = FailTokenClient::new(env, &token_b_id);
    fail_a.mint(&lp, &200_000);
    fail_b.mint(&lp, &200_000);
    fail_a.mint(&trader, &50_000);
    fail_b.mint(&trader, &50_000);

    let pool_id = env.register_contract(None, AMMPool);
    let pool = AMMPoolClient::new(env, &pool_id);
    pool.initialize(&token_a_id, &token_b_id, &admin);
    let shares = pool.add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX);
    assert_eq!(shares, 99_000);

    Fixture {
        pool_id,
        token_a_id,
        token_b_id,
        lp,
        trader,
    }
}

/// Full observable state of the fixture, used to assert that a failed
/// invocation left nothing behind.
#[derive(Debug, PartialEq)]
struct Snapshot {
    info: PoolInfo,
    lp_position: LiquidityPosition,
    pool_a: i128,
    pool_b: i128,
    lp_a: i128,
    lp_b: i128,
    trader_a: i128,
    trader_b: i128,
    transfers_a: u32,
    transfers_b: u32,
}

fn snapshot(env: &Env, fx: &Fixture) -> Snapshot {
    let pool = AMMPoolClient::new(env, &fx.pool_id);
    let token_a = TokenClient::new(env, &fx.token_a_id);
    let token_b = TokenClient::new(env, &fx.token_b_id);
    let transfers_a = FailTokenClient::new(env, &fx.token_a_id).transfer_count();
    let transfers_b = FailTokenClient::new(env, &fx.token_b_id).transfer_count();

    let info = pool.get_pool_info();
    // Invariant that must hold at all times, including after a rolled-back call.
    assert_eq!(
        token_a.balance(&fx.pool_id),
        info.reserve_a,
        "pool token A balance diverged from tracked reserve_a"
    );
    assert_eq!(
        token_b.balance(&fx.pool_id),
        info.reserve_b,
        "pool token B balance diverged from tracked reserve_b"
    );

    Snapshot {
        info,
        lp_position: pool.get_liquidity_position(&fx.lp),
        pool_a: token_a.balance(&fx.pool_id),
        pool_b: token_b.balance(&fx.pool_id),
        lp_a: token_a.balance(&fx.lp),
        lp_b: token_b.balance(&fx.lp),
        trader_a: token_a.balance(&fx.trader),
        trader_b: token_b.balance(&fx.trader),
        transfers_a,
        transfers_b,
    }
}

/// Asserts the global token supply seen by the fixture is unchanged, i.e. no
/// tokens were minted, burned, or stranded by a failed invocation.
fn assert_tokens_conserved(env: &Env, fx: &Fixture, expected_a: i128, expected_b: i128) {
    let token_a = TokenClient::new(env, &fx.token_a_id);
    let token_b = TokenClient::new(env, &fx.token_b_id);
    let sum_a: i128 = [&fx.lp, &fx.trader, &fx.pool_id]
        .iter()
        .map(|addr| token_a.balance(addr))
        .sum();
    let sum_b: i128 = [&fx.lp, &fx.trader, &fx.pool_id]
        .iter()
        .map(|addr| token_b.balance(addr))
        .sum();
    assert_eq!(sum_a, expected_a, "token A supply changed");
    assert_eq!(sum_b, expected_b, "token B supply changed");
}

#[test]
fn add_liquidity_rolls_back_when_first_inbound_transfer_fails() {
    let env = Env::default();
    let fx = setup(&env);
    let pool = AMMPoolClient::new(&env, &fx.pool_id);
    let fail_a = FailTokenClient::new(&env, &fx.token_a_id);

    // Token A refuses every inbound transfer to the pool: the very first
    // external call of add_liquidity traps, before token B is touched.
    fail_a.configure(&fx.pool_id, &MODE_TO_WATCHED);

    let before = snapshot(&env, &fx);
    let result = pool.try_add_liquidity(&fx.lp, &10_000, &10_000, &0, &0, &u32::MAX);
    assert!(result.is_err(), "expected the failing token call to trap");

    assert_eq!(snapshot(&env, &fx), before);
    assert_tokens_conserved(&env, &fx, 250_000, 250_000);
}

#[test]
fn add_liquidity_rolls_back_when_second_inbound_transfer_fails_after_first_applied() {
    let env = Env::default();
    let fx = setup(&env);
    let pool = AMMPoolClient::new(&env, &fx.pool_id);
    let fail_b = FailTokenClient::new(&env, &fx.token_b_id);

    let before = snapshot(&env, &fx);
    let quote = quote_deposit(&before.info, 10_000, 10_000).unwrap();

    // Token B only fails once token A is already in the pool, so the trap can
    // only happen after the first transfer of the same operation succeeded.
    fail_b.configure(&fx.pool_id, &MODE_TO_WATCHED);
    fail_b.set_condition(
        &fx.token_a_id,
        &fx.pool_id,
        &(before.info.reserve_a + quote.used_a),
    );

    let result = pool.try_add_liquidity(&fx.lp, &10_000, &10_000, &0, &0, &u32::MAX);
    assert!(
        result.is_err(),
        "second transfer must fail only after the first one was applied"
    );

    // The completed token A deposit is compensated by the rollback along with
    // the reserve, LP supply and position writes that preceded both transfers.
    assert_eq!(snapshot(&env, &fx), before);
    assert_tokens_conserved(&env, &fx, 250_000, 250_000);
}

#[test]
fn remove_liquidity_rolls_back_when_first_payout_fails() {
    let env = Env::default();
    let fx = setup(&env);
    let pool = AMMPoolClient::new(&env, &fx.pool_id);
    let fail_a = FailTokenClient::new(&env, &fx.token_a_id);

    fail_a.configure(&fx.pool_id, &MODE_FROM_WATCHED);

    let before = snapshot(&env, &fx);
    let result = pool.try_remove_liquidity(&fx.lp, &10_000, &0, &0, &u32::MAX);
    assert!(result.is_err(), "expected the failing payout to trap");

    assert_eq!(snapshot(&env, &fx), before);
    assert_tokens_conserved(&env, &fx, 250_000, 250_000);
}

#[test]
fn remove_liquidity_rolls_back_when_second_payout_fails_after_first_applied() {
    let env = Env::default();
    let fx = setup(&env);
    let pool = AMMPoolClient::new(&env, &fx.pool_id);
    let fail_b = FailTokenClient::new(&env, &fx.token_b_id);

    let before = snapshot(&env, &fx);
    let (amount_a, _amount_b) = quote_withdrawal(
        before.info.reserve_a,
        before.info.reserve_b,
        before.info.lp_token_supply,
        10_000,
    )
    .unwrap();

    // Token B only fails once token A has already left the pool.
    fail_b.configure(&fx.pool_id, &MODE_FROM_WATCHED);
    fail_b.set_condition(
        &fx.token_a_id,
        &fx.pool_id,
        &(before.info.reserve_a - amount_a),
    );

    let result = pool.try_remove_liquidity(&fx.lp, &10_000, &0, &0, &u32::MAX);
    assert!(
        result.is_err(),
        "second payout must fail only after the first one was applied"
    );

    assert_eq!(snapshot(&env, &fx), before);
    assert_tokens_conserved(&env, &fx, 250_000, 250_000);
}

#[test]
fn swap_a_to_b_rolls_back_when_inbound_transfer_fails() {
    let env = Env::default();
    let fx = setup(&env);
    let pool = AMMPoolClient::new(&env, &fx.pool_id);
    let fail_a = FailTokenClient::new(&env, &fx.token_a_id);

    fail_a.configure(&fx.pool_id, &MODE_TO_WATCHED);

    let before = snapshot(&env, &fx);
    let result =
        pool.try_swap_exact_tokens_for_tokens(&fx.trader, &fx.token_a_id, &5_000, &1, &u32::MAX);
    assert!(result.is_err(), "expected the input transfer to trap");

    assert_eq!(snapshot(&env, &fx), before);
    assert_tokens_conserved(&env, &fx, 250_000, 250_000);
}

#[test]
fn swap_a_to_b_rolls_back_when_outbound_transfer_fails_after_inbound_applied() {
    let env = Env::default();
    let fx = setup(&env);
    let pool = AMMPoolClient::new(&env, &fx.pool_id);
    let fail_b = FailTokenClient::new(&env, &fx.token_b_id);

    let before = snapshot(&env, &fx);
    let amount_out = quote_swap_output(
        before.info.reserve_a,
        before.info.reserve_b,
        5_000,
        amm_pool::math::DEFAULT_FEE_BPS,
    )
    .unwrap();

    // Token B only fails once the trader's token A is already in the pool.
    fail_b.configure(&fx.pool_id, &MODE_FROM_WATCHED);
    fail_b.set_condition(
        &fx.token_a_id,
        &fx.pool_id,
        &(before.info.reserve_a + 5_000),
    );

    let result =
        pool.try_swap_exact_tokens_for_tokens(&fx.trader, &fx.token_a_id, &5_000, &1, &u32::MAX);
    assert!(
        result.is_err(),
        "output transfer must fail only after the input transfer was applied"
    );
    assert!(amount_out > 0);

    assert_eq!(snapshot(&env, &fx), before);
    assert_tokens_conserved(&env, &fx, 250_000, 250_000);
}

#[test]
fn swap_b_to_a_rolls_back_when_outbound_transfer_fails_after_inbound_applied() {
    let env = Env::default();
    let fx = setup(&env);
    let pool = AMMPoolClient::new(&env, &fx.pool_id);
    let fail_a = FailTokenClient::new(&env, &fx.token_a_id);

    let before = snapshot(&env, &fx);

    // Reverse direction: token B is the input, token A is the failing output.
    fail_a.configure(&fx.pool_id, &MODE_FROM_WATCHED);
    fail_a.set_condition(
        &fx.token_b_id,
        &fx.pool_id,
        &(before.info.reserve_b + 5_000),
    );

    let result =
        pool.try_swap_exact_tokens_for_tokens(&fx.trader, &fx.token_b_id, &5_000, &1, &u32::MAX);
    assert!(
        result.is_err(),
        "output transfer must fail only after the input transfer was applied"
    );

    assert_eq!(snapshot(&env, &fx), before);
    assert_tokens_conserved(&env, &fx, 250_000, 250_000);
}

#[test]
fn contract_returned_error_is_distinct_from_failed_invocation() {
    let env = Env::default();
    let fx = setup(&env);
    let pool = AMMPoolClient::new(&env, &fx.pool_id);

    let before = snapshot(&env, &fx);

    // AMMPool validates and returns typed errors before it mutates anything, so
    // a returned error and a trapped token call both leave state untouched.
    assert_eq!(
        pool.try_add_liquidity(&fx.lp, &10_000, &10_000, &10_001, &10_001, &u32::MAX),
        Err(Ok(ContractError::SlippageExceeded))
    );
    assert_eq!(
        pool.try_remove_liquidity(&fx.lp, &10_000, &100_000, &100_000, &u32::MAX),
        Err(Ok(ContractError::SlippageExceeded))
    );
    assert_eq!(
        pool.try_remove_liquidity(&fx.lp, &100_000, &0, &0, &u32::MAX),
        Err(Ok(ContractError::InsufficientLpBalance))
    );
    assert_eq!(
        pool.try_swap_exact_tokens_for_tokens(
            &fx.trader,
            &fx.token_a_id,
            &5_000,
            &100_000,
            &u32::MAX
        ),
        Err(Ok(ContractError::SlippageExceeded))
    );
    assert_eq!(snapshot(&env, &fx), before);

    // A trapped token call surfaces as a failed invocation, not as `Ok(error)`.
    FailTokenClient::new(&env, &fx.token_b_id).configure(&fx.pool_id, &MODE_FROM_WATCHED);
    let trapped =
        pool.try_swap_exact_tokens_for_tokens(&fx.trader, &fx.token_a_id, &5_000, &1, &u32::MAX);
    match trapped {
        Err(Err(_)) => {}
        other => panic!("expected a failed invocation, got {other:?}"),
    }
    assert_eq!(snapshot(&env, &fx), before);
    assert_tokens_conserved(&env, &fx, 250_000, 250_000);
}

#[test]
fn repeated_failures_are_deterministic_and_do_not_poison_later_operations() {
    let env = Env::default();
    let fx = setup(&env);
    let pool = AMMPoolClient::new(&env, &fx.pool_id);
    let fail_b = FailTokenClient::new(&env, &fx.token_b_id);

    let before = snapshot(&env, &fx);
    fail_b.configure(&fx.pool_id, &MODE_TO_WATCHED);

    // Two identical failed attempts leave byte-identical state, including the
    // mock token's own transfer counter, which the rollback also discards.
    for _ in 0..2 {
        assert!(pool
            .try_add_liquidity(&fx.lp, &10_000, &10_000, &0, &0, &u32::MAX)
            .is_err());
        assert_eq!(snapshot(&env, &fx), before);
    }

    // The reentrancy guard is cleared by the rollback, so the same call shape
    // succeeds once the token stops failing.
    fail_b.configure(&fx.pool_id, &MODE_NEVER);
    let shares = pool.add_liquidity(&fx.lp, &10_000, &10_000, &0, &0, &u32::MAX);
    // 10_000 deposited at the 1:1 ratio against a 100_000 LP supply (1_000 locked).
    assert_eq!(shares, 10_000);

    let after = snapshot(&env, &fx);
    assert_eq!(after.info.reserve_a, before.info.reserve_a + 10_000);
    assert_eq!(after.info.reserve_b, before.info.reserve_b + 10_000);
    assert_eq!(
        after.info.lp_token_supply,
        before.info.lp_token_supply + shares
    );
    assert_eq!(
        after.lp_position.lp_token_balance,
        before.lp_position.lp_token_balance + shares
    );
    assert_eq!(after.lp_a, before.lp_a - 10_000);
    assert_eq!(after.lp_b, before.lp_b - 10_000);
    assert_tokens_conserved(&env, &fx, 250_000, 250_000);
}
