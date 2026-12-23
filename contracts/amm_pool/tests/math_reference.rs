//! Arbitrary-precision reference tests for `amm_pool::math` quote functions.
//!
//! Independently implements `quote_swap_output`, `quote_withdrawal`, and
//! `quote_deposit` using `num_bigint::BigInt` with explicit floor and ceiling
//! division, following the closed-form formulas in `ARCHITECTURE.md`.
//!
//! Each function is compared against the contract implementation over seeded
//! random inputs spanning small, medium, near-`sqrt(i128::MAX)`, and
//! near-`i128::MAX` regimes, plus boundary/overflow cases. Any disagreement is
//! automatically shrunk to a minimal reproducing input before failing.

use amm_pool::math::{
    quote_deposit, quote_swap_output, quote_withdrawal, DepositQuote, BPS_DENOMINATOR, MAX_FEE_BPS,
    MINIMUM_LIQUIDITY,
};
use amm_pool::{ContractError, PoolInfo};
use num_bigint::BigInt;
use soroban_sdk::{testutils::Address as _, Address, Env};

const SEED: u64 = 0x5EED_BEEF_CAFE_2626;
const SWAP_CASES: usize = 10_000;
const WITHDRAWAL_CASES: usize = 10_000;
const DEPOSIT_INITIAL_CASES: usize = 5_000;
const DEPOSIT_SUBSEQUENT_CASES: usize = 10_000;

/// Deterministic SplitMix64 PRNG so tests are reproducible with zero extra deps.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_u128(&mut self) -> u128 {
        (u128::from(self.next_u64()) << 64) | u128::from(self.next_u64())
    }

    fn range_u64(&mut self, low: u64, high_inclusive: u64) -> u64 {
        let span = high_inclusive - low + 1;
        low + (self.next_u64() % span)
    }

    fn range_i128(&mut self, low: i128, high_inclusive: i128) -> i128 {
        let span = high_inclusive
            .checked_sub(low)
            .map(|d| (d as u128) + 1)
            .expect("valid range");
        low + ((self.next_u128() % span) as i128)
    }

    /// Generates a positive `i128` across multiple magnitude regimes, including
    /// values near `sqrt(i128::MAX)` and `i128::MAX` to exercise overflow paths.
    fn sample_amount(&mut self) -> i128 {
        // sqrt(i128::MAX) ≈ 13_043_817_825_332_782_212
        const SQRT_MAX: i128 = 13_043_817_825_332_782_212;
        match self.next_u64() % 10 {
            // Small values: rounding, MINIMUM_LIQUIDITY, zero-output edge cases
            0..=2 => self.range_i128(1, 2_000),
            // Medium values: typical token amounts
            3..=4 => self.range_i128(1, 1_000_000_000_000_000_000),
            // Near sqrt(i128::MAX): right at the i128 multiplication overflow boundary
            5..=6 => self.range_i128(SQRT_MAX / 2, SQRT_MAX.saturating_mul(2)),
            // Near i128::MAX / BPS_DENOMINATOR: swap scaling overflow boundary
            7 => {
                let bound = i128::MAX / BPS_DENOMINATOR;
                self.range_i128(bound - 10_000, bound + 10_000)
            }
            // Near i128::MAX
            8 => self.range_i128(i128::MAX - 100_000, i128::MAX),
            // Edge / invalid values (zero, negative, i128::MAX)
            _ => match self.next_u64() % 5 {
                0 => 0,
                1 => -1,
                2 => i128::MIN,
                3 => i128::MAX,
                _ => self.range_i128(-1_000, 10),
            },
        }
    }

    /// Generates a non-negative `i128` across small, medium, near-`sqrt(i128::MAX)`,
    /// and near-`i128::MAX` regimes (including `0`).
    fn sample_non_negative_amount(&mut self) -> i128 {
        let v = self.sample_amount();
        if v < 0 {
            0
        } else {
            v
        }
    }

    fn sample_fee_rate(&mut self) -> u32 {
        match self.next_u64() % 10 {
            0 => 0,
            1 => 30,
            2 => MAX_FEE_BPS,
            3 => MAX_FEE_BPS + 1,
            4 => u32::MAX,
            _ => self.range_u64(0, u64::from(MAX_FEE_BPS)) as u32,
        }
    }
}

/// Explicit floor division for arbitrary-precision integers with `d > 0`.
fn floor_div(n: &BigInt, d: &BigInt) -> BigInt {
    assert!(d > &BigInt::from(0), "divisor must be positive");
    let q = n / d;
    let r = n % d;
    if r < BigInt::from(0) {
        q - BigInt::from(1)
    } else {
        q
    }
}

/// Explicit ceiling division for arbitrary-precision integers with `d > 0`.
fn ceil_div(n: &BigInt, d: &BigInt) -> BigInt {
    assert!(d > &BigInt::from(0), "divisor must be positive");
    let q = n / d;
    let r = n % d;
    if r > BigInt::from(0) {
        q + BigInt::from(1)
    } else {
        q
    }
}

fn fits_i128(value: &BigInt) -> Result<i128, ContractError> {
    i128::try_from(value).map_err(|_| ContractError::ArithmeticOverflow)
}

/// Arbitrary-precision reference implementation of `quote_swap_output`.
fn ref_quote_swap_output(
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

    let bps = BigInt::from(BPS_DENOMINATOR);
    let fee_multiplier = &bps - BigInt::from(fee_rate);

    let amount_in_with_fee = BigInt::from(amount_in) * &fee_multiplier;
    fits_i128(&amount_in_with_fee)?;
    if amount_in_with_fee <= BigInt::from(0) {
        return Err(ContractError::InvalidAmount);
    }

    let numerator = BigInt::from(output_reserve) * &amount_in_with_fee;
    fits_i128(&numerator)?;

    let scaled_reserve = BigInt::from(input_reserve) * &bps;
    fits_i128(&scaled_reserve)?;

    let denominator = &scaled_reserve + &amount_in_with_fee;
    fits_i128(&denominator)?;

    let amount_out = floor_div(&numerator, &denominator);
    let amount_out_i128 = fits_i128(&amount_out)?;

    if amount_out_i128 <= 0 {
        return Err(ContractError::InvalidOutput);
    }
    if amount_out_i128 >= output_reserve {
        return Err(ContractError::InvalidReserve);
    }

    Ok(amount_out_i128)
}

/// Arbitrary-precision reference implementation of `quote_withdrawal`.
fn ref_quote_withdrawal(
    reserve_a: i128,
    reserve_b: i128,
    lp_token_supply: i128,
    lp_token_amount: i128,
) -> Result<(i128, i128), ContractError> {
    if lp_token_supply <= 0 || reserve_a <= 0 || reserve_b <= 0 {
        return Err(ContractError::InvalidReserve);
    }

    let supply = BigInt::from(lp_token_supply);

    let prod_a = BigInt::from(reserve_a) * BigInt::from(lp_token_amount);
    fits_i128(&prod_a)?;
    let amount_a = fits_i128(&floor_div(&prod_a, &supply))?;

    let prod_b = BigInt::from(reserve_b) * BigInt::from(lp_token_amount);
    fits_i128(&prod_b)?;
    let amount_b = fits_i128(&floor_div(&prod_b, &supply))?;

    if amount_a <= 0 || amount_b <= 0 {
        return Err(ContractError::AmountOutTooSmall);
    }
    if amount_a > reserve_a || amount_b > reserve_b {
        return Err(ContractError::InvalidReserve);
    }

    Ok((amount_a, amount_b))
}

/// Arbitrary-precision reference implementation of `quote_deposit`.
fn ref_quote_deposit(
    reserve_a: i128,
    reserve_b: i128,
    lp_token_supply: i128,
    amount_a: i128,
    amount_b: i128,
) -> Result<DepositQuote, ContractError> {
    if lp_token_supply == 0 {
        if reserve_a != 0 || reserve_b != 0 {
            return Err(ContractError::InvalidReserve);
        }
        let product = BigInt::from(amount_a) * BigInt::from(amount_b);
        fits_i128(&product)?;
        let liquidity = if product <= BigInt::from(0) {
            BigInt::from(0)
        } else {
            product.sqrt()
        };
        let liquidity_i128 = fits_i128(&liquidity)?;
        if liquidity_i128 <= MINIMUM_LIQUIDITY {
            return Err(ContractError::InsufficientLiquidity);
        }
        let lp_tokens = fits_i128(&(liquidity - BigInt::from(MINIMUM_LIQUIDITY)))?;
        return Ok(DepositQuote {
            used_a: amount_a,
            used_b: amount_b,
            lp_tokens,
            new_lp_supply: liquidity_i128,
        });
    }

    if reserve_a <= 0 || reserve_b <= 0 {
        return Err(ContractError::InvalidReserve);
    }

    let ra = BigInt::from(reserve_a);
    let rb = BigInt::from(reserve_b);
    let aa = BigInt::from(amount_a);
    let ab = BigInt::from(amount_b);

    let prod_b = &aa * &rb;
    fits_i128(&prod_b)?;
    let optimal_b = ceil_div(&prod_b, &ra);
    let optimal_b_i128 = fits_i128(&optimal_b)?;

    let (used_a, used_b) = if optimal_b_i128 <= amount_b {
        if optimal_b_i128 <= 0 {
            return Err(ContractError::InvalidPoolRatio);
        }
        (amount_a, optimal_b_i128)
    } else {
        let prod_a = &ab * &ra;
        fits_i128(&prod_a)?;
        let optimal_a = ceil_div(&prod_a, &rb);
        let optimal_a_i128 = fits_i128(&optimal_a)?;
        if optimal_a_i128 <= 0 {
            return Err(ContractError::InvalidPoolRatio);
        }
        (optimal_a_i128, amount_b)
    };

    let supply = BigInt::from(lp_token_supply);

    let num_a = BigInt::from(used_a) * &supply;
    fits_i128(&num_a)?;
    let ratio_a = fits_i128(&floor_div(&num_a, &ra))?;

    let num_b = BigInt::from(used_b) * &supply;
    fits_i128(&num_b)?;
    let ratio_b = fits_i128(&floor_div(&num_b, &rb))?;

    let lp_tokens = ratio_a.min(ratio_b);
    if lp_tokens <= 0 {
        return Err(ContractError::InsufficientLiquidity);
    }

    let new_lp_supply = fits_i128(&(supply + BigInt::from(lp_tokens)))?;

    Ok(DepositQuote {
        used_a,
        used_b,
        lp_tokens,
        new_lp_supply,
    })
}

/// Shrinks a vector of `i128` parameters toward 0 while `fails(params)` remains true.
fn shrink_i128_vec(mut params: Vec<i128>, fails: impl Fn(&[i128]) -> bool) -> Vec<i128> {
    assert!(
        fails(&params),
        "shrink_i128_vec called on non-failing input"
    );
    loop {
        let mut improved = false;
        for i in 0..params.len() {
            let orig = params[i];
            if orig == 0 {
                continue;
            }
            // Try 0, 1, -1, halving toward 0, and stepping by 1 toward 0.
            let candidates = [0, orig.signum(), orig / 2, orig - orig.signum()];
            for cand in candidates {
                if cand == orig {
                    continue;
                }
                params[i] = cand;
                if fails(&params) {
                    improved = true;
                    break;
                }
                params[i] = orig;
            }
        }
        if !improved {
            break;
        }
    }
    params
}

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
fn test_quote_swap_output_matches_bigint_reference() {
    let mut rng = Rng::new(SEED);
    let mut overflow_hits = 0usize;
    let mut ok_hits = 0usize;

    for _ in 0..SWAP_CASES {
        let input_reserve = rng.sample_amount();
        let output_reserve = rng.sample_amount();
        let amount_in = rng.sample_amount();
        let fee_rate = rng.sample_fee_rate();

        let actual = quote_swap_output(input_reserve, output_reserve, amount_in, fee_rate);
        let expected = ref_quote_swap_output(input_reserve, output_reserve, amount_in, fee_rate);

        if actual != expected {
            let min = shrink_i128_vec(
                vec![
                    input_reserve,
                    output_reserve,
                    amount_in,
                    i128::from(fee_rate),
                ],
                |p| {
                    let fr = u32::try_from(p[3]).unwrap_or(u32::MAX);
                    quote_swap_output(p[0], p[1], p[2], fr)
                        != ref_quote_swap_output(p[0], p[1], p[2], fr)
                },
            );
            let fr = u32::try_from(min[3]).unwrap_or(u32::MAX);
            panic!(
                "quote_swap_output mismatch (seed={SEED:#x}): minimal input = \
                 (input_reserve={}, output_reserve={}, amount_in={}, fee_rate={}), \
                 contract={:?}, reference={:?}",
                min[0],
                min[1],
                min[2],
                fr,
                quote_swap_output(min[0], min[1], min[2], fr),
                ref_quote_swap_output(min[0], min[1], min[2], fr),
            );
        }

        match actual {
            Ok(_) => ok_hits += 1,
            Err(ContractError::ArithmeticOverflow) => overflow_hits += 1,
            Err(_) => {}
        }
    }

    assert!(ok_hits > 0, "expected successful swap cases");
    assert!(overflow_hits > 0, "expected ArithmeticOverflow swap cases");
}

#[test]
fn test_quote_withdrawal_matches_bigint_reference() {
    let mut rng = Rng::new(SEED ^ 1);
    let mut overflow_hits = 0usize;
    let mut ok_hits = 0usize;

    for _ in 0..WITHDRAWAL_CASES {
        let reserve_a = rng.sample_amount();
        let reserve_b = rng.sample_amount();
        let lp_token_supply = rng.sample_amount();
        let lp_token_amount = if lp_token_supply > 0 && rng.next_u64().is_multiple_of(2) {
            rng.range_i128(1, lp_token_supply)
        } else {
            rng.sample_amount()
        };

        let actual = quote_withdrawal(reserve_a, reserve_b, lp_token_supply, lp_token_amount);
        let expected = ref_quote_withdrawal(reserve_a, reserve_b, lp_token_supply, lp_token_amount);

        if actual != expected {
            let min = shrink_i128_vec(
                vec![reserve_a, reserve_b, lp_token_supply, lp_token_amount],
                |p| {
                    quote_withdrawal(p[0], p[1], p[2], p[3])
                        != ref_quote_withdrawal(p[0], p[1], p[2], p[3])
                },
            );
            panic!(
                "quote_withdrawal mismatch (seed={SEED:#x}): minimal input = \
                 (reserve_a={}, reserve_b={}, lp_token_supply={}, lp_token_amount={}), \
                 contract={:?}, reference={:?}",
                min[0],
                min[1],
                min[2],
                min[3],
                quote_withdrawal(min[0], min[1], min[2], min[3]),
                ref_quote_withdrawal(min[0], min[1], min[2], min[3]),
            );
        }

        match actual {
            Ok(_) => ok_hits += 1,
            Err(ContractError::ArithmeticOverflow) => overflow_hits += 1,
            Err(_) => {}
        }
    }

    assert!(ok_hits > 0, "expected successful withdrawal cases");
    assert!(
        overflow_hits > 0,
        "expected ArithmeticOverflow withdrawal cases"
    );
}

#[test]
fn test_quote_deposit_initial_matches_bigint_reference() {
    let env = Env::default();
    let mut rng = Rng::new(SEED ^ 2);
    let mut overflow_hits = 0usize;
    let mut ok_hits = 0usize;

    let pool = make_pool(&env, 0, 0, 0);

    for _ in 0..DEPOSIT_INITIAL_CASES {
        let amount_a = rng.sample_non_negative_amount();
        let amount_b = rng.sample_non_negative_amount();

        let actual = quote_deposit(&pool, amount_a, amount_b);
        let expected = ref_quote_deposit(0, 0, 0, amount_a, amount_b);

        if actual != expected {
            let min = shrink_i128_vec(vec![amount_a, amount_b], |p| {
                quote_deposit(&pool, p[0], p[1]) != ref_quote_deposit(0, 0, 0, p[0], p[1])
            });
            panic!(
                "quote_deposit (initial) mismatch (seed={SEED:#x}): minimal input = \
                 (amount_a={}, amount_b={}), contract={:?}, reference={:?}",
                min[0],
                min[1],
                quote_deposit(&pool, min[0], min[1]),
                ref_quote_deposit(0, 0, 0, min[0], min[1]),
            );
        }

        match actual {
            Ok(_) => ok_hits += 1,
            Err(ContractError::ArithmeticOverflow) => overflow_hits += 1,
            Err(_) => {}
        }
    }

    assert!(ok_hits > 0, "expected successful initial deposit cases");
    assert!(
        overflow_hits > 0,
        "expected ArithmeticOverflow initial deposit cases"
    );
}

#[test]
fn test_quote_deposit_subsequent_matches_bigint_reference() {
    let env = Env::default();
    let mut rng = Rng::new(SEED ^ 3);
    let mut overflow_hits = 0usize;
    let mut ok_hits = 0usize;

    let token_a = Address::generate(&env);
    let token_b = Address::generate(&env);

    for _ in 0..DEPOSIT_SUBSEQUENT_CASES {
        let reserve_a = rng.sample_amount();
        let reserve_b = rng.sample_amount();
        let lp_token_supply = rng.sample_amount().max(1);
        let amount_a = rng.sample_non_negative_amount();
        let amount_b = rng.sample_non_negative_amount();

        let pool = PoolInfo {
            token_a: token_a.clone(),
            token_b: token_b.clone(),
            reserve_a,
            reserve_b,
            total_liquidity: lp_token_supply,
            lp_token_supply,
        };

        let actual = quote_deposit(&pool, amount_a, amount_b);
        let expected = ref_quote_deposit(reserve_a, reserve_b, lp_token_supply, amount_a, amount_b);

        if actual != expected {
            let min = shrink_i128_vec(
                vec![reserve_a, reserve_b, lp_token_supply, amount_a, amount_b],
                |p| {
                    let p_pool = PoolInfo {
                        token_a: token_a.clone(),
                        token_b: token_b.clone(),
                        reserve_a: p[0],
                        reserve_b: p[1],
                        total_liquidity: p[2],
                        lp_token_supply: p[2],
                    };
                    quote_deposit(&p_pool, p[3], p[4])
                        != ref_quote_deposit(p[0], p[1], p[2], p[3], p[4])
                },
            );
            let min_pool = PoolInfo {
                token_a: token_a.clone(),
                token_b: token_b.clone(),
                reserve_a: min[0],
                reserve_b: min[1],
                total_liquidity: min[2],
                lp_token_supply: min[2],
            };
            panic!(
                "quote_deposit (subsequent) mismatch (seed={SEED:#x}): minimal input = \
                 (reserve_a={}, reserve_b={}, lp_token_supply={}, amount_a={}, amount_b={}), \
                 contract={:?}, reference={:?}",
                min[0],
                min[1],
                min[2],
                min[3],
                min[4],
                quote_deposit(&min_pool, min[3], min[4]),
                ref_quote_deposit(min[0], min[1], min[2], min[3], min[4]),
            );
        }

        match actual {
            Ok(_) => ok_hits += 1,
            Err(ContractError::ArithmeticOverflow) => overflow_hits += 1,
            Err(_) => {}
        }
    }

    assert!(ok_hits > 0, "expected successful subsequent deposit cases");
    assert!(
        overflow_hits > 0,
        "expected ArithmeticOverflow subsequent deposit cases"
    );
}

#[test]
fn test_shrinker_finds_minimal_reproducing_input() {
    let shrunk = shrink_i128_vec(vec![123_456, 999_999, -500], |p| p[0] >= 10 && p[1] >= 5);
    assert_eq!(shrunk, vec![10, 5, 0]);
}
