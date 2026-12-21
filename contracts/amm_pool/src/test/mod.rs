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
