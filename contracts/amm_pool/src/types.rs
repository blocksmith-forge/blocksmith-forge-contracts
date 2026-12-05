//! Storage keys, state records, and event payload types for the AMM pool.

use soroban_sdk::{contracttype, Address};

/// Storage keys used by [`crate::AMMPool`].
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PoolDataKey {
    /// Instance key storing [`PoolInfo`].
    PoolInfo,
    /// Persistent key storing a provider's [`LiquidityPosition`].
    LiquidityProvider(Address),
    /// Instance key storing the pool administrator [`Address`].
    Admin,
    /// Instance key storing the swap fee rate in basis points (`u32`).
    FeeRate,
    /// Instance key storing a proposed administrator address.
    PendingAdmin,
    /// Instance key storing the pool pause state.
    Paused,
    /// Temporary key guarding against reentrancy across external token calls.
    ReentrancyLock,
}

/// Accounting state and configured token pair of the AMM pool.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PoolInfo {
    /// Address of token A in the pool pair.
    pub token_a: Address,
    /// Address of token B in the pool pair.
    pub token_b: Address,
    /// Current tracked reserve of token A.
    pub reserve_a: i128,
    /// Current tracked reserve of token B.
    pub reserve_b: i128,
    /// Tracked nominal liquidity basis (sum of net deposited token units).
    pub total_liquidity: i128,
    /// Total LP shares issued (including the permanently locked `MINIMUM_LIQUIDITY`).
    pub lp_token_supply: i128,
}

/// Per-provider liquidity position stored in persistent storage.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiquidityPosition {
    /// Tracked nominal deposit basis for this provider.
    pub amount: i128,
    /// Provider's current LP share balance.
    pub lp_token_balance: i128,
}

/// Event emitted when a pool is initialized.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InitializedEvent {
    /// Address of token A in the pool.
    pub token_a: Address,
    /// Address of token B in the pool.
    pub token_b: Address,
    /// Administrator address configured for the pool.
    pub admin: Address,
    /// Initial swap fee rate in basis points.
    pub fee_rate: u32,
}

/// Event emitted when the administrator updates the swap fee rate.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeRateUpdatedEvent {
    /// Administrator authorizing the change.
    pub admin: Address,
    /// Previous swap fee rate in basis points.
    pub old_fee_rate: u32,
    /// New swap fee rate in basis points.
    pub new_fee_rate: u32,
}

/// Event emitted when an administrator transfer is proposed or accepted.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminEvent {
    /// Current administrator proposing or completing the transfer.
    pub admin: Address,
    /// Proposed or newly accepted administrator.
    pub new_admin: Address,
    /// `true` when this event records a proposal.
    pub proposed: bool,
}

/// Event emitted when the administrator pauses or resumes pool operations.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PauseEvent {
    /// Administrator authorizing the state change.
    pub admin: Address,
    /// Whether the pool is paused after this change.
    pub paused: bool,
}

/// Event emitted after a successful token swap.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwapEvent {
    /// Address of the trader executing the swap.
    pub trader: Address,
    /// Address of the token transferred into the pool.
    pub token_in: Address,
    /// Gross amount of `token_in` transferred from the trader.
    pub amount_in: i128,
    /// Address of the token transferred out to the trader.
    pub token_out: Address,
    /// Amount of `token_out` received by the trader.
    pub amount_out: i128,
}

/// Event emitted after a liquidity addition or removal.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiquidityEvent {
    /// Liquidity provider address.
    pub provider: Address,
    /// Amount of token A deposited or withdrawn.
    pub token_a_amount: i128,
    /// Amount of token B deposited or withdrawn.
    pub token_b_amount: i128,
    /// LP shares minted (when `is_add` is `true`) or burned (when `is_add` is `false`).
    pub lp_tokens: i128,
    /// `true` for liquidity additions, `false` for removals.
    pub is_add: bool,
}
