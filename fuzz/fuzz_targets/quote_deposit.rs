#![no_main]

use std::cell::OnceCell;

use amm_pool::{math::quote_deposit, PoolInfo};
use arbitrary::Arbitrary;
use libfuzzer_sys::fuzz_target;
use soroban_sdk::{testutils::Address as _, Address, Env};

#[derive(Arbitrary, Debug)]
struct DepositInput {
    reserve_a: i128,
    reserve_b: i128,
    total_liquidity: i128,
    lp_token_supply: i128,
    amount_a: i128,
    amount_b: i128,
}

thread_local! {
    static DUMMY_TOKENS: OnceCell<(Address, Address)> = const { OnceCell::new() };
}

fuzz_target!(|input: DepositInput| {
    let (token_a, token_b) = DUMMY_TOKENS.with(|cell| {
        cell.get_or_init(|| {
            let env = Env::default();
            (Address::generate(&env), Address::generate(&env))
        })
        .clone()
    });

    let pool_info = PoolInfo {
        token_a,
        token_b,
        reserve_a: input.reserve_a,
        reserve_b: input.reserve_b,
        total_liquidity: input.total_liquidity,
        lp_token_supply: input.lp_token_supply,
    };

    let _ = quote_deposit(&pool_info, input.amount_a, input.amount_b);
});
