#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, Map, String, Vec};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PoolDataKey {
    PoolInfo,
    LiquidityProvider(Address),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PoolInfo {
    pub token_a: Address,
    pub token_b: Address,
    pub reserve_a: i128,
    pub reserve_b: i128,
    pub total_liquidity: i128,
    pub lp_token_supply: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiquidityPosition {
    pub amount: i128,
    pub lp_token_balance: i128,
}

#[contract]
pub struct AMMPool;

#[contractimpl]
impl AMMPool {
    /// Initialize a new liquidity pool with two tokens
    pub fn initialize(env: Env, token_a: Address, token_b: Address) {
        let pool_key = PoolDataKey::PoolInfo;
        
        if env.storage().instance().has(&pool_key) {
            panic!("Pool already initialized");
        }

        let pool_info = PoolInfo {
            token_a: token_a.clone(),
            token_b: token_b.clone(),
            reserve_a: 0,
            reserve_b: 0,
            total_liquidity: 0,
            lp_token_supply: 0,
        };

        env.storage().instance().set(&pool_key, &pool_info);
    }

    /// Add liquidity to the pool
    /// Returns the amount of LP tokens minted
    pub fn add_liquidity(
        env: Env,
        provider: Address,
        amount_a: i128,
        amount_b: i128,
    ) -> i128 {
        provider.require_auth();

        let pool_key = PoolDataKey::PoolInfo;
        let mut pool_info: PoolInfo = env
            .storage()
            .instance()
            .get(&pool_key)
            .unwrap_or_else(|| panic!("Pool not initialized"));

        // Calculate LP tokens to mint based on the ratio
        let lp_tokens = if pool_info.lp_token_supply == 0 {
            // First liquidity provider - mint LP tokens equal to sqrt(amount_a * amount_b)
            (amount_a * amount_b).sqrt()
        } else {
            // Calculate based on existing reserves
            let ratio_a = amount_a * pool_info.lp_token_supply / pool_info.reserve_a;
            let ratio_b = amount_b * pool_info.lp_token_supply / pool_info.reserve_b;
            ratio_a.min(ratio_b)
        };

        // Update pool reserves
        pool_info.reserve_a += amount_a;
        pool_info.reserve_b += amount_b;
        pool_info.total_liquidity += amount_a + amount_b;
        pool_info.lp_token_supply += lp_tokens;

        env.storage().instance().set(&pool_key, &pool_info);

        // Update provider's liquidity position
        let provider_key = PoolDataKey::LiquidityProvider(provider.clone());
        let mut position: LiquidityPosition = env
            .storage()
            .instance()
            .get(&provider_key)
            .unwrap_or(LiquidityPosition {
                amount: 0,
                lp_token_balance: 0,
            });

        position.amount += amount_a + amount_b;
        position.lp_token_balance += lp_tokens;

        env.storage()
            .instance()
            .set(&provider_key, &position);

        lp_tokens
    }

    /// Remove liquidity from the pool
    /// Returns the amounts of token_a and token_b withdrawn
    pub fn remove_liquidity(
        env: Env,
        provider: Address,
        lp_token_amount: i128,
    ) -> (i128, i128) {
        provider.require_auth();

        let pool_key = PoolDataKey::PoolInfo;
        let mut pool_info: PoolInfo = env
            .storage()
            .instance()
            .get(&pool_key)
            .unwrap_or_else(|| panic!("Pool not initialized"));

        let provider_key = PoolDataKey::LiquidityProvider(provider.clone());
        let mut position: LiquidityPosition = env
            .storage()
            .instance()
            .get(&provider_key)
            .unwrap_or_else(|| panic!("No liquidity position found"));

        if position.lp_token_balance < lp_token_amount {
            panic!("Insufficient LP token balance");
        }

        // Calculate share of reserves to return
        let share = lp_token_amount as u128 / pool_info.lp_token_supply as u128;
        let amount_a = (pool_info.reserve_a as u128 * share) as i128;
        let amount_b = (pool_info.reserve_b as u128 * share) as i128;

        // Update pool reserves
        pool_info.reserve_a -= amount_a;
        pool_info.reserve_b -= amount_b;
        pool_info.total_liquidity -= amount_a + amount_b;
        pool_info.lp_token_supply -= lp_token_amount;

        env.storage().instance().set(&pool_key, &pool_info);

        // Update provider's position
        position.amount -= amount_a + amount_b;
        position.lp_token_balance -= lp_token_amount;

        env.storage()
            .instance()
            .set(&provider_key, &position);

        (amount_a, amount_b)
    }

    /// Swap exact tokens for tokens using constant product formula
    /// Returns the amount of output tokens received
    pub fn swap_exact_tokens_for_tokens(
        env: Env,
        trader: Address,
        token_in: Address,
        amount_in: i128,
        amount_out_min: i128,
    ) -> i128 {
        trader.require_auth();

        let pool_key = PoolDataKey::PoolInfo;
        let mut pool_info: PoolInfo = env
            .storage()
            .instance()
            .get(&pool_key)
            .unwrap_or_else(|| panic!("Pool not initialized"));

        // Determine which token is being swapped
        let (input_reserve, output_reserve) = if token_in == pool_info.token_a {
            (pool_info.reserve_a, pool_info.reserve_b)
        } else if token_in == pool_info.token_b {
            (pool_info.reserve_b, pool_info.reserve_a)
        } else {
            panic!("Invalid token for this pool");
        };

        // Apply 0.3% fee (3 basis points)
        let fee = amount_in * 3 / 1000;
        let amount_in_with_fee = amount_in - fee;

        // Calculate output using constant product formula: x * y = k
        // amount_out = (output_reserve * amount_in_with_fee) / (input_reserve + amount_in_with_fee)
        let amount_out = (output_reserve * amount_in_with_fee) / (input_reserve + amount_in_with_fee);

        if amount_out < amount_out_min {
            panic!("Slippage tolerance exceeded");
        }

        // Update pool reserves
        if token_in == pool_info.token_a {
            pool_info.reserve_a += amount_in;
            pool_info.reserve_b -= amount_out;
        } else {
            pool_info.reserve_b += amount_in;
            pool_info.reserve_a -= amount_out;
        }

        env.storage().instance().set(&pool_key, &pool_info);

        amount_out
    }

    /// Get current pool information
    pub fn get_pool_info(env: Env) -> PoolInfo {
        let pool_key = PoolDataKey::PoolInfo;
        env.storage()
            .instance()
            .get(&pool_key)
            .unwrap_or_else(|| panic!("Pool not initialized"))
    }

    /// Get liquidity position for a provider
    pub fn get_liquidity_position(env: Env, provider: Address) -> LiquidityPosition {
        let provider_key = PoolDataKey::LiquidityProvider(provider);
        env.storage()
            .instance()
            .get(&provider_key)
            .unwrap_or(LiquidityPosition {
                amount: 0,
                lp_token_balance: 0,
            })
    }
}
