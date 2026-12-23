//! Fee boundary regressions: independent hand-calculated outputs and reserve invariants.
use amm_pool::ContractError;
use soroban_sdk::{testutils::Address as _, Address};

mod common;

#[test]
fn swaps_at_fee_boundaries_match_exact_outputs_and_preserve_k() {
    // For reserves A=10,000, B=20,000 and input=1,000:
    // 0 bps A->B: floor(20,000 * 1,000 / 11,000) = 1,818.
    // 1,000 bps A->B: floor(20,000 * 900 / 10,900) = 1,651.
    // 0 bps B->A: floor(10,000 * 1,000 / 21,000) = 476.
    // 1,000 bps B->A: floor(10,000 * 900 / 20,900) = 430.
    // Each case starts from fresh reserves; expected values do not use the quote helper.
    for (fee, a_to_b, expected) in [
        (0, true, 1_818),
        (1_000, true, 1_651),
        (0, false, 476),
        (1_000, false, 430),
    ] {
        let ctx = common::setup_initialized();
        let pool = ctx.pool();
        let lp = Address::generate(&ctx.env);
        let trader = Address::generate(&ctx.env);
        ctx.mint(&lp, 10_000, 20_000);
        ctx.mint(&trader, 1_000, 1_000);
        pool.add_liquidity(&lp, &10_000, &20_000, &0, &0, &u32::MAX);
        pool.set_fee_rate(&ctx.admin, &fee);
        assert_eq!(pool.get_fee_rate(), fee);
        let before = pool.get_pool_info();
        let token_in = if a_to_b {
            &ctx.token_a_id
        } else {
            &ctx.token_b_id
        };
        let output = pool.swap_exact_tokens_for_tokens(&trader, token_in, &1_000, &0, &u32::MAX);
        assert_eq!(output, expected, "fee={fee}, a_to_b={a_to_b}");
        let after = pool.get_pool_info();
        let expected_reserves = if a_to_b {
            (11_000, 20_000 - expected)
        } else {
            (10_000 - expected, 21_000)
        };
        assert_eq!((after.reserve_a, after.reserve_b), expected_reserves);
        assert!(after.reserve_a * after.reserve_b >= before.reserve_a * before.reserve_b);
        assert_eq!(ctx.token_a().balance(&ctx.pool_id), after.reserve_a);
        assert_eq!(ctx.token_b().balance(&ctx.pool_id), after.reserve_b);
        let expected_balances = if a_to_b {
            (0, 1_000 + expected)
        } else {
            (1_000 + expected, 0)
        };
        assert_eq!(
            (
                ctx.token_a().balance(&trader),
                ctx.token_b().balance(&trader)
            ),
            expected_balances
        );
    }
}

#[test]
fn tiny_swaps_at_fee_boundaries_fail_with_invalid_output_without_transfers() {
    // Equal 10,000 reserves and one unit in, in either direction:
    // 0 bps: floor(10,000 * 10,000 / (100,000,000 + 10,000)) = 0.
    // 1,000 bps: floor(10,000 * 9,000 / (100,000,000 + 9,000)) = 0.
    // Scaled effective input stays positive; output rounding causes InvalidOutput.
    for fee in [0, 1_000] {
        let ctx = common::setup_initialized();
        let pool = ctx.pool();
        let lp = Address::generate(&ctx.env);
        let trader = Address::generate(&ctx.env);
        ctx.mint(&lp, 10_000, 10_000);
        ctx.mint(&trader, 1, 1);
        pool.add_liquidity(&lp, &10_000, &10_000, &0, &0, &u32::MAX);
        pool.set_fee_rate(&ctx.admin, &fee);
        let before = pool.get_pool_info();
        for token_in in [&ctx.token_a_id, &ctx.token_b_id] {
            assert_eq!(
                pool.try_swap_exact_tokens_for_tokens(&trader, token_in, &1, &0, &u32::MAX),
                Err(Ok(ContractError::InvalidOutput))
            );
            let after = pool.get_pool_info();
            assert_eq!(after, before);
            assert_eq!(
                after.reserve_a * after.reserve_b,
                before.reserve_a * before.reserve_b
            );
            assert_eq!(ctx.token_a().balance(&trader), 1);
            assert_eq!(ctx.token_b().balance(&trader), 1);
            assert_eq!(ctx.token_a().balance(&ctx.pool_id), 10_000);
            assert_eq!(ctx.token_b().balance(&ctx.pool_id), 10_000);
        }
    }
}
