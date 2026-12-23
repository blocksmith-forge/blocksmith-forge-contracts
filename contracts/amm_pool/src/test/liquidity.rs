use super::*;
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