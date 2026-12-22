#![no_main]

use amm_pool::math::quote_swap_output;
use arbitrary::Arbitrary;
use libfuzzer_sys::fuzz_target;

#[derive(Arbitrary, Debug)]
struct SwapInput {
    input_reserve: i128,
    output_reserve: i128,
    amount_in: i128,
    fee_rate: u32,
}

fuzz_target!(|input: SwapInput| {
    if let Ok(amount_out) = quote_swap_output(
        input.input_reserve,
        input.output_reserve,
        input.amount_in,
        input.fee_rate,
    ) {
        assert!(amount_out > 0);
        assert!(amount_out < input.output_reserve);
    }
});
