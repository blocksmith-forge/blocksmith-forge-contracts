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

// ============================================================
// Issue #71 — Pin numeric ContractError discriminants
// ============================================================
//
// These numeric codes are part of the **public interface**. Integrators and
// off-chain tooling decode errors by number. The test below will fail at
// compile-time (via a constant assertion) or at test time if any variant is
// accidentally reordered or renumbered.
//
// DO NOT reorder, rename, or renumber existing variants without a semver-major
// release and a corresponding update to docs/API_REFERENCE.md.
#[cfg(test)]
mod discriminant_tests {
    use super::ContractError;

    #[test]
    fn error_discriminants_are_stable() {
        // Each assertion pins the wire value for a specific variant.
        // If any line fails, a client may silently misinterpret the error.
        assert_eq!(ContractError::AlreadyInitialized as u32, 1);
        assert_eq!(ContractError::NotInitialized as u32, 2);
        assert_eq!(ContractError::NotAuthorized as u32, 3);
        assert_eq!(ContractError::AdminNotSet as u32, 4);
        assert_eq!(ContractError::InvalidFeeRate as u32, 5);
        assert_eq!(ContractError::InvalidAmount as u32, 6);
        assert_eq!(ContractError::InvalidTokenPair as u32, 7);
        assert_eq!(ContractError::InvalidToken as u32, 8);
        assert_eq!(ContractError::InsufficientLpBalance as u32, 9);
        assert_eq!(ContractError::NoLiquidityPosition as u32, 10);
        assert_eq!(ContractError::SlippageExceeded as u32, 11);
        assert_eq!(ContractError::ArithmeticOverflow as u32, 12);
        assert_eq!(ContractError::DivisionByZero as u32, 13);
        assert_eq!(ContractError::InvalidReserve as u32, 14);
        assert_eq!(ContractError::InvalidPoolRatio as u32, 15);
        assert_eq!(ContractError::InsufficientLiquidity as u32, 16);
        assert_eq!(ContractError::InvalidOutput as u32, 17);
        assert_eq!(ContractError::AmountOutTooSmall as u32, 18);
        assert_eq!(ContractError::Reentrancy as u32, 19);
        assert_eq!(ContractError::DeadlineExpired as u32, 20);
        assert_eq!(ContractError::Paused as u32, 21);
        assert_eq!(ContractError::PendingAdminNotSet as u32, 22);
    }
}
