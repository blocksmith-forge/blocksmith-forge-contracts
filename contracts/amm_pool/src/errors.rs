//! Typed contract error definitions for the AMM pool contract.

use soroban_sdk::contracterror;

/// Typed errors returned by [`crate::AMMPool`] entrypoints.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum ContractError {
    /// The pool has already been initialized.
    AlreadyInitialized = 1,
    /// The pool has not been initialized yet.
    NotInitialized = 2,
    /// The caller is not authorized to perform the requested action.
    NotAuthorized = 3,
    /// No administrator address has been configured in instance storage.
    AdminNotSet = 4,
    /// The supplied fee rate exceeds `MAX_FEE_BPS`.
    InvalidFeeRate = 5,
    /// A token amount, LP amount, or minimum amount is invalid.
    InvalidAmount = 6,
    /// `token_a` and `token_b` must be distinct addresses.
    InvalidTokenPair = 7,
    /// The provided `token_in` address is not part of this pool.
    InvalidToken = 8,
    /// The provider does not hold enough LP shares for the withdrawal.
    InsufficientLpBalance = 9,
    /// The provider has no active liquidity position in this pool.
    NoLiquidityPosition = 10,
    /// A swap output or liquidity amount is below the caller's minimum.
    SlippageExceeded = 11,
    /// An arithmetic operation overflowed or underflowed `i128`.
    ArithmeticOverflow = 12,
    /// An arithmetic operation attempted to divide by zero.
    DivisionByZero = 13,
    /// Pool reserves are inconsistent or insufficient for the operation.
    InvalidReserve = 14,
    /// Deposit amounts are too small to match the pool ratio with positive tokens.
    InvalidPoolRatio = 15,
    /// Computed LP shares or effective swap input is below the minimum threshold.
    InsufficientLiquidity = 16,
    /// Computed swap output is non-positive.
    InvalidOutput = 17,
    /// Burned LP shares would yield zero of at least one underlying token.
    AmountOutTooSmall = 18,
    /// A reentrant call into the pool was detected during an external token transfer.
    Reentrancy = 19,
    /// The transaction deadline is earlier than the current ledger sequence.
    DeadlineExpired = 20,
    /// Liquidity additions and swaps are disabled while the pool is paused.
    Paused = 21,
    /// No pending administrator transfer has been proposed.
    PendingAdminNotSet = 22,
}
