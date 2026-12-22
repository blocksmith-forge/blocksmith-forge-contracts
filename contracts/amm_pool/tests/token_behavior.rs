//! Integration tests covering representative SEP-41/SAC token transfer
//! behavior, failure/rollback semantics, and explicit unsupported token
//! limitations (fee-on-transfer and rebasing tokens).

use soroban_sdk::{
    contract, contractimpl, contracttype,
    testutils::Address as _,
    token::{StellarAssetClient, TokenClient},
    Address, Env,
};

use amm_pool::{AMMPool, AMMPoolClient, ContractError};

#[contracttype]
#[derive(Clone)]
enum TokenKey {
    Balance(Address),
    Revert,
    FeeBps,
}

mod standard_sep41_token {
    use super::*;
    /// Minimal representative SEP-41-compatible token contract implementing exact
    /// 1:1 `transfer` and `balance` semantics with `from.require_auth()`.
    #[contract]
    pub struct StandardSep41Token;

    #[contractimpl]
    impl StandardSep41Token {
        pub fn mint(env: Env, to: Address, amount: i128) {
            assert!(amount >= 0, "mint amount must be non-negative");
            let bal = Self::balance(env.clone(), to.clone());
            env.storage()
                .persistent()
                .set(&TokenKey::Balance(to), &(bal + amount));
        }

        pub fn balance(env: Env, id: Address) -> i128 {
            env.storage()
                .persistent()
                .get(&TokenKey::Balance(id))
                .unwrap_or(0)
        }

        pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
            from.require_auth();
            assert!(amount >= 0, "transfer amount must be non-negative");
            let from_bal = Self::balance(env.clone(), from.clone());
            assert!(from_bal >= amount, "insufficient balance");
            env.storage()
                .persistent()
                .set(&TokenKey::Balance(from), &(from_bal - amount));
            let to_bal = Self::balance(env.clone(), to.clone());
            env.storage()
                .persistent()
                .set(&TokenKey::Balance(to), &(to_bal + amount));
        }
    }
}

use standard_sep41_token::{StandardSep41Token, StandardSep41TokenClient};

mod reverting_token {
    use super::*;
    /// Exact 1:1 token contract that can be toggled to panic inside `transfer`,
    /// simulating a failing or reverting external token transfer.
    #[contract]
    pub struct RevertingToken;

    #[contractimpl]
    impl RevertingToken {
        pub fn set_revert(env: Env, revert: bool) {
            env.storage().instance().set(&TokenKey::Revert, &revert);
        }

        pub fn mint(env: Env, to: Address, amount: i128) {
            assert!(amount >= 0, "mint amount must be non-negative");
            let bal = Self::balance(env.clone(), to.clone());
            env.storage()
                .persistent()
                .set(&TokenKey::Balance(to), &(bal + amount));
        }

        pub fn balance(env: Env, id: Address) -> i128 {
            env.storage()
                .persistent()
                .get(&TokenKey::Balance(id))
                .unwrap_or(0)
        }

        pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
            from.require_auth();
            let should_revert: bool = env
                .storage()
                .instance()
                .get(&TokenKey::Revert)
                .unwrap_or(false);
            if should_revert {
                panic!("simulated token transfer failure");
            }
            assert!(amount >= 0, "transfer amount must be non-negative");
            let from_bal = Self::balance(env.clone(), from.clone());
            assert!(from_bal >= amount, "insufficient balance");
            env.storage()
                .persistent()
                .set(&TokenKey::Balance(from), &(from_bal - amount));
            let to_bal = Self::balance(env.clone(), to.clone());
            env.storage()
                .persistent()
                .set(&TokenKey::Balance(to), &(to_bal + amount));
        }
    }
}

use reverting_token::{RevertingToken, RevertingTokenClient};

mod unsupported_fee_on_transfer_token {
    use super::*;
    /// **UNSUPPORTED** token pattern: deducts a transfer fee so the recipient
    /// receives `amount - fee` while `from` is debited the full `amount`.
    /// Included solely to demonstrate reserve divergence and withdrawal failure.
    #[contract]
    pub struct UnsupportedFeeOnTransferToken;

    #[contractimpl]
    impl UnsupportedFeeOnTransferToken {
        pub fn configure(env: Env, fee_bps: i128) {
            assert!((0..=10_000).contains(&fee_bps), "invalid fee bps");
            env.storage().instance().set(&TokenKey::FeeBps, &fee_bps);
        }

        pub fn mint(env: Env, to: Address, amount: i128) {
            assert!(amount >= 0, "mint amount must be non-negative");
            let bal = Self::balance(env.clone(), to.clone());
            env.storage()
                .persistent()
                .set(&TokenKey::Balance(to), &(bal + amount));
        }

        pub fn balance(env: Env, id: Address) -> i128 {
            env.storage()
                .persistent()
                .get(&TokenKey::Balance(id))
                .unwrap_or(0)
        }

        pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
            from.require_auth();
            assert!(amount >= 0, "transfer amount must be non-negative");
            let from_bal = Self::balance(env.clone(), from.clone());
            assert!(from_bal >= amount, "insufficient balance");
            let fee_bps: i128 = env.storage().instance().get(&TokenKey::FeeBps).unwrap_or(0);
            let fee = (amount * fee_bps) / 10_000;
            let received = amount - fee;

            env.storage()
                .persistent()
                .set(&TokenKey::Balance(from), &(from_bal - amount));
            let to_bal = Self::balance(env.clone(), to.clone());
            env.storage()
                .persistent()
                .set(&TokenKey::Balance(to), &(to_bal + received));
        }
    }
}

use unsupported_fee_on_transfer_token::{
    UnsupportedFeeOnTransferToken, UnsupportedFeeOnTransferTokenClient,
};

mod unsupported_rebasing_token {
    use super::*;
    /// **UNSUPPORTED** token pattern: allows balances to mutate outside `transfer`
    /// (positive or negative rebases). Included solely to demonstrate balance vs.
    /// pool-reserve divergence.
    #[contract]
    pub struct UnsupportedRebasingToken;

    #[contractimpl]
    impl UnsupportedRebasingToken {
        pub fn mint(env: Env, to: Address, amount: i128) {
            assert!(amount >= 0, "mint amount must be non-negative");
            let bal = Self::balance(env.clone(), to.clone());
            env.storage()
                .persistent()
                .set(&TokenKey::Balance(to), &(bal + amount));
        }

        pub fn rebase_account(env: Env, account: Address, new_balance: i128) {
            assert!(new_balance >= 0, "rebased balance must be non-negative");
            env.storage()
                .persistent()
                .set(&TokenKey::Balance(account), &new_balance);
        }

        pub fn balance(env: Env, id: Address) -> i128 {
            env.storage()
                .persistent()
                .get(&TokenKey::Balance(id))
                .unwrap_or(0)
        }

        pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
            from.require_auth();
            assert!(amount >= 0, "transfer amount must be non-negative");
            let from_bal = Self::balance(env.clone(), from.clone());
            assert!(from_bal >= amount, "insufficient balance");
            env.storage()
                .persistent()
                .set(&TokenKey::Balance(from), &(from_bal - amount));
            let to_bal = Self::balance(env.clone(), to.clone());
            env.storage()
                .persistent()
                .set(&TokenKey::Balance(to), &(to_bal + amount));
        }
    }
}

use unsupported_rebasing_token::{UnsupportedRebasingToken, UnsupportedRebasingTokenClient};

#[test]
fn test_mixed_sac_and_sep41_token_pair_full_lifecycle() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let issuer = Address::generate(&env);
    let lp1 = Address::generate(&env);
    let lp2 = Address::generate(&env);
    let trader = Address::generate(&env);

    // Token A is a standard Stellar Asset Contract (SAC); Token B is a custom SEP-41 contract.
    let token_a_id = env.register_stellar_asset_contract_v2(issuer).address();
    let token_b_id = env.register_contract(None, StandardSep41Token);

    let sac_a = StellarAssetClient::new(&env, &token_a_id);
    let token_a = TokenClient::new(&env, &token_a_id);
    let sep41_b = StandardSep41TokenClient::new(&env, &token_b_id);
    let token_b = TokenClient::new(&env, &token_b_id);

    let initial_each = 500_000i128;
    for actor in [&lp1, &lp2, &trader] {
        sac_a.mint(actor, &initial_each);
        sep41_b.mint(actor, &initial_each);
    }
    let total_supply = initial_each * 3;

    let pool_id = env.register_contract(None, AMMPool);
    let pool = AMMPoolClient::new(&env, &pool_id);
    pool.initialize(&token_a_id, &token_b_id, &admin);

    // Initial + subsequent liquidity additions.
    let shares1 = pool.add_liquidity(&lp1, &200_000, &200_000, &0, &0, &u32::MAX);
    assert_eq!(shares1, 199_000);
    let shares2 = pool.add_liquidity(&lp2, &100_000, &120_000, &0, &0, &u32::MAX);
    assert_eq!(shares2, 100_000);

    // Swaps in both directions (SAC -> SEP-41 and SEP-41 -> SAC).
    let out_b = pool.swap_exact_tokens_for_tokens(&trader, &token_a_id, &30_000, &1, &u32::MAX);
    assert!(out_b > 0);
    let out_a = pool.swap_exact_tokens_for_tokens(&trader, &token_b_id, &25_000, &1, &u32::MAX);
    assert!(out_a > 0);

    // Both providers exit.
    let (w2a, w2b) = pool.remove_liquidity(&lp2, &shares2, &0, &0, &u32::MAX);
    assert!(w2a > 0 && w2b > 0);
    let (w1a, w1b) = pool.remove_liquidity(&lp1, &shares1, &0, &0, &u32::MAX);
    assert!(w1a > 0 && w1b > 0);

    // Verify exact reserve-to-balance matching and global token conservation.
    let info = pool.get_pool_info();
    assert_eq!(info.lp_token_supply, 1_000);
    assert_eq!(token_a.balance(&pool_id), info.reserve_a);
    assert_eq!(token_b.balance(&pool_id), info.reserve_b);

    let sum_a: i128 = [&lp1, &lp2, &trader, &pool_id]
        .iter()
        .map(|addr| token_a.balance(addr))
        .sum();
    let sum_b: i128 = [&lp1, &lp2, &trader, &pool_id]
        .iter()
        .map(|addr| token_b.balance(addr))
        .sum();
    assert_eq!(sum_a, total_supply);
    assert_eq!(sum_b, total_supply);
}

#[test]
fn test_sep41_token_pair_swap_quote_matches_execution_and_rejects_unknown_token() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let lp = Address::generate(&env);
    let trader = Address::generate(&env);

    let token_a_id = env.register_contract(None, StandardSep41Token);
    let token_b_id = env.register_contract(None, StandardSep41Token);
    let unknown_token_id = env.register_contract(None, StandardSep41Token);

    let sep41_a = StandardSep41TokenClient::new(&env, &token_a_id);
    let sep41_b = StandardSep41TokenClient::new(&env, &token_b_id);
    sep41_a.mint(&lp, &200_000);
    sep41_b.mint(&lp, &400_000);
    sep41_a.mint(&trader, &50_000);
    sep41_b.mint(&trader, &50_000);

    let pool_id = env.register_contract(None, AMMPool);
    let pool = AMMPoolClient::new(&env, &pool_id);

    // Identical SEP-41 pair is rejected at initialization.
    assert_eq!(
        pool.try_initialize(&token_a_id, &token_a_id, &admin),
        Err(Ok(ContractError::InvalidTokenPair))
    );

    pool.initialize(&token_a_id, &token_b_id, &admin);
    pool.add_liquidity(&lp, &200_000, &400_000, &0, &0, &u32::MAX);

    // Unknown token is rejected on both quote and swap.
    assert_eq!(
        pool.try_get_swap_quote(&unknown_token_id, &1_000),
        Err(Ok(ContractError::InvalidToken))
    );
    assert_eq!(
        pool.try_swap_exact_tokens_for_tokens(&trader, &unknown_token_id, &1_000, &0, &u32::MAX),
        Err(Ok(ContractError::InvalidToken))
    );

    // Quote matches actual swap execution in both directions.
    let quoted_b = pool.get_swap_quote(&token_a_id, &10_000);
    let actual_b = pool.swap_exact_tokens_for_tokens(&trader, &token_a_id, &10_000, &0, &u32::MAX);
    assert_eq!(actual_b, quoted_b);

    let quoted_a = pool.get_swap_quote(&token_b_id, &15_000);
    let actual_a = pool.swap_exact_tokens_for_tokens(&trader, &token_b_id, &15_000, &0, &u32::MAX);
    assert_eq!(actual_a, quoted_a);
}

#[test]
fn test_failing_token_transfer_rolls_back_pool_state_atomically() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let issuer = Address::generate(&env);
    let lp = Address::generate(&env);
    let trader = Address::generate(&env);

    let token_a_id = env.register_contract(None, RevertingToken);
    let token_b_id = env.register_stellar_asset_contract_v2(issuer).address();

    let rev_a = RevertingTokenClient::new(&env, &token_a_id);
    let token_a = TokenClient::new(&env, &token_a_id);
    let sac_b = StellarAssetClient::new(&env, &token_b_id);
    let token_b = TokenClient::new(&env, &token_b_id);

    rev_a.mint(&lp, &200_000);
    sac_b.mint(&lp, &200_000);
    rev_a.mint(&trader, &50_000);
    sac_b.mint(&trader, &50_000);

    let pool_id = env.register_contract(None, AMMPool);
    let pool = AMMPoolClient::new(&env, &pool_id);
    pool.initialize(&token_a_id, &token_b_id, &admin);

    let shares = pool.add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX);
    let info_before = pool.get_pool_info();

    // Enable simulated transfer panic on token A.
    rev_a.set_revert(&true);

    // 1. Failing add_liquidity rolls back reserves, LP position, and token B transfer.
    assert!(pool
        .try_add_liquidity(&lp, &10_000, &10_000, &0, &0, &u32::MAX)
        .is_err());
    assert_eq!(pool.get_pool_info(), info_before);
    assert_eq!(pool.get_liquidity_position(&lp).lp_token_balance, shares);
    assert_eq!(token_b.balance(&lp), 100_000);

    // 2. Failing inbound swap (token A -> token B) rolls back atomically.
    assert!(pool
        .try_swap_exact_tokens_for_tokens(&trader, &token_a_id, &5_000, &1, &u32::MAX)
        .is_err());
    assert_eq!(pool.get_pool_info(), info_before);
    assert_eq!(token_a.balance(&trader), 50_000);
    assert_eq!(token_b.balance(&trader), 50_000);

    // 3. Failing outbound swap (token B -> token A) rolls back atomically.
    assert!(pool
        .try_swap_exact_tokens_for_tokens(&trader, &token_b_id, &5_000, &1, &u32::MAX)
        .is_err());
    assert_eq!(pool.get_pool_info(), info_before);
    assert_eq!(token_a.balance(&trader), 50_000);
    assert_eq!(token_b.balance(&trader), 50_000);

    // 4. Failing remove_liquidity rolls back reserves and LP position.
    assert!(pool
        .try_remove_liquidity(&lp, &10_000, &0, &0, &u32::MAX)
        .is_err());
    assert_eq!(pool.get_pool_info(), info_before);
    assert_eq!(pool.get_liquidity_position(&lp).lp_token_balance, shares);

    // 5. Once token A stops reverting, operations succeed (reentrancy lock was not left set).
    rev_a.set_revert(&false);
    let (out_a, out_b) = pool.remove_liquidity(&lp, &shares, &0, &0, &u32::MAX);
    assert_eq!((out_a, out_b), (99_000, 99_000));
}

#[test]
fn test_insufficient_sender_balance_rolls_back_without_corrupting_reserves() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let issuer = Address::generate(&env);
    let lp = Address::generate(&env);
    let underfunded_trader = Address::generate(&env);

    let token_a_id = env.register_stellar_asset_contract_v2(issuer).address();
    let token_b_id = env.register_contract(None, StandardSep41Token);

    StellarAssetClient::new(&env, &token_a_id).mint(&lp, &100_000);
    let sep41_b = StandardSep41TokenClient::new(&env, &token_b_id);
    sep41_b.mint(&lp, &100_000);
    sep41_b.mint(&underfunded_trader, &500);

    let pool_id = env.register_contract(None, AMMPool);
    let pool = AMMPoolClient::new(&env, &pool_id);
    pool.initialize(&token_a_id, &token_b_id, &admin);
    pool.add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX);

    let info_before = pool.get_pool_info();

    // Trader attempts to swap 1_000 B while holding only 500 B.
    assert!(pool
        .try_swap_exact_tokens_for_tokens(&underfunded_trader, &token_b_id, &1_000, &1, &u32::MAX)
        .is_err());

    assert_eq!(pool.get_pool_info(), info_before);
    assert_eq!(
        TokenClient::new(&env, &token_b_id).balance(&underfunded_trader),
        500
    );
    assert_eq!(
        TokenClient::new(&env, &token_a_id).balance(&underfunded_trader),
        0
    );
}

#[test]
fn test_unsupported_fee_on_transfer_token_causes_reserve_divergence_and_withdrawal_failure() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let issuer = Address::generate(&env);
    let lp = Address::generate(&env);

    let token_a_id = env.register_contract(None, UnsupportedFeeOnTransferToken);
    let token_b_id = env.register_stellar_asset_contract_v2(issuer).address();

    let fot_a = UnsupportedFeeOnTransferTokenClient::new(&env, &token_a_id);
    fot_a.configure(&500); // 5% fee on every transfer
    fot_a.mint(&lp, &100_000);
    StellarAssetClient::new(&env, &token_b_id).mint(&lp, &100_000);

    let pool_id = env.register_contract(None, AMMPool);
    let pool = AMMPoolClient::new(&env, &pool_id);
    pool.initialize(&token_a_id, &token_b_id, &admin);

    // AMMPool records the nominal 100_000 deposit, but the pool actually received 95_000.
    let shares = pool.add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX);
    assert_eq!(shares, 99_000);

    let info = pool.get_pool_info();
    assert_eq!(info.reserve_a, 100_000);
    assert_eq!(
        TokenClient::new(&env, &token_a_id).balance(&pool_id),
        95_000
    );

    // Attempting to withdraw 99_000 of nominal reserve_a fails because the pool
    // only holds 95_000 of token A (demonstrating why fee-on-transfer is unsupported).
    assert!(pool
        .try_remove_liquidity(&lp, &shares, &0, &0, &u32::MAX)
        .is_err());
}

#[test]
fn test_unsupported_rebasing_token_causes_balance_reserve_divergence() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let issuer = Address::generate(&env);
    let lp = Address::generate(&env);

    let token_a_id = env.register_contract(None, UnsupportedRebasingToken);
    let token_b_id = env.register_stellar_asset_contract_v2(issuer).address();

    let rebase_a = UnsupportedRebasingTokenClient::new(&env, &token_a_id);
    let token_a = TokenClient::new(&env, &token_a_id);
    rebase_a.mint(&lp, &100_000);
    StellarAssetClient::new(&env, &token_b_id).mint(&lp, &100_000);

    let pool_id = env.register_contract(None, AMMPool);
    let pool = AMMPoolClient::new(&env, &pool_id);
    pool.initialize(&token_a_id, &token_b_id, &admin);

    let shares = pool.add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX);
    assert_eq!(shares, 99_000);

    // 1. Positive rebase (+20_000): pool balance rises to 120_000, but reserve_a stays 100_000.
    //    The 20_000 surplus is uncredited to LPs and cannot be withdrawn through AMMPool.
    rebase_a.rebase_account(&pool_id, &120_000);
    assert_eq!(pool.get_pool_info().reserve_a, 100_000);
    assert_eq!(token_a.balance(&pool_id), 120_000);

    // 2. Negative rebase (-50_000 from initial 100_000 -> 50_000): pool balance falls below
    //    tracked reserve_a (100_000), making full LP withdrawal (99_000) insolvent.
    rebase_a.rebase_account(&pool_id, &50_000);
    assert_eq!(pool.get_pool_info().reserve_a, 100_000);
    assert_eq!(token_a.balance(&pool_id), 50_000);
    assert!(pool
        .try_remove_liquidity(&lp, &shares, &0, &0, &u32::MAX)
        .is_err());
}
