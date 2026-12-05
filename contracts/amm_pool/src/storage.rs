//! Storage accessors, TTL lifecycle helpers, and reentrancy guard for the AMM pool.

use soroban_sdk::{Address, Env};

use crate::errors::ContractError;
use crate::math::DEFAULT_FEE_BPS;
use crate::types::{LiquidityPosition, PoolDataKey, PoolInfo};

/// Ledger threshold below which instance storage TTL is extended (~10 days at 5s/ledger).
pub const INSTANCE_TTL_THRESHOLD: u32 = 172_800;
/// Target ledger lifetime when extending instance storage TTL (~225 days at 5s/ledger).
pub const INSTANCE_TTL_EXTEND_TO: u32 = 3_888_000;
/// Ledger threshold below which persistent provider position TTL is extended.
pub const PERSISTENT_TTL_THRESHOLD: u32 = 172_800;
/// Target ledger lifetime when extending persistent provider position TTL.
pub const PERSISTENT_TTL_EXTEND_TO: u32 = 3_888_000;

/// Extends the contract instance storage TTL.
pub fn extend_instance_ttl(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_EXTEND_TO);
}

/// Extends the persistent storage TTL for a specific provider key if present.
pub fn extend_provider_ttl(env: &Env, key: &PoolDataKey) {
    if env.storage().persistent().has(key) {
        env.storage().persistent().extend_ttl(
            key,
            PERSISTENT_TTL_THRESHOLD,
            PERSISTENT_TTL_EXTEND_TO,
        );
    }
}

/// Returns `true` if the pool has been initialized.
pub fn has_pool_info(env: &Env) -> bool {
    env.storage().instance().has(&PoolDataKey::PoolInfo)
}

/// Reads [`PoolInfo`] from instance storage or returns [`ContractError::NotInitialized`].
pub fn read_pool_info(env: &Env) -> Result<PoolInfo, ContractError> {
    env.storage()
        .instance()
        .get(&PoolDataKey::PoolInfo)
        .ok_or(ContractError::NotInitialized)
}

/// Writes [`PoolInfo`] to instance storage.
pub fn write_pool_info(env: &Env, pool_info: &PoolInfo) {
    env.storage()
        .instance()
        .set(&PoolDataKey::PoolInfo, pool_info);
}

/// Reads the administrator address or returns [`ContractError::AdminNotSet`].
pub fn read_admin(env: &Env) -> Result<Address, ContractError> {
    env.storage()
        .instance()
        .get(&PoolDataKey::Admin)
        .ok_or(ContractError::AdminNotSet)
}

/// Writes the administrator address to instance storage.
pub fn write_admin(env: &Env, admin: &Address) {
    env.storage().instance().set(&PoolDataKey::Admin, admin);
}

/// Reads the proposed administrator or returns [`ContractError::PendingAdminNotSet`].
pub fn read_pending_admin(env: &Env) -> Result<Address, ContractError> {
    env.storage()
        .instance()
        .get(&PoolDataKey::PendingAdmin)
        .ok_or(ContractError::PendingAdminNotSet)
}

/// Stores a proposed administrator in instance storage.
pub fn write_pending_admin(env: &Env, admin: &Address) {
    env.storage()
        .instance()
        .set(&PoolDataKey::PendingAdmin, admin);
}

/// Reads the pause state, defaulting to `false`.
pub fn is_paused(env: &Env) -> bool {
    env.storage()
        .instance()
        .get(&PoolDataKey::Paused)
        .unwrap_or(false)
}

/// Stores the pool pause state in instance storage.
pub fn write_paused(env: &Env, paused: bool) {
    env.storage().instance().set(&PoolDataKey::Paused, &paused);
}

/// Reads the swap fee rate in basis points, defaulting to `DEFAULT_FEE_BPS`.
pub fn read_fee_rate(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&PoolDataKey::FeeRate)
        .unwrap_or(DEFAULT_FEE_BPS)
}

/// Writes the swap fee rate in basis points to instance storage.
pub fn write_fee_rate(env: &Env, fee_rate: u32) {
    env.storage()
        .instance()
        .set(&PoolDataKey::FeeRate, &fee_rate);
}

/// Reads a provider's [`LiquidityPosition`] from persistent storage, returning zero if absent.
pub fn read_position_or_default(env: &Env, provider: &Address) -> LiquidityPosition {
    let key = PoolDataKey::LiquidityProvider(provider.clone());
    env.storage()
        .persistent()
        .get(&key)
        .unwrap_or(LiquidityPosition {
            amount: 0,
            lp_token_balance: 0,
        })
}

/// Reads an existing provider's [`LiquidityPosition`] or returns [`ContractError::NoLiquidityPosition`].
pub fn read_position(env: &Env, provider: &Address) -> Result<LiquidityPosition, ContractError> {
    let key = PoolDataKey::LiquidityProvider(provider.clone());
    env.storage()
        .persistent()
        .get(&key)
        .ok_or(ContractError::NoLiquidityPosition)
}

/// Writes or removes a provider's [`LiquidityPosition`] in persistent storage and extends TTL.
pub fn write_or_prune_position(env: &Env, provider: &Address, position: &LiquidityPosition) {
    let key = PoolDataKey::LiquidityProvider(provider.clone());
    if position.lp_token_balance == 0 {
        env.storage().persistent().remove(&key);
        return;
    }
    env.storage().persistent().set(&key, position);
    extend_provider_ttl(env, &key);
}

/// Acquires the temporary-storage reentrancy guard.
pub fn enter_non_reentrant(env: &Env) -> Result<(), ContractError> {
    if env
        .storage()
        .temporary()
        .get::<_, bool>(&PoolDataKey::ReentrancyLock)
        .unwrap_or(false)
    {
        return Err(ContractError::Reentrancy);
    }
    env.storage()
        .temporary()
        .set(&PoolDataKey::ReentrancyLock, &true);
    Ok(())
}

/// Releases the temporary-storage reentrancy guard.
pub fn exit_non_reentrant(env: &Env) {
    env.storage()
        .temporary()
        .remove(&PoolDataKey::ReentrancyLock);
}
