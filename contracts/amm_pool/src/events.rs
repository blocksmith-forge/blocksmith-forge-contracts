//! Soroban event emission helpers for [`crate::AMMPool`].

use soroban_sdk::{symbol_short, Address, Env};

use crate::types::{
    AdminEvent, FeeRateUpdatedEvent, InitializedEvent, LiquidityEvent, PauseEvent, SwapEvent,
};

/// Emits an `init` event when a pool is initialized.
pub fn emit_initialized(
    env: &Env,
    token_a: Address,
    token_b: Address,
    admin: Address,
    fee_rate: u32,
) {
    let event = InitializedEvent {
        token_a: token_a.clone(),
        token_b: token_b.clone(),
        admin: admin.clone(),
        fee_rate,
    };
    env.events()
        .publish((symbol_short!("init"), admin, token_a, token_b), event);
}

/// Emits a `fee_upd` event when the administrator updates the fee rate.
pub fn emit_fee_rate_updated(env: &Env, admin: Address, old_fee_rate: u32, new_fee_rate: u32) {
    let event = FeeRateUpdatedEvent {
        admin: admin.clone(),
        old_fee_rate,
        new_fee_rate,
    };
    env.events()
        .publish((symbol_short!("fee_upd"), admin), event);
}

/// Emits an administrator transfer proposal or acceptance event.
pub fn emit_admin_event(env: &Env, admin: Address, new_admin: Address, proposed: bool) {
    let event = AdminEvent {
        admin: admin.clone(),
        new_admin: new_admin.clone(),
        proposed,
    };
    let topic = if proposed {
        symbol_short!("adm_prop")
    } else {
        symbol_short!("adm_acc")
    };
    env.events().publish((topic, admin, new_admin), event);
}

/// Emits a pool pause-state event.
pub fn emit_pause_event(env: &Env, admin: Address, paused: bool) {
    let event = PauseEvent {
        admin: admin.clone(),
        paused,
    };
    env.events().publish((symbol_short!("pause"), admin), event);
}

/// Emits a `liq_add` or `liq_rem` event for liquidity changes.
pub fn emit_liquidity(
    env: &Env,
    provider: Address,
    token_a_amount: i128,
    token_b_amount: i128,
    lp_tokens: i128,
    is_add: bool,
) {
    let topic = if is_add {
        symbol_short!("liq_add")
    } else {
        symbol_short!("liq_rem")
    };
    let event = LiquidityEvent {
        provider: provider.clone(),
        token_a_amount,
        token_b_amount,
        lp_tokens,
        is_add,
    };
    env.events().publish((topic, provider), event);
}

/// Emits a `swap` event after a successful swap.
pub fn emit_swap(
    env: &Env,
    trader: Address,
    token_in: Address,
    amount_in: i128,
    token_out: Address,
    amount_out: i128,
) {
    let event = SwapEvent {
        trader: trader.clone(),
        token_in: token_in.clone(),
        amount_in,
        token_out: token_out.clone(),
        amount_out,
    };
    env.events()
        .publish((symbol_short!("swap"), trader, token_in, token_out), event);
}
