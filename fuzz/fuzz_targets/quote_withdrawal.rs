#![no_main]

use amm_pool::math::quote_withdrawal;
use arbitrary::Arbitrary;
use libfuzzer_sys::fuzz_target;

#[derive(Arbitrary, Debug)]
struct WithdrawalInput {
    reserve_a: i128,
    reserve_b: i128,
    lp_token_supply: i128,
    lp_token_amount: i128,
}

fuzz_target!(|input: WithdrawalInput| {
    if let Ok((amount_a, amount_b)) = quote_withdrawal(
        input.reserve_a,
        input.reserve_b,
        input.lp_token_supply,
        input.lp_token_amount,
    ) {
        assert!(amount_a > 0 && amount_a <= input.reserve_a);
        assert!(amount_b > 0 && amount_b <= input.reserve_b);
    }
});
