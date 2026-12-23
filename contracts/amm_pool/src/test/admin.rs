use super::*;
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
