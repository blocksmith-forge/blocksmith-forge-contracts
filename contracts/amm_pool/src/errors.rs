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
    // Internally unreachable via public entrypoints: every caller validates
    // divisors > 0 before calling `math::checked_div` (returning `InvalidReserve`
    // or `InvalidAmount` first). Covered directly via `math::checked_div` unit tests.
    /// An arithmetic operation attempted to divide by zero.
    DivisionByZero = 13,
    /// Pool reserves are inconsistent or insufficient for the operation.
    InvalidReserve = 14,
    // Internally unreachable via public entrypoints: `add_liquidity` enforces
    // `amount_a > 0` and `amount_b > 0` (`InvalidAmount`), `quote_deposit` enforces
    // positive reserves (`InvalidReserve`), and `div_ceil` on positive inputs is
    // always >= 1. Covered directly via `math::quote_deposit` unit tests.
    /// Deposit amounts are too small to match the pool ratio with positive tokens.
    InvalidPoolRatio = 15,
    /// Computed LP shares or effective swap input is below the minimum threshold.
    InsufficientLiquidity = 16,
    /// Computed swap output is non-positive.
    InvalidOutput = 17,
    /// Burned LP shares would yield zero of at least one underlying token.
    AmountOutTooSmall = 18,
    // Defense-in-depth guard: the Soroban host blocks direct contract re-entry at
    // the runtime layer before `enter_non_reentrant` executes, so a live callback
    // aborts with a host error. Entrypoint propagation of `ContractError::Reentrancy`
    // is verified directly with the temporary lock active in unit tests.
    /// A reentrant call into the pool was detected during an external token transfer.
    Reentrancy = 19,
    /// The transaction deadline is earlier than the current ledger sequence.
    DeadlineExpired = 20,
    /// Liquidity additions and swaps are disabled while the pool is paused.
    Paused = 21,
    /// No pending administrator transfer has been proposed.
    PendingAdminNotSet = 22,
}

#[cfg(test)]
mod discriminant_tests {
    use super::ContractError;

    // Generate both the cases and an exhaustive match from the same list.
    // New errors need an explicit code here and in docs/API_REFERENCE.md#errors.
    macro_rules! check_codes {
        ($($variant:ident => $code:literal),+ $(,)?) => {{
            let errors = [$(ContractError::$variant),+];
            let codes = errors.map(|error| error as u32);
            for (i, error) in errors.into_iter().enumerate() {
                let expected = match error {
                    $(ContractError::$variant => $code),+
                };
                let actual = codes[i];
                assert!(
                    !codes[..i].contains(&actual),
                    "duplicate code {actual} for {error:?}"
                );
                assert_eq!(actual, expected, "wire code changed for {error:?}");
            }
        }};
    }

    #[test]
    fn error_discriminants_are_stable() {
        check_codes! {
            AlreadyInitialized => 1,
            NotInitialized => 2,
            NotAuthorized => 3,
            AdminNotSet => 4,
            InvalidFeeRate => 5,
            InvalidAmount => 6,
            InvalidTokenPair => 7,
            InvalidToken => 8,
            InsufficientLpBalance => 9,
            NoLiquidityPosition => 10,
            SlippageExceeded => 11,
            ArithmeticOverflow => 12,
            DivisionByZero => 13,
            InvalidReserve => 14,
            InvalidPoolRatio => 15,
            InsufficientLiquidity => 16,
            InvalidOutput => 17,
            AmountOutTooSmall => 18,
            Reentrancy => 19,
            DeadlineExpired => 20,
            Paused => 21,
            PendingAdminNotSet => 22,
        }
    }
}
