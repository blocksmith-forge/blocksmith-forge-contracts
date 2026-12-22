//! Property test: swapping A -> B and then swapping the received B back to A
//! never returns more A than the trader started with.
//!
//! Works on `quote_swap_output` directly, without a contract environment. The
//! inputs are pseudo-random but fully determined by `SEED`.

use amm_pool::math::{checked_add, checked_sub, quote_swap_output, MAX_FEE_BPS};
use amm_pool::ContractError;

const SEED: u64 = 0x5EED_0111_B10C_5A17;
const CASES_PER_FEE: u32 = 5_000;
/// Fee rates that always get their own full batch of cases.
const EXPLICIT_FEES: [u32; 3] = [0, 30, MAX_FEE_BPS];
/// Reserves and amounts are drawn from `[1, 2^MAX_BITS)`. This is wide enough that
/// a few cases overflow `i128` inside the quote and take the skip path.
const MAX_BITS: u64 = 60;

/// SplitMix64: a tiny deterministic generator, so no extra dev-dependency is needed.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Picks a bit width first, so tiny values (where rounding matters most) are as
    /// likely as huge ones.
    fn amount(&mut self) -> i128 {
        let bits = 1 + self.next() % MAX_BITS;
        i128::from((self.next() % (1 << bits)).max(1))
    }

    fn fee_rate(&mut self) -> u32 {
        (self.next() % u64::from(MAX_FEE_BPS + 1)) as u32
    }
}

/// Quotes A -> B, applies the reserve update from `swap_exact_tokens_for_tokens`,
/// then quotes the received B back to A.
fn round_trip(
    reserve_a: i128,
    reserve_b: i128,
    amount_in: i128,
    fee_rate: u32,
) -> Result<i128, ContractError> {
    let received_b = quote_swap_output(reserve_a, reserve_b, amount_in, fee_rate)?;
    let reserve_a = checked_add(reserve_a, amount_in)?;
    let reserve_b = checked_sub(reserve_b, received_b)?;
    quote_swap_output(reserve_b, reserve_a, received_b, fee_rate)
}

/// Runs one batch of cases and returns how many were skipped.
fn check_batch(rng: &mut Rng, mut next_fee: impl FnMut(&mut Rng) -> u32) -> u32 {
    let mut skipped = 0;
    for case in 0..CASES_PER_FEE {
        let fee_rate = next_fee(rng);
        let (reserve_a, reserve_b, amount_in) = (rng.amount(), rng.amount(), rng.amount());
        match round_trip(reserve_a, reserve_b, amount_in, fee_rate) {
            Ok(returned) => assert!(
                returned <= amount_in,
                "round trip made a profit: seed={SEED:#x}, case={case}, fee_rate={fee_rate}, \
                 reserve_a={reserve_a}, reserve_b={reserve_b}, amount_in={amount_in}, \
                 returned={returned}"
            ),
            Err(_) => skipped += 1,
        }
    }
    skipped
}

#[test]
fn test_round_trip_swap_never_returns_more_than_input() {
    let mut rng = Rng(SEED);

    let mut batches: Vec<(String, u32)> = EXPLICIT_FEES
        .iter()
        .map(|&fee| (format!("fee {fee}"), check_batch(&mut rng, |_| fee)))
        .collect();
    batches.push(("random fees".into(), check_batch(&mut rng, Rng::fee_rate)));

    for (label, skipped) in batches {
        println!("{label}: skipped {skipped} of {CASES_PER_FEE} cases");
        // Guard against the property passing only because nearly everything was skipped.
        assert!(
            skipped < CASES_PER_FEE / 2,
            "{label}: too many skipped cases ({skipped} of {CASES_PER_FEE}), seed={SEED:#x}"
        );
    }
}
