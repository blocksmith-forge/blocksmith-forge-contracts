use soroban_sdk::{
    testutils::Address as _,
    token::{StellarAssetClient, TokenClient},
    Address, Env,
};

use amm_pool::{AMMPool, AMMPoolClient};

fn measure<T>(env: &Env, label: &str, operation: impl FnOnce() -> T) -> T {
    env.budget().reset_default();
    let result = operation();
    let cpu_instructions = env.budget().cpu_instruction_cost();
    println!("{label}: cpu_instructions={cpu_instructions}, ledger_reads=TODO, ledger_writes=TODO");
    result
}

#[test]
#[ignore = "run explicitly in CI to print benchmark measurements"]
fn benchmark_pool_entrypoints() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let next_admin = Address::generate(&env);
    let lp = Address::generate(&env);
    let trader = Address::generate(&env);
    let issuer = Address::generate(&env);
    let token_a_id = env
        .register_stellar_asset_contract_v2(issuer.clone())
        .address();
    let token_b_id = env.register_stellar_asset_contract_v2(issuer).address();
    let token_a = TokenClient::new(&env, &token_a_id);
    let sac_a = StellarAssetClient::new(&env, &token_a_id);
    let sac_b = StellarAssetClient::new(&env, &token_b_id);
    let pool_id = env.register_contract(None, AMMPool);
    let pool = AMMPoolClient::new(&env, &pool_id);

    sac_a.mint(&lp, &1_000_000);
    sac_b.mint(&lp, &1_000_000);
    sac_a.mint(&trader, &10_000);

    measure(&env, "initialize", || {
        pool.initialize(&token_a_id, &token_b_id, &admin)
    });
    let shares = measure(&env, "add_liquidity", || {
        pool.add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX)
    });
    measure(&env, "swap_exact_tokens_for_tokens", || {
        pool.swap_exact_tokens_for_tokens(&trader, &token_a_id, &1_000, &0, &u32::MAX)
    });
    measure(&env, "remove_liquidity", || {
        pool.remove_liquidity(&lp, &shares, &0, &0, &u32::MAX)
    });
    measure(&env, "set_fee_rate", || pool.set_fee_rate(&admin, &50));
    measure(&env, "propose_admin", || {
        pool.propose_admin(&admin, &next_admin)
    });
    measure(&env, "accept_admin", || pool.accept_admin(&next_admin));
    measure(&env, "pause", || pool.pause(&next_admin));
    measure(&env, "unpause", || pool.unpause(&next_admin));
    measure(&env, "get_pool_info", || pool.get_pool_info());
    measure(&env, "get_admin", || pool.get_admin());
    measure(&env, "get_fee_rate", || pool.get_fee_rate());
    measure(&env, "get_paused", || pool.get_paused());
    measure(&env, "get_liquidity_position", || {
        pool.get_liquidity_position(&lp)
    });
    measure(&env, "token_balance", || token_a.balance(&pool_id));
}
