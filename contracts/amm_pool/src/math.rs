//! Checked constant-product AMM arithmetic and validation helpers.

// Every arithmetic operator in this module must be checked or carry a written
// justification. CI runs clippy with `-D warnings`, so new findings fail the build.
#![warn(clippy::arithmetic_side_effects)]

use crate::errors::ContractError;
use crate::types::PoolInfo;

/// Default swap fee in basis points (`0.30%`).
pub const DEFAULT_FEE_BPS: u32 = 30;
/// Maximum configurable swap fee in basis points (`10.00%`).
pub const MAX_FEE_BPS: u32 = 1_000;
/// Basis points denominator (`100.00%`).
pub const BPS_DENOMINATOR: i128 = 10_000;
/// Minimum LP shares permanently locked in `lp_token_supply` on pool creation.
pub const MINIMUM_LIQUIDITY: i128 = 1_000;

/// Result of computing matched deposit amounts and minted LP shares.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct DepositQuote {
    /// Exact amount of token A to transfer from the provider.
    pub used_a: i128,
    /// Exact amount of token B to transfer from the provider.
    pub used_b: i128,
    /// LP shares credited to the provider.
    pub lp_tokens: i128,
    /// Total LP supply after minting (includes `MINIMUM_LIQUIDITY` on first deposit).
    pub new_lp_supply: i128,
}

/// Ensures `amount` is strictly positive (`> 0`).
///
/// # Examples
///
/// ```
/// use amm_pool::math::validate_positive_amount;
/// assert_eq!(validate_positive_amount(5), Ok(()));
/// ```
pub fn validate_positive_amount(amount: i128) -> Result<(), ContractError> {
    if amount <= 0 {
        return Err(ContractError::InvalidAmount);
    }
    Ok(())
}

/// Computes `left + right`, returning [`ContractError::ArithmeticOverflow`] on overflow.
///
/// # Examples
///
/// ```
/// use amm_pool::math::checked_add;
/// assert_eq!(checked_add(40, 2), Ok(42));
/// ```
pub fn checked_add(left: i128, right: i128) -> Result<i128, ContractError> {
    left.checked_add(right)
        .ok_or(ContractError::ArithmeticOverflow)
}

/// Computes `left - right`, returning [`ContractError::ArithmeticOverflow`] on underflow.
///
/// # Examples
///
/// ```
/// use amm_pool::math::checked_sub;
/// assert_eq!(checked_sub(10, 3), Ok(7));
/// ```
pub fn checked_sub(left: i128, right: i128) -> Result<i128, ContractError> {
    left.checked_sub(right)
        .ok_or(ContractError::ArithmeticOverflow)
}

/// Computes `left * right`, returning [`ContractError::ArithmeticOverflow`] on overflow.
///
/// # Examples
///
/// ```
/// use amm_pool::math::checked_mul;
/// assert_eq!(checked_mul(6, 7), Ok(42));
/// ```
pub fn checked_mul(left: i128, right: i128) -> Result<i128, ContractError> {
    left.checked_mul(right)
        .ok_or(ContractError::ArithmeticOverflow)
}

/// Computes `left / right`, rejecting zero divisors with [`ContractError::DivisionByZero`].
///
/// # Examples
///
/// ```
/// use amm_pool::math::checked_div;
/// assert_eq!(checked_div(17, 5), Ok(3));
/// ```
pub fn checked_div(left: i128, right: i128) -> Result<i128, ContractError> {
    if right == 0 {
        return Err(ContractError::DivisionByZero);
    }
    left.checked_div(right)
        .ok_or(ContractError::ArithmeticOverflow)
}

/// Computes `floor(sqrt(value))` for non-negative `i128` inputs without multiplication overflow.
///
/// # Examples
///
/// ```
/// use amm_pool::math::integer_sqrt;
/// assert_eq!(integer_sqrt(99), 9);
/// ```
pub fn integer_sqrt(value: i128) -> i128 {
    if value <= 0 {
        return 0;
    }
    let mut low = 1i128;
    // `sqrt(value) < 2^ceil(bits/2)`, where `bits` is value's bit length. Starting the
    // search from this bound instead of `value` itself roughly halves the number of
    // iterations (e.g. ~64 instead of ~127 for `i128::MAX`) without changing the result.
    // SAFETY (underflow): `leading_zeros()` is at most `i128::BITS`, so the
    // subtraction cannot go below zero.
    #[allow(clippy::arithmetic_side_effects)]
    let bits = i128::BITS - value.leading_zeros();
    // SAFETY (shift): `value > 0`, so `bits` is in `[1, 127]` and the shift amount
    // `bits.div_ceil(2)` is in `[1, 64]`, well below `i128::BITS`; `1 << 64` fits.
    #[allow(clippy::arithmetic_side_effects)]
    let mut high = 1i128 << bits.div_ceil(2);
    let mut result = 0i128;
    // Loop invariant: `1 <= low` and `high <= 2^64`, so whenever the loop body
    // runs, `mid` is in `[low, high]` and therefore `1 <= mid <= 2^64`.
    while low <= high {
        // SAFETY (overflow): `high - low` is in `[0, 2^64)` because `low <= high`
        // and both are positive; halving it and adding it back to `low` yields a
        // value in `[low, high]`, so neither step can overflow.
        #[allow(clippy::arithmetic_side_effects)]
        let mid = low + (high - low) / 2;
        // SAFETY (division): `mid >= 1`, so the divisor is never zero, and
        // `value / mid` cannot overflow because neither operand is negative.
        #[allow(clippy::arithmetic_side_effects)]
        let fits = mid <= value / mid;
        if fits {
            result = mid;
            // SAFETY (overflow): `mid <= 2^64`, so `mid + 1` cannot overflow `i128`.
            #[allow(clippy::arithmetic_side_effects)]
            {
                low = mid + 1;
            }
        } else {
            // SAFETY (underflow): `mid >= 1`, so `mid - 1 >= 0`.
            #[allow(clippy::arithmetic_side_effects)]
            {
                high = mid - 1;
            }
        }
    }
    result
}

/// Computes matched deposit amounts and LP shares for an initial or subsequent deposit.
///
/// The initial LP supply is `floor(sqrt(amount_a * amount_b))`; subsequent minting
/// rounds down so existing LPs are not diluted. For subsequent deposits, the
/// reserve-matched input amount rounds up so the pool does not accept less than
/// the proportional reserve value required for the chosen limiting token.
///
/// # Examples
///
/// ```
/// use amm_pool::math::quote_deposit;
/// use amm_pool::PoolInfo;
/// use soroban_sdk::{testutils::Address as _, Address, Env};
/// let env = Env::default();
/// let pool = PoolInfo {
///     token_a: Address::generate(&env),
///     token_b: Address::generate(&env),
///     reserve_a: 0,
///     reserve_b: 0,
///     total_liquidity: 0,
///     lp_token_supply: 0,
/// };
/// let quote = quote_deposit(&pool, 4_000, 9_000).unwrap();
/// assert_eq!(quote.new_lp_supply, 6_000);
/// assert_eq!(quote.lp_tokens, 5_000); // 1,000 shares stay locked.
/// ```
pub fn quote_deposit(
    pool_info: &PoolInfo,
    amount_a: i128,
    amount_b: i128,
) -> Result<DepositQuote, ContractError> {
    if pool_info.lp_token_supply == 0 {
        if pool_info.reserve_a != 0 || pool_info.reserve_b != 0 {
            return Err(ContractError::InvalidReserve);
        }
        let product = checked_mul(amount_a, amount_b)?;
        let liquidity = integer_sqrt(product);
        if liquidity <= MINIMUM_LIQUIDITY {
            return Err(ContractError::InsufficientLiquidity);
        }
        // Permanently lock MINIMUM_LIQUIDITY in lp_token_supply so the pool cannot
        // be drained back to 0 supply and manipulated via share-inflation attacks.
        let lp_tokens = checked_sub(liquidity, MINIMUM_LIQUIDITY)?;
        return Ok(DepositQuote {
            used_a: amount_a,
            used_b: amount_b,
            lp_tokens,
            new_lp_supply: liquidity,
        });
    }

    if pool_info.reserve_a <= 0 || pool_info.reserve_b <= 0 {
        return Err(ContractError::InvalidReserve);
    }

    let (used_a, used_b) =
        compute_optimal_amounts(amount_a, amount_b, pool_info.reserve_a, pool_info.reserve_b)?;

    // Both proportional share estimates round down; minting the smaller estimate
    // favors the pool and prevents an LP from receiving excess shares.
    let ratio_a = checked_div(
        checked_mul(used_a, pool_info.lp_token_supply)?,
        pool_info.reserve_a,
    )?;
    let ratio_b = checked_div(
        checked_mul(used_b, pool_info.lp_token_supply)?,
        pool_info.reserve_b,
    )?;
    let lp_tokens = ratio_a.min(ratio_b);
    if lp_tokens <= 0 {
        return Err(ContractError::InsufficientLiquidity);
    }

    Ok(DepositQuote {
        used_a,
        used_b,
        lp_tokens,
        new_lp_supply: checked_add(pool_info.lp_token_supply, lp_tokens)?,
    })
}

/// Matches `(amount_a, amount_b)` to the reserve ratio without exceeding either input.
///
/// The required counterpart token rounds up, favoring the pool by avoiding
/// underpayment caused by integer truncation.
fn compute_optimal_amounts(
    amount_a: i128,
    amount_b: i128,
    reserve_a: i128,
    reserve_b: i128,
) -> Result<(i128, i128), ContractError> {
    let optimal_b = div_ceil(checked_mul(amount_a, reserve_b)?, reserve_a)?;
    if optimal_b <= amount_b {
        if optimal_b <= 0 {
            return Err(ContractError::InvalidPoolRatio);
        }
        return Ok((amount_a, optimal_b));
    }

    let optimal_a = div_ceil(checked_mul(amount_b, reserve_a)?, reserve_b)?;
    if optimal_a <= 0 {
        return Err(ContractError::InvalidPoolRatio);
    }
    Ok((optimal_a, amount_b))
}

/// Computes underlying token withdrawal amounts for burning `lp_token_amount` shares.
///
/// Both payouts round down, favoring the pool and ensuring withdrawals never
/// transfer more than the burned shares' proportional reserves.
///
/// # Examples
///
/// ```
/// use amm_pool::math::quote_withdrawal;
/// assert_eq!(quote_withdrawal(20_000, 40_000, 10_000, 500), Ok((1_000, 2_000)));
/// ```
pub fn quote_withdrawal(
    reserve_a: i128,
    reserve_b: i128,
    lp_token_supply: i128,
    lp_token_amount: i128,
) -> Result<(i128, i128), ContractError> {
    if lp_token_supply <= 0 || reserve_a <= 0 || reserve_b <= 0 {
        return Err(ContractError::InvalidReserve);
    }

    let amount_a = checked_div(checked_mul(reserve_a, lp_token_amount)?, lp_token_supply)?;
    let amount_b = checked_div(checked_mul(reserve_b, lp_token_amount)?, lp_token_supply)?;
    if amount_a <= 0 || amount_b <= 0 {
        return Err(ContractError::AmountOutTooSmall);
    }
    if amount_a > reserve_a || amount_b > reserve_b {
        return Err(ContractError::InvalidReserve);
    }

    Ok((amount_a, amount_b))
}

/// Computes the constant-product swap output using exact basis-point fee scaling.
///
/// The output rounds down, favoring the pool. This exact-input interface has no
/// inverse quote; any future exact-output interface must round required inputs up.
///
/// Formula:
/// `amount_out = floor((output_reserve * amount_in * (10_000 - fee_rate)) / (input_reserve * 10_000 + amount_in * (10_000 - fee_rate)))`
///
/// # Examples
///
/// ```
/// use amm_pool::math::quote_swap_output;
/// use amm_pool::ContractError;
/// assert_eq!(quote_swap_output(1_000_000, 1_000_000, 10_000, 30), Ok(9_871));
/// assert_eq!(quote_swap_output(0, 1_000_000, 10_000, 30), Err(ContractError::InvalidReserve));
/// ```
pub fn quote_swap_output(
    input_reserve: i128,
    output_reserve: i128,
    amount_in: i128,
    fee_rate: u32,
) -> Result<i128, ContractError> {
    if input_reserve <= 0 || output_reserve <= 0 {
        return Err(ContractError::InvalidReserve);
    }
    if fee_rate > MAX_FEE_BPS {
        return Err(ContractError::InvalidFeeRate);
    }

    let fee_multiplier = checked_sub(BPS_DENOMINATOR, i128::from(fee_rate))?;
    let amount_in_with_fee = checked_mul(amount_in, fee_multiplier)?;
    if amount_in_with_fee <= 0 {
        return Err(ContractError::InvalidAmount);
    }

    let numerator = checked_mul(output_reserve, amount_in_with_fee)?;
    let scaled_reserve = checked_mul(input_reserve, BPS_DENOMINATOR)?;
    let denominator = checked_add(scaled_reserve, amount_in_with_fee)?;
    let amount_out = checked_div(numerator, denominator)?;

    if amount_out <= 0 {
        return Err(ContractError::InvalidOutput);
    }
    if amount_out >= output_reserve {
        return Err(ContractError::InvalidReserve);
    }

    Ok(amount_out)
}

fn div_ceil(numerator: i128, denominator: i128) -> Result<i128, ContractError> {
    let quotient = checked_div(numerator, denominator)?;
    // `checked_div` above already rejected a zero divisor and the
    // `i128::MIN / -1` overflow, so `checked_rem` only fails in the same cases.
    let remainder = numerator
        .checked_rem(denominator)
        .ok_or(ContractError::ArithmeticOverflow)?;
    if remainder == 0 {
        Ok(quotient)
    } else {
        checked_add(quotient, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::{testutils::Address as _, Address, Env};

    fn make_pool(env: &Env, reserve_a: i128, reserve_b: i128, lp_token_supply: i128) -> PoolInfo {
        PoolInfo {
            token_a: Address::generate(env),
            token_b: Address::generate(env),
            reserve_a,
            reserve_b,
            total_liquidity: lp_token_supply,
            lp_token_supply,
        }
    }

    #[test]
    fn test_div_ceil_table() {
        let cases: &[(&str, i128, i128, Result<i128, ContractError>)] = &[
            ("zero numerator", 0, 7, Ok(0)),
            ("exact unit", 1, 1, Ok(1)),
            ("exact divisibility", 21, 7, Ok(3)),
            ("smallest non-zero quotient", 1, 1_000, Ok(1)),
            ("remainder by one", 8, 7, Ok(2)),
            ("remainder by one larger", 22, 7, Ok(4)),
            ("remainder d minus one", 13, 7, Ok(2)),
            ("coprime small", 5, 3, Ok(2)),
            ("division by zero", 5, 0, Err(ContractError::DivisionByZero)),
        ];

        for &(label, numerator, denominator, expected) in cases {
            assert_eq!(
                div_ceil(numerator, denominator),
                expected,
                "case '{label}' failed for div_ceil({numerator}, {denominator})"
            );
        }
    }

    #[test]
    fn test_compute_optimal_amounts_table() {
        let cases: &[(&str, i128, i128, i128, i128, Result<(i128, i128), ContractError>)] = &[
            // Token A limiting (optimal_b <= amount_b)
            ("a-limiting exact divisibility", 6, 20, 3, 5, Ok((6, 10))),
            ("a-limiting exact tight match", 3, 5, 3, 5, Ok((3, 5))),
            ("a-limiting remainder by one", 2, 10, 7, 4, Ok((2, 2))),
            ("a-limiting smallest valid matched b=1", 1, 10, 7, 1, Ok((1, 1))),
            ("a-limiting coprime tight boundary", 2, 2, 3, 2, Ok((2, 2))),
            // Token B limiting (optimal_b > amount_b)
            ("b-limiting exact divisibility", 20, 10, 3, 5, Ok((6, 10))),
            ("b-limiting remainder by one", 10, 2, 4, 7, Ok((2, 2))),
            ("b-limiting smallest valid matched a=1", 10, 1, 1, 7, Ok((1, 1))),
            ("b-limiting coprime rounds up to amount_a", 2, 3, 3, 5, Ok((2, 3))),
            ("b-limiting coprime strict reduction", 5, 2, 7, 3, Ok((5, 2))),
            ("b-limiting coprime reduces a", 10, 2, 7, 3, Ok((5, 2))),
            // Zero/invalid matched amount branches
            ("zero optimal_b rejected", 0, 5, 3, 5, Err(ContractError::InvalidPoolRatio)),
            ("zero optimal_a rejected", 5, 0, 3, 5, Err(ContractError::InvalidPoolRatio)),
        ];

        for &(label, amount_a, amount_b, reserve_a, reserve_b, expected) in cases {
            let result = compute_optimal_amounts(amount_a, amount_b, reserve_a, reserve_b);
            assert_eq!(
                result, expected,
                "case '{label}' failed for compute_optimal_amounts({amount_a}, {amount_b}, {reserve_a}, {reserve_b})"
            );
            if let Ok((used_a, used_b)) = result {
                assert!(used_a > 0 && used_a <= amount_a, "case '{label}': used_a out of bounds");
                assert!(used_b > 0 && used_b <= amount_b, "case '{label}': used_b out of bounds");
            }
        }
    }

    #[test]
    fn test_quote_deposit_rounding_table() {
        let env = Env::default();

        // (label, reserve_a, reserve_b, lp_supply, amount_a, amount_b, expected)
        let cases: &[(
            &str,
            i128,
            i128,
            i128,
            i128,
            i128,
            Result<(i128, i128, i128), ContractError>,
        )] = &[
            // Exact divisibility: both ratios match cleanly
            ("exact a-limiting", 3, 5, 15, 6, 20, Ok((6, 10, 30))),
            ("exact b-limiting", 3, 5, 15, 20, 10, Ok((6, 10, 30))),
            // Remainder-by-one on ceiling division, floor on minted shares
            ("rem-by-one a-limiting", 7, 4, 28, 2, 10, Ok((2, 2, 8))),
            ("rem-by-one b-limiting", 4, 7, 28, 10, 2, Ok((2, 2, 8))),
            // Smallest valid matched amount (1)
            ("smallest matched b=1", 7, 1, 14, 1, 10, Ok((1, 1, 2))),
            ("smallest matched a=1", 1, 7, 14, 10, 1, Ok((1, 1, 2))),
            // Coprime reserves where minted shares round down
            ("coprime a-limiting floor shares", 7, 11, 13, 3, 10, Ok((3, 5, 5))),
            ("coprime b-limiting floor shares", 11, 7, 13, 10, 3, Ok((5, 3, 5))),
            // Smallest valid matched amount but lp_tokens rounds down to 0
            (
                "insufficient liquidity after floor",
                10,
                3,
                5,
                1,
                5,
                Err(ContractError::InsufficientLiquidity),
            ),
            // Zero inputs hit InvalidPoolRatio in compute_optimal_amounts
            (
                "zero amount_a rejected",
                7,
                11,
                13,
                0,
                5,
                Err(ContractError::InvalidPoolRatio),
            ),
            (
                "zero amount_b rejected",
                7,
                11,
                13,
                5,
                0,
                Err(ContractError::InvalidPoolRatio),
            ),
        ];

        for &(label, reserve_a, reserve_b, lp_supply, amount_a, amount_b, expected) in cases {
            let pool = make_pool(&env, reserve_a, reserve_b, lp_supply);
            let result = quote_deposit(&pool, amount_a, amount_b);
            match expected {
                Ok((exp_a, exp_b, exp_lp)) => {
                    let quote = result.unwrap_or_else(|e| panic!("case '{label}' failed: {e:?}"));
                    assert_eq!(
                        (quote.used_a, quote.used_b, quote.lp_tokens, quote.new_lp_supply),
                        (exp_a, exp_b, exp_lp, lp_supply + exp_lp),
                        "case '{label}' mismatch"
                    );
                    assert!(quote.used_a <= amount_a, "case '{label}': used_a > amount_a");
                    assert!(quote.used_b <= amount_b, "case '{label}': used_b > amount_b");
                    assert!(
                        quote.lp_tokens * reserve_a <= quote.used_a * lp_supply,
                        "case '{label}': lp_tokens exceeds proportional share of token A"
                    );
                    assert!(
                        quote.lp_tokens * reserve_b <= quote.used_b * lp_supply,
                        "case '{label}': lp_tokens exceeds proportional share of token B"
                    );
                }
                Err(exp_err) => {
                    assert_eq!(result, Err(exp_err), "case '{label}' expected error {exp_err:?}");
                }
            }
        }
    }

    #[test]
    fn test_quote_deposit_rounding_invariants_bounded_set() {
        let env = Env::default();
        // Mix of coprime, prime, and composite reserve pairs and LP supplies.
        let reserves: &[(i128, i128)] = &[(1, 7), (3, 5), (7, 11), (8, 12), (13, 17)];
        let supplies: &[i128] = &[1, 7, 19, 100];

        let mut a_limiting_count = 0usize;
        let mut b_limiting_count = 0usize;

        for &(reserve_a, reserve_b) in reserves {
            for &lp_supply in supplies {
                let pool = make_pool(&env, reserve_a, reserve_b, lp_supply);
                for amount_a in 1..=12 {
                    for amount_b in 1..=12 {
                        let (used_a, used_b) =
                            compute_optimal_amounts(amount_a, amount_b, reserve_a, reserve_b)
                                .expect("positive inputs and reserves must succeed");

                        // Neither used amount may exceed the request, and at least one is limiting.
                        assert!(used_a >= 1 && used_a <= amount_a);
                        assert!(used_b >= 1 && used_b <= amount_b);
                        assert!(used_a == amount_a || used_b == amount_b);

                        if used_a == amount_a {
                            a_limiting_count += 1;
                        }
                        if used_b == amount_b {
                            b_limiting_count += 1;
                        }

                        let est_a = (used_a * lp_supply) / reserve_a;
                        let est_b = (used_b * lp_supply) / reserve_b;
                        let expected_lp = est_a.min(est_b);

                        match quote_deposit(&pool, amount_a, amount_b) {
                            Ok(quote) => {
                                assert_eq!(quote.used_a, used_a);
                                assert_eq!(quote.used_b, used_b);
                                assert_eq!(quote.lp_tokens, expected_lp);
                                assert_eq!(quote.new_lp_supply, lp_supply + expected_lp);
                                assert!(quote.lp_tokens > 0);
                                // Minted shares never exceed either proportional share estimate.
                                assert!(quote.lp_tokens <= est_a);
                                assert!(quote.lp_tokens <= est_b);
                                assert!(quote.lp_tokens * reserve_a <= used_a * lp_supply);
                                assert!(quote.lp_tokens * reserve_b <= used_b * lp_supply);
                            }
                            Err(ContractError::InsufficientLiquidity) => {
                                assert_eq!(expected_lp, 0);
                            }
                            Err(other) => {
                                panic!(
                                    "unexpected error {other:?} for reserves=({reserve_a},{reserve_b}), supply={lp_supply}, amounts=({amount_a},{amount_b})"
                                );
                            }
                        }
                    }
                }
            }
        }

        assert!(a_limiting_count > 0 && b_limiting_count > 0);
    }
}
