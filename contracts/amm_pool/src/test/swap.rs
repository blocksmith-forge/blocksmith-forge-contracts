use super::*;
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
