use super::*;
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
