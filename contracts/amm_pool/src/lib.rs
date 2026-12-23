#![no_std]
#![forbid(unsafe_code)]
// Contract code must return `ContractError` instead of aborting. Tests may still
// unwrap freely, so these lints apply only outside `cfg(test)`.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

//! Constant-product (`x * y = k`) Automated Market Maker contract for Stellar Soroban.

pub mod errors;
mod events;
pub mod math;
mod storage;
pub mod types;

use soroban_sdk::{contract, contractimpl, token::TokenClient, Address, Env};

pub use crate::errors::ContractError;
use crate::math::{
    checked_add, checked_div, checked_mul, checked_sub, quote_deposit, quote_swap_output,
    quote_withdrawal, validate_positive_amount, DEFAULT_FEE_BPS, MAX_FEE_BPS,
};
use crate::storage::{
    enter_non_reentrant, exit_non_reentrant, extend_instance_ttl, has_pool_info, is_paused,
    read_admin, read_fee_rate, read_pending_admin, read_pool_info, read_position,
    read_position_or_default, write_admin, write_fee_rate, write_or_prune_position, write_paused,
    write_pending_admin, write_pool_info,
};
pub use crate::types::{
    AdminEvent, FeeRateUpdatedEvent, InitializedEvent, LiquidityEvent, LiquidityPosition,
    PauseEvent, PoolDataKey, PoolInfo, SwapEvent,
};

#[cfg(test)]
mod test;

/// Constant-product AMM liquidity pool contract.
#[contract]
pub struct AMMPool;

#[contractimpl]
impl AMMPool {
    /// Initializes the pool for two distinct Soroban token addresses.
    ///
    /// Requires authorization from `admin`. May only be called once and sets the
    /// initial swap fee to `30` basis points (`0.30%`).
    ///
    /// # Errors
    /// - [`ContractError::AlreadyInitialized`] if the pool was already initialized.
    /// - [`ContractError::InvalidTokenPair`] if `token_a == token_b`.
    pub fn initialize(
        env: Env,
        token_a: Address,
        token_b: Address,
        admin: Address,
    ) -> Result<(), ContractError> {
        admin.require_auth();

        if has_pool_info(&env) {
            return Err(ContractError::AlreadyInitialized);
        }
        if token_a == token_b {
            return Err(ContractError::InvalidTokenPair);
        }

        let pool_info = PoolInfo {
            token_a: token_a.clone(),
            token_b: token_b.clone(),
            reserve_a: 0,
            reserve_b: 0,
            total_liquidity: 0,
            lp_token_supply: 0,
        };

        write_pool_info(&env, &pool_info);
        write_admin(&env, &admin);
        write_fee_rate(&env, DEFAULT_FEE_BPS);
        extend_instance_ttl(&env);

        events::emit_initialized(&env, token_a, token_b, admin, DEFAULT_FEE_BPS);
        Ok(())
    }

    /// Updates the swap fee rate in basis points.
    ///
    /// Requires authorization from the configured pool administrator.
    ///
    /// # Errors
    /// - [`ContractError::NotInitialized`] if the pool is not initialized.
    /// - [`ContractError::AdminNotSet`] if no administrator is stored.
    /// - [`ContractError::NotAuthorized`] if `admin` does not match the stored administrator.
    /// - [`ContractError::InvalidFeeRate`] if `fee_rate > 1_000` (10%).
    pub fn set_fee_rate(env: Env, admin: Address, fee_rate: u32) -> Result<(), ContractError> {
        admin.require_auth();

        if !has_pool_info(&env) {
            return Err(ContractError::NotInitialized);
        }
        require_admin(&env, &admin)?;
        if fee_rate > MAX_FEE_BPS {
            return Err(ContractError::InvalidFeeRate);
        }

        let old_fee_rate = read_fee_rate(&env);
        write_fee_rate(&env, fee_rate);
        extend_instance_ttl(&env);

        events::emit_fee_rate_updated(&env, admin, old_fee_rate, fee_rate);
        Ok(())
    }

    /// Proposes a two-step administrator transfer.
    ///
    /// The proposed address must call [`Self::accept_admin`] to complete it.
    pub fn propose_admin(
        env: Env,
        admin: Address,
        new_admin: Address,
    ) -> Result<(), ContractError> {
        admin.require_auth();
        if !has_pool_info(&env) {
            return Err(ContractError::NotInitialized);
        }
        require_admin(&env, &admin)?;
        write_pending_admin(&env, &new_admin);
        extend_instance_ttl(&env);
        events::emit_admin_event(&env, admin, new_admin, true);
        Ok(())
    }

    /// Accepts the pending administrator transfer.
    pub fn accept_admin(env: Env, new_admin: Address) -> Result<(), ContractError> {
        new_admin.require_auth();
        if !has_pool_info(&env) {
            return Err(ContractError::NotInitialized);
        }
        let pending_admin = read_pending_admin(&env)?;
        if pending_admin != new_admin {
            return Err(ContractError::NotAuthorized);
        }

        write_admin(&env, &new_admin);
        env.storage().instance().remove(&PoolDataKey::PendingAdmin);
        extend_instance_ttl(&env);
        events::emit_admin_event(&env, new_admin.clone(), new_admin, false);
        Ok(())
    }

    /// Pauses swaps and liquidity additions. Withdrawals remain available.
    pub fn pause(env: Env, admin: Address) -> Result<(), ContractError> {
        set_paused(env, admin, true)
    }

    /// Resumes swaps and liquidity additions.
    pub fn unpause(env: Env, admin: Address) -> Result<(), ContractError> {
        set_paused(env, admin, false)
    }

    /// Returns whether swaps and liquidity additions are paused.
    pub fn get_paused(env: Env) -> bool {
        is_paused(&env)
    }

    /// Returns the configured swap fee rate in basis points (defaults to `30`).
    pub fn get_fee_rate(env: Env) -> u32 {
        read_fee_rate(&env)
    }

    /// Returns the configured pool administrator address.
    ///
    /// # Errors
    /// - [`ContractError::AdminNotSet`] if the pool has not configured an administrator.
    pub fn get_admin(env: Env) -> Result<Address, ContractError> {
        read_admin(&env)
    }

    /// Returns the proposed administrator awaiting acceptance.
    ///
    /// A transfer is proposed with [`Self::propose_admin`] and completed by the
    /// proposed address calling [`Self::accept_admin`], which clears the value.
    ///
    /// # Errors
    /// - [`ContractError::PendingAdminNotSet`] if no administrator transfer is pending.
    pub fn get_pending_admin(env: Env) -> Result<Address, ContractError> {
        read_pending_admin(&env)
    }

    /// Deposits tokens into the pool and mints LP shares to `provider`.
    ///
    /// On the initial deposit, both `amount_a` and `amount_b` are deposited and
    /// `MINIMUM_LIQUIDITY` (`1_000`) shares are permanently locked in `lp_token_supply`.
    /// On subsequent deposits, the contract computes the optimal matched amounts up to
    /// `(amount_a, amount_b)` preserving the current reserve ratio and transfers only
    /// those matched amounts.
    ///
    /// # Errors
    /// - [`ContractError::InvalidAmount`] if either requested amount is non-positive or a minimum is negative.
    /// - [`ContractError::NotInitialized`] if the pool is not initialized.
    /// - [`ContractError::Paused`] if liquidity additions are paused.
    /// - [`ContractError::DeadlineExpired`] if the ledger sequence exceeds `deadline`.
    /// - [`ContractError::InvalidReserve`] if reserve invariants are violated.
    /// - [`ContractError::InvalidPoolRatio`] if matched amounts round down to zero.
    /// - [`ContractError::SlippageExceeded`] if a matched deposit is below either minimum.
    /// - [`ContractError::InsufficientLiquidity`] if minted LP shares are `<= 0`.
    /// - [`ContractError::ArithmeticOverflow`] on checked integer overflow.
    /// - [`ContractError::Reentrancy`] if reentered during token transfer.
    pub fn add_liquidity(
        env: Env,
        provider: Address,
        amount_a: i128,
        amount_b: i128,
        amount_a_min: i128,
        amount_b_min: i128,
        deadline: u32,
    ) -> Result<i128, ContractError> {
        provider.require_auth();
        validate_positive_amount(amount_a)?;
        validate_positive_amount(amount_b)?;
        validate_minimum_amount(amount_a_min)?;
        validate_minimum_amount(amount_b_min)?;
        check_deadline(&env, deadline)?;
        if is_paused(&env) {
            return Err(ContractError::Paused);
        }
        enter_non_reentrant(&env)?;

        let result = (|| {
            let mut pool_info = read_pool_info(&env)?;
            let quote = quote_deposit(&pool_info, amount_a, amount_b)?;
            if quote.used_a < amount_a_min || quote.used_b < amount_b_min {
                return Err(ContractError::SlippageExceeded);
            }

            let deposit_sum = checked_add(quote.used_a, quote.used_b)?;
            pool_info.reserve_a = checked_add(pool_info.reserve_a, quote.used_a)?;
            pool_info.reserve_b = checked_add(pool_info.reserve_b, quote.used_b)?;
            pool_info.total_liquidity = checked_add(pool_info.total_liquidity, deposit_sum)?;
            pool_info.lp_token_supply = quote.new_lp_supply;
            write_pool_info(&env, &pool_info);

            let mut position = read_position_or_default(&env, &provider);
            position.amount = checked_add(position.amount, deposit_sum)?;
            position.lp_token_balance = checked_add(position.lp_token_balance, quote.lp_tokens)?;
            write_or_prune_position(&env, &provider, &position);
            extend_instance_ttl(&env);

            let contract_address = env.current_contract_address();
            TokenClient::new(&env, &pool_info.token_a).transfer(
                &provider,
                &contract_address,
                &quote.used_a,
            );
            TokenClient::new(&env, &pool_info.token_b).transfer(
                &provider,
                &contract_address,
                &quote.used_b,
            );

            events::emit_liquidity(
                &env,
                provider,
                quote.used_a,
                quote.used_b,
                quote.lp_tokens,
                true,
            );
            Ok(quote.lp_tokens)
        })();

        exit_non_reentrant(&env);
        result
    }

    /// Burns `lp_token_amount` shares from `provider` and returns proportional token amounts.
    ///
    /// # Errors
    /// - [`ContractError::InvalidAmount`] if `lp_token_amount <= 0` or a minimum is negative.
    /// - [`ContractError::NotInitialized`] if the pool is not initialized.
    /// - [`ContractError::DeadlineExpired`] if the ledger sequence exceeds `deadline`.
    /// - [`ContractError::SlippageExceeded`] if either payout is below its minimum.
    /// - [`ContractError::NoLiquidityPosition`] if `provider` holds no position.
    /// - [`ContractError::InsufficientLpBalance`] if `provider` has fewer shares than requested.
    /// - [`ContractError::AmountOutTooSmall`] if either withdrawn token amount rounds to zero.
    /// - [`ContractError::InvalidReserve`] if pool reserves or supply are invalid.
    /// - [`ContractError::ArithmeticOverflow`] on checked integer overflow.
    /// - [`ContractError::Reentrancy`] if reentered during token transfer.
    pub fn remove_liquidity(
        env: Env,
        provider: Address,
        lp_token_amount: i128,
        amount_a_min: i128,
        amount_b_min: i128,
        deadline: u32,
    ) -> Result<(i128, i128), ContractError> {
        provider.require_auth();
        validate_positive_amount(lp_token_amount)?;
        validate_minimum_amount(amount_a_min)?;
        validate_minimum_amount(amount_b_min)?;
        check_deadline(&env, deadline)?;
        enter_non_reentrant(&env)?;

        let result = (|| {
            let mut pool_info = read_pool_info(&env)?;
            let mut position = read_position(&env, &provider)?;
            if position.lp_token_balance < lp_token_amount {
                return Err(ContractError::InsufficientLpBalance);
            }

            let prev_supply = pool_info.lp_token_supply;
            let prev_position_lp = position.lp_token_balance;
            let (amount_a, amount_b) = quote_withdrawal(
                pool_info.reserve_a,
                pool_info.reserve_b,
                prev_supply,
                lp_token_amount,
            )?;
            if amount_a < amount_a_min || amount_b < amount_b_min {
                return Err(ContractError::SlippageExceeded);
            }

            let burned_pool_basis = checked_div(
                checked_mul(pool_info.total_liquidity, lp_token_amount)?,
                prev_supply,
            )?;
            let burned_position_basis = checked_div(
                checked_mul(position.amount, lp_token_amount)?,
                prev_position_lp,
            )?;

            pool_info.reserve_a = checked_sub(pool_info.reserve_a, amount_a)?;
            pool_info.reserve_b = checked_sub(pool_info.reserve_b, amount_b)?;
            pool_info.total_liquidity = checked_sub(pool_info.total_liquidity, burned_pool_basis)?;
            pool_info.lp_token_supply = checked_sub(prev_supply, lp_token_amount)?;
            write_pool_info(&env, &pool_info);

            position.lp_token_balance = checked_sub(prev_position_lp, lp_token_amount)?;
            position.amount = checked_sub(position.amount, burned_position_basis)?;
            write_or_prune_position(&env, &provider, &position);
            extend_instance_ttl(&env);

            let contract_address = env.current_contract_address();
            TokenClient::new(&env, &pool_info.token_a).transfer(
                &contract_address,
                &provider,
                &amount_a,
            );
            TokenClient::new(&env, &pool_info.token_b).transfer(
                &contract_address,
                &provider,
                &amount_b,
            );

            events::emit_liquidity(&env, provider, amount_a, amount_b, lp_token_amount, false);
            Ok((amount_a, amount_b))
        })();

        exit_non_reentrant(&env);
        result
    }

    /// Swaps an exact `amount_in` of `token_in` for at least `amount_out_min` of the paired token.
    ///
    /// Fees remain in the pool reserves, accruing value to liquidity providers.
    ///
    /// # Errors
    /// - [`ContractError::InvalidAmount`] if `amount_in <= 0` or `amount_out_min < 0`.
    /// - [`ContractError::NotInitialized`] if the pool is not initialized.
    /// - [`ContractError::Paused`] if swaps are paused.
    /// - [`ContractError::DeadlineExpired`] if the ledger sequence exceeds `deadline`.
    /// - [`ContractError::InvalidToken`] if `token_in` is neither `token_a` nor `token_b`.
    /// - [`ContractError::InvalidReserve`] if either reserve is non-positive.
    /// - [`ContractError::InvalidOutput`] if the computed output rounds down to zero.
    /// - [`ContractError::SlippageExceeded`] if the computed output is below `amount_out_min`.
    /// - [`ContractError::ArithmeticOverflow`] on checked integer overflow.
    /// - [`ContractError::Reentrancy`] if reentered during token transfer.
    pub fn swap_exact_tokens_for_tokens(
        env: Env,
        trader: Address,
        token_in: Address,
        amount_in: i128,
        amount_out_min: i128,
        deadline: u32,
    ) -> Result<i128, ContractError> {
        trader.require_auth();
        validate_positive_amount(amount_in)?;
        if amount_out_min < 0 {
            return Err(ContractError::InvalidAmount);
        }
        check_deadline(&env, deadline)?;
        if is_paused(&env) {
            return Err(ContractError::Paused);
        }
        enter_non_reentrant(&env)?;

        let result = (|| {
            let mut pool_info = read_pool_info(&env)?;
            let (input_reserve, output_reserve, token_out, is_a_to_b) =
                if token_in == pool_info.token_a {
                    (
                        pool_info.reserve_a,
                        pool_info.reserve_b,
                        pool_info.token_b.clone(),
                        true,
                    )
                } else if token_in == pool_info.token_b {
                    (
                        pool_info.reserve_b,
                        pool_info.reserve_a,
                        pool_info.token_a.clone(),
                        false,
                    )
                } else {
                    return Err(ContractError::InvalidToken);
                };

            let fee_rate = read_fee_rate(&env);
            let amount_out = quote_swap_output(input_reserve, output_reserve, amount_in, fee_rate)?;
            if amount_out < amount_out_min {
                return Err(ContractError::SlippageExceeded);
            }

            if is_a_to_b {
                pool_info.reserve_a = checked_add(pool_info.reserve_a, amount_in)?;
                pool_info.reserve_b = checked_sub(pool_info.reserve_b, amount_out)?;
            } else {
                pool_info.reserve_b = checked_add(pool_info.reserve_b, amount_in)?;
                pool_info.reserve_a = checked_sub(pool_info.reserve_a, amount_out)?;
            }
            write_pool_info(&env, &pool_info);
            extend_instance_ttl(&env);

            let contract_address = env.current_contract_address();
            TokenClient::new(&env, &token_in).transfer(&trader, &contract_address, &amount_in);
            TokenClient::new(&env, &token_out).transfer(&contract_address, &trader, &amount_out);

            events::emit_swap(&env, trader, token_in, amount_in, token_out, amount_out);
            Ok(amount_out)
        })();

        exit_non_reentrant(&env);
        result
    }

    /// Returns the expected output amount for swapping `amount_in` of `token_in`.
    ///
    /// This entrypoint is strictly read-only: it requires no authorization, writes
    /// no storage, and does not extend storage TTLs.
    ///
    /// # Errors
    /// - [`ContractError::InvalidAmount`] if `amount_in <= 0`.
    /// - [`ContractError::NotInitialized`] if the pool is not initialized.
    /// - [`ContractError::InvalidToken`] if `token_in` is neither `token_a` nor `token_b`.
    /// - [`ContractError::InvalidReserve`] if either reserve is non-positive or output reaches reserve.
    /// - [`ContractError::InvalidFeeRate`] if the stored fee rate exceeds `MAX_FEE_BPS`.
    /// - [`ContractError::InvalidOutput`] if the computed output rounds down to zero.
    /// - [`ContractError::ArithmeticOverflow`] on checked integer overflow.
    pub fn get_swap_quote(
        env: Env,
        token_in: Address,
        amount_in: i128,
    ) -> Result<i128, ContractError> {
        validate_positive_amount(amount_in)?;
        let pool_info = read_pool_info(&env)?;
        let (input_reserve, output_reserve) = if token_in == pool_info.token_a {
            (pool_info.reserve_a, pool_info.reserve_b)
        } else if token_in == pool_info.token_b {
            (pool_info.reserve_b, pool_info.reserve_a)
        } else {
            return Err(ContractError::InvalidToken);
        };

        let fee_rate = read_fee_rate(&env);
        quote_swap_output(input_reserve, output_reserve, amount_in, fee_rate)
    }

    /// Returns the current pool reserves, token addresses, and LP share supply.
    ///
    /// # Errors
    /// - [`ContractError::NotInitialized`] if the pool has not been initialized.
    pub fn get_pool_info(env: Env) -> Result<PoolInfo, ContractError> {
        read_pool_info(&env)
    }

    /// Returns `provider`'s current liquidity position, or zeroes if none exists.
    pub fn get_liquidity_position(env: Env, provider: Address) -> LiquidityPosition {
        read_position_or_default(&env, &provider)
    }
}

fn require_admin(env: &Env, admin: &Address) -> Result<(), ContractError> {
    if read_admin(env)? != *admin {
        return Err(ContractError::NotAuthorized);
    }
    Ok(())
}

fn set_paused(env: Env, admin: Address, paused: bool) -> Result<(), ContractError> {
    admin.require_auth();
    if !has_pool_info(&env) {
        return Err(ContractError::NotInitialized);
    }
    require_admin(&env, &admin)?;
    write_paused(&env, paused);
    extend_instance_ttl(&env);
    events::emit_pause_event(&env, admin, paused);
    Ok(())
}

fn validate_minimum_amount(amount: i128) -> Result<(), ContractError> {
    if amount < 0 {
        return Err(ContractError::InvalidAmount);
    }
    Ok(())
}

fn check_deadline(env: &Env, deadline: u32) -> Result<(), ContractError> {
    if env.ledger().sequence() > deadline {
        return Err(ContractError::DeadlineExpired);
    }
    Ok(())
}
