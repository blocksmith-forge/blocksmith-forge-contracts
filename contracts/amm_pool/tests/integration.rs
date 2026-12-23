use soroban_sdk::{testutils::Address as _, Address};

mod common;

#[test]
fn test_full_user_flow_lifecycle_and_token_conservation() {
    let ctx = common::setup();
    let env = &ctx.env;
    let token_a = ctx.token_a();
    let token_b = ctx.token_b();
    let pool = ctx.pool();
    let pool_id = &ctx.pool_id;
    let token_a_id = &ctx.token_a_id;
    let token_b_id = &ctx.token_b_id;

    let lp1 = Address::generate(env);
    let lp2 = Address::generate(env);
    let trader1 = Address::generate(env);
    let trader2 = Address::generate(env);

    let mint_a_each = 1_000_000i128;
    let mint_b_each = 1_000_000i128;
    for actor in [&lp1, &lp2, &trader1, &trader2] {
        ctx.mint(actor, mint_a_each, mint_b_each);
    }
    let total_supply_a = mint_a_each * 4;
    let total_supply_b = mint_b_each * 4;

    // 1. Initialize pool.
    pool.initialize(token_a_id, token_b_id, &ctx.admin);
    assert_eq!(pool.get_fee_rate(), 30);

    // 2. Initial liquidity from lp1 and subsequent liquidity from lp2.
    let shares1 = pool.add_liquidity(&lp1, &400_000, &400_000, &0, &0, &u32::MAX);
    assert_eq!(shares1, 399_000);
    let shares2 = pool.add_liquidity(&lp2, &200_000, &250_000, &0, &0, &u32::MAX);
    assert_eq!(shares2, 200_000);

    // 3. Traders swap in both directions.
    let out1 = pool.swap_exact_tokens_for_tokens(&trader1, token_a_id, &60_000, &50_000, &u32::MAX);
    assert!(out1 >= 50_000);
    let out2 = pool.swap_exact_tokens_for_tokens(&trader2, token_b_id, &45_000, &30_000, &u32::MAX);
    assert!(out2 >= 30_000);

    // 4. Admin updates fee rate to 100 bps (1%) and trader1 swaps again.
    pool.set_fee_rate(&ctx.admin, &100);
    let out3 = pool.swap_exact_tokens_for_tokens(&trader1, token_a_id, &30_000, &1, &u32::MAX);
    assert!(out3 > 0);

    // 5. lp2 exits in two steps; lp1 exits completely.
    let (w2a_part, w2b_part) = pool.remove_liquidity(&lp2, &(shares2 / 2), &0, &0, &u32::MAX);
    assert!(w2a_part > 0 && w2b_part > 0);
    let (w2a_rest, w2b_rest) =
        pool.remove_liquidity(&lp2, &(shares2 - shares2 / 2), &0, &0, &u32::MAX);
    assert!(w2a_rest > 0 && w2b_rest > 0);
    let (w1a, w1b) = pool.remove_liquidity(&lp1, &shares1, &0, &0, &u32::MAX);
    assert!(w1a > 0 && w1b > 0);

    // 6. Verify strict reserve-to-balance matching and global token conservation.
    let final_info = pool.get_pool_info();
    assert_eq!(final_info.lp_token_supply, 1_000);
    assert_eq!(token_a.balance(pool_id), final_info.reserve_a);
    assert_eq!(token_b.balance(pool_id), final_info.reserve_b);

    let sum_a: i128 = [&lp1, &lp2, &trader1, &trader2, pool_id]
        .iter()
        .map(|addr| token_a.balance(addr))
        .sum();
    let sum_b: i128 = [&lp1, &lp2, &trader1, &trader2, pool_id]
        .iter()
        .map(|addr| token_b.balance(addr))
        .sum();
    assert_eq!(sum_a, total_supply_a);
    assert_eq!(sum_b, total_supply_b);
}

#[test]
fn test_swap_fees_accrue_pro_rata_to_lp_shares_across_providers() {
    // Exercise both the default fee and the maximum configurable fee.
    for fee_rate in [30u32, 1_000u32] {
        let ctx = common::setup();
        let env = &ctx.env;
        let token_a = ctx.token_a();
        let token_b = ctx.token_b();
        let pool = ctx.pool();
        let pool_id = &ctx.pool_id;
        let token_a_id = &ctx.token_a_id;
        let token_b_id = &ctx.token_b_id;

        let lp1 = Address::generate(env);
        let lp2 = Address::generate(env);
        let lp3 = Address::generate(env);
        let trader = Address::generate(env);

        // Deposits are 301_000:200_000:100_000. The first deposit mints
        // 301_000 - 1_000 = 300_000 LP shares (with 1_000 permanently locked),
        // and the proxy deposits mint exact 200_000 and 100_000 shares, giving
        // a 3:2:1 split of the 600_000 non-locked shares.
        ctx.mint(&lp1, 301_000, 301_000);
        ctx.mint(&lp2, 200_000, 200_000);
        ctx.mint(&lp3, 100_000, 100_000);
        ctx.mint(&trader, 1_000_000, 1_000_000);

        pool.initialize(token_a_id, token_b_id, &ctx.admin);
        pool.set_fee_rate(&ctx.admin, &fee_rate);
        assert_eq!(pool.get_fee_rate(), fee_rate);

        let shares1 = pool.add_liquidity(&lp1, &301_000, &301_000, &0, &0, &u32::MAX);
        let shares2 = pool.add_liquidity(&lp2, &200_000, &200_000, &0, &0, &u32::MAX);
        let shares3 = pool.add_liquidity(&lp3, &100_000, &100_000, &0, &0, &u32::MAX);
        assert_eq!((shares1, shares2, shares3), (300_000, 200_000, 100_000));
        assert_eq!(shares1 / shares3, 3);
        assert_eq!(shares2 / shares3, 2);
        assert_eq!(
            shares1 + shares2 + shares3 + 1_000,
            pool.get_pool_info().lp_token_supply
        );

        // Alternating swaps in both directions leave the fee in the reserves.
        let swaps: [(bool, i128); 6] = [
            (true, 10_000),
            (false, 15_000),
            (true, 25_000),
            (false, 20_000),
            (true, 50_000),
            (false, 30_000),
        ];
        for (a_to_b, amount_in) in swaps {
            let token_in = if a_to_b { token_a_id } else { token_b_id };
            let quoted = pool.get_swap_quote(token_in, &amount_in);
            let amount_out =
                pool.swap_exact_tokens_for_tokens(&trader, token_in, &amount_in, &0, &u32::MAX);
            assert_eq!(amount_out, quoted);
            assert!(amount_out > 0);
        }

        let pre_withdrawal = pool.get_pool_info();
        let pre_supply = pre_withdrawal.lp_token_supply;
        let pre_reserve_a = pre_withdrawal.reserve_a;
        let pre_reserve_b = pre_withdrawal.reserve_b;

        let providers = [
            (&lp1, shares1),
            (&lp2, shares2),
            (&lp3, shares3),
        ];
        let mut total_paid_a = 0i128;
        let mut total_paid_b = 0i128;

        for (provider, shares) in providers {
            let current = pool.get_pool_info();

            // quote_withdrawal floors both outputs, so each payout equals
            // floor(current_reserve * shares / current_supply). This is the
            // provider's exact pro-rata entitlement minus less than one unit
            // of rounding, hence within one unit of the ideal fraction.
            let expected_a = current.reserve_a * shares / current.lp_token_supply;
            let expected_b = current.reserve_b * shares / current.lp_token_supply;
            let (paid_a, paid_b) =
                pool.remove_liquidity(provider, &shares, &0, &0, &u32::MAX);
            assert_eq!(paid_a, expected_a, "token A payout for fee {fee_rate}");
            assert_eq!(paid_b, expected_b, "token B payout for fee {fee_rate}");

            // Compare against the pre-withdrawal snapshot. Withdrawal floors
            // leave at most one residual token unit from the two earlier exits
            // in this ordering, so the last provider can receive at most one
            // extra unit over floor(pre_reserve * shares / pre_supply). A
            // tolerance of one unit per token therefore covers rounding drift.
            let snapshot_a = pre_reserve_a * shares / pre_supply;
            let snapshot_b = pre_reserve_b * shares / pre_supply;
            assert!(
                (paid_a - snapshot_a).abs() <= 1,
                "token A payout drifted from pre-withdrawal pro-rata share for fee {fee_rate}"
            );
            assert!(
                (paid_b - snapshot_b).abs() <= 1,
                "token B payout drifted from pre-withdrawal pro-rata share for fee {fee_rate}"
            );

            assert_eq!(token_a.balance(provider), paid_a);
            assert_eq!(token_b.balance(provider), paid_b);
            total_paid_a += paid_a;
            total_paid_b += paid_b;
        }

        // All non-locked shares are burned; only the 1_000 locked shares remain.
        let final_info = pool.get_pool_info();
        assert_eq!(final_info.lp_token_supply, 1_000);
        assert_eq!(total_paid_a + final_info.reserve_a, pre_reserve_a);
        assert_eq!(total_paid_b + final_info.reserve_b, pre_reserve_b);
        assert_eq!(token_a.balance(pool_id), final_info.reserve_a);
        assert_eq!(token_b.balance(pool_id), final_info.reserve_b);
    }
}

#[test]
fn test_add_then_remove_never_returns_more_than_deposited() {
    let ctx = common::setup();
    let env = &ctx.env;
    let token_a = ctx.token_a();
    let token_b = ctx.token_b();
    let pool = ctx.pool();

    let lp = Address::generate(env);
    let deposited_a = 100_003i128;
    let deposited_b = 200_009i128;
    ctx.mint(&lp, deposited_a, deposited_b);
    pool.initialize(&ctx.token_a_id, &ctx.token_b_id, &ctx.admin);

    let shares = pool.add_liquidity(&lp, &deposited_a, &deposited_b, &0, &0, &u32::MAX);
    let (returned_a, returned_b) = pool.remove_liquidity(&lp, &shares, &0, &0, &u32::MAX);

    assert!(returned_a <= deposited_a);
    assert!(returned_b <= deposited_b);
    assert_eq!(
        token_a.balance(&ctx.pool_id),
        pool.get_pool_info().reserve_a
    );
    assert_eq!(
        token_b.balance(&ctx.pool_id),
        pool.get_pool_info().reserve_b
    );
}

const DEFAULT_FUZZ_SEEDS: &[u64] = &[
    0x5EED_CAFE_BABE_1234,
    0xDEAD_BEEF_1234_5678,
    0x0123_4567_89AB_CDEF,
    0xFACE_B00C_9876_5432,
    0xC0FF_EE00_1337_BEEF,
];
const DEFAULT_FUZZ_ITERATIONS: usize = 200;

fn parse_fuzz_seed(raw: &str) -> u64 {
    let cleaned = raw.trim().replace('_', "");
    if let Some(hex) = cleaned
        .strip_prefix("0x")
        .or_else(|| cleaned.strip_prefix("0X"))
    {
        u64::from_str_radix(hex, 16)
            .unwrap_or_else(|e| panic!("invalid hex AMM_FUZZ_SEED '{raw}': {e}"))
    } else {
        cleaned
            .parse::<u64>()
            .unwrap_or_else(|e| panic!("invalid AMM_FUZZ_SEED '{raw}': {e}"))
    }
}

fn run_property_fuzz_invariants(initial_seed: u64, iterations: usize) {
    let ctx = common::setup();
    let env = &ctx.env;
    let token_a = ctx.token_a();
    let token_b = ctx.token_b();
    let pool = ctx.pool();
    let pool_id = &ctx.pool_id;

    let actors = [
        Address::generate(env),
        Address::generate(env),
        Address::generate(env),
    ];

    pool.initialize(&ctx.token_a_id, &ctx.token_b_id, &ctx.admin);

    let initial_mint = 10_000_000i128;
    for actor in &actors {
        ctx.mint(actor, initial_mint, initial_mint);
    }
    let total_a = initial_mint * (actors.len() as i128);
    let total_b = initial_mint * (actors.len() as i128);

    // Seed initial liquidity.
    pool.add_liquidity(&actors[0], &500_000, &500_000, &0, &0, &u32::MAX);

    // Deterministic SplitMix64 PRNG for repeatable fuzz-style invariant verification.
    let mut seed: u64 = initial_seed;
    let mut next_u64 = || -> u64 {
        seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };

    for step in 0..iterations {
        let before = pool.get_pool_info();
        env.budget().reset_default();
        let actor = &actors[(next_u64() as usize) % actors.len()];
        let op = next_u64() % 10;

        match op {
            0..=3 => {
                // Swap in either direction.
                let a_to_b = (next_u64() & 1) == 0;
                let token_in = if a_to_b {
                    &ctx.token_a_id
                } else {
                    &ctx.token_b_id
                };
                let amount_in = ((next_u64() % 50_000) + 100) as i128;
                let bal = if a_to_b {
                    token_a.balance(actor)
                } else {
                    token_b.balance(actor)
                };
                if bal >= amount_in {
                    let info_before = pool.get_pool_info();
                    let k_before =
                        (info_before.reserve_a as u128) * (info_before.reserve_b as u128);
                    if pool
                        .try_swap_exact_tokens_for_tokens(
                            actor,
                            token_in,
                            &amount_in,
                            &1,
                            &u32::MAX,
                        )
                        .is_ok()
                    {
                        let info_after = pool.get_pool_info();
                        let k_after =
                            (info_after.reserve_a as u128) * (info_after.reserve_b as u128);
                        assert!(
                            k_after >= k_before,
                            "k invariant violated for seed 0x{initial_seed:016X} at step {step}: {k_after} < {k_before}"
                        );
                    }
                }
            }
            4..=6 => {
                // Add liquidity with arbitrary desired amounts.
                let amt_a = ((next_u64() % 100_000) + 1_000) as i128;
                let amt_b = ((next_u64() % 100_000) + 1_000) as i128;
                if token_a.balance(actor) >= amt_a && token_b.balance(actor) >= amt_b {
                    let _ = pool.try_add_liquidity(actor, &amt_a, &amt_b, &0, &0, &u32::MAX);
                }
            }
            7..=8 => {
                // Remove partial or full liquidity.
                let pos = pool.get_liquidity_position(actor);
                if pos.lp_token_balance > 0 {
                    let divisor = ((next_u64() % 4) + 1) as i128;
                    let burn = (pos.lp_token_balance / divisor).max(1);
                    let _ = pool.try_remove_liquidity(actor, &burn, &0, &0, &u32::MAX);
                }
            }
            _ => {
                // Admin updates fee within valid range.
                let fee = (next_u64() % 500) as u32;
                pool.set_fee_rate(&ctx.admin, &fee);
            }
        }

        // Global invariants checked after every single operation:
        env.budget().reset_unlimited();
        let info = pool.get_pool_info();
        assert!(info.reserve_a > 0 && info.reserve_b > 0);
        assert_eq!(token_a.balance(pool_id), info.reserve_a);
        assert_eq!(token_b.balance(pool_id), info.reserve_b);

        let sum_lp: i128 = actors
            .iter()
            .map(|a| pool.get_liquidity_position(a).lp_token_balance)
            .sum();
        assert_eq!(
            sum_lp + 1_000,
            info.lp_token_supply,
            "LP supply mismatch for seed 0x{initial_seed:016X} at step {step}"
        );

        let cur_total_a: i128 =
            actors.iter().map(|a| token_a.balance(a)).sum::<i128>() + token_a.balance(pool_id);
        let cur_total_b: i128 =
            actors.iter().map(|a| token_b.balance(a)).sum::<i128>() + token_b.balance(pool_id);
        assert_eq!(cur_total_a, total_a);
        assert_eq!(cur_total_b, total_b);

        // Pool value per LP share never decreases: deposits round the matched amount up
        // and mints and withdrawals round down, so no operation extracts value from
        // existing providers. Compared by cross-multiplication in u128. Reserves and
        // supply stay below 3 * initial_mint (3e7) here, so each side is under 1e30;
        // revisit this if the amounts above change.
        let (ra0, rb0, s0) = (
            before.reserve_a as u128,
            before.reserve_b as u128,
            before.lp_token_supply as u128,
        );
        let (ra1, rb1, s1) = (
            info.reserve_a as u128,
            info.reserve_b as u128,
            info.lp_token_supply as u128,
        );
        assert!(
            ra1 * rb1 * s0 * s0 >= ra0 * rb0 * s1 * s1,
            "reserve_a * reserve_b / supply^2 decreased for seed 0x{initial_seed:016X} at step {step}"
        );
        if (4..=8).contains(&op) {
            assert!(
                ra1 * s0 >= ra0 * s1,
                "reserve_a / supply decreased for seed 0x{initial_seed:016X} at step {step}"
            );
            assert!(
                rb1 * s0 >= rb0 * s1,
                "reserve_b / supply decreased for seed 0x{initial_seed:016X} at step {step}"
            );
        }
    }
}

#[test]
fn test_property_fuzz_invariants_across_random_operations() {
    let iterations: usize = std::env::var("AMM_FUZZ_ITERATIONS")
        .ok()
        .map(|raw| {
            raw.trim()
                .replace('_', "")
                .parse::<usize>()
                .unwrap_or_else(|e| panic!("invalid AMM_FUZZ_ITERATIONS '{raw}': {e}"))
        })
        .unwrap_or(DEFAULT_FUZZ_ITERATIONS);

    let mut seeds = DEFAULT_FUZZ_SEEDS.to_vec();
    if let Ok(raw_seed) = std::env::var("AMM_FUZZ_SEED") {
        seeds.push(parse_fuzz_seed(&raw_seed));
    }

    for seed in seeds {
        if let Err(payload) =
            std::panic::catch_unwind(|| run_property_fuzz_invariants(seed, iterations))
        {
            eprintln!(
                "Property fuzz test failed for seed 0x{seed:016X} (iterations={iterations}). \
                 Reproduce with: AMM_FUZZ_SEED=0x{seed:016X} AMM_FUZZ_ITERATIONS={iterations}"
            );
            std::panic::resume_unwind(payload);
        }
    }
}

#[test]
fn test_architecture_worked_numeric_example() {
    let ctx = common::setup();
    let env = &ctx.env;
    let token_a = ctx.token_a();
    let token_b = ctx.token_b();
    let pool = ctx.pool();
    let pool_id = &ctx.pool_id;

    let lp1 = Address::generate(env);
    let lp2 = Address::generate(env);
    let trader = Address::generate(env);

    ctx.mint(&lp1, 10_000, 40_000);
    ctx.mint(&lp2, 5_000, 25_000);
    ctx.mint(&trader, 1_000, 0);

    pool.initialize(&ctx.token_a_id, &ctx.token_b_id, &ctx.admin);
    assert_eq!(pool.get_fee_rate(), 30);

    // Step 1: First deposit (locks 1_000 MINIMUM_LIQUIDITY out of 20_000).
    let lp1_shares = pool.add_liquidity(&lp1, &10_000, &40_000, &0, &0, &u32::MAX);
    assert_eq!(lp1_shares, 19_000);
    let info1 = pool.get_pool_info();
    assert_eq!(info1.reserve_a, 10_000);
    assert_eq!(info1.reserve_b, 40_000);
    assert_eq!(info1.lp_token_supply, 20_000);

    // Step 2: Second deposit, ratio-matched (5_000 A and 20_000 B transferred; 5_000 B untouched).
    let lp2_shares = pool.add_liquidity(&lp2, &5_000, &25_000, &0, &0, &u32::MAX);
    assert_eq!(lp2_shares, 10_000);
    assert_eq!(token_b.balance(&lp2), 5_000);
    let info2 = pool.get_pool_info();
    assert_eq!(info2.reserve_a, 15_000);
    assert_eq!(info2.reserve_b, 60_000);
    assert_eq!(info2.lp_token_supply, 30_000);

    // Step 3: Swap 1_000 A -> B with 30 bps fee (rounds down from 3_739.451... to 3_739).
    let amount_out =
        pool.swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &1_000, &0, &u32::MAX);
    assert_eq!(amount_out, 3_739);
    assert_eq!(token_b.balance(&trader), 3_739);
    let info3 = pool.get_pool_info();
    assert_eq!(info3.reserve_a, 16_000);
    assert_eq!(info3.reserve_b, 56_261);
    assert_eq!(info3.lp_token_supply, 30_000);
    assert_eq!(info3.reserve_a * info3.reserve_b, 900_176_000);

    // Step 4: LP2 partially withdraws 5_000 shares (both payouts round down).
    let (withdrawn_a, withdrawn_b) = pool.remove_liquidity(&lp2, &5_000, &0, &0, &u32::MAX);
    assert_eq!(withdrawn_a, 2_666);
    assert_eq!(withdrawn_b, 9_376);
    let info4 = pool.get_pool_info();
    assert_eq!(info4.reserve_a, 13_334);
    assert_eq!(info4.reserve_b, 46_885);
    assert_eq!(info4.lp_token_supply, 25_000);
    assert_eq!(pool.get_liquidity_position(&lp2).lp_token_balance, 5_000);
    assert_eq!(token_a.balance(pool_id), info4.reserve_a);
    assert_eq!(token_b.balance(pool_id), info4.reserve_b);
}

#[test]
fn test_direct_token_transfer_does_not_change_pool_accounting() {
    let ctx = common::setup();
    let env = &ctx.env;
    let token_a = ctx.token_a();
    let token_b = ctx.token_b();
    let pool = ctx.pool();
    let pool_id = &ctx.pool_id;

    let lp = Address::generate(env);
    let trader = Address::generate(env);

    ctx.mint(&lp, 10_000, 10_000);
    ctx.mint(&trader, 1_000, 0);

    pool.initialize(&ctx.token_a_id, &ctx.token_b_id, &ctx.admin);
    let shares = pool.add_liquidity(&lp, &10_000, &10_000, &0, &0, &u32::MAX);

    let info_before = pool.get_pool_info();
    let lp_before = pool.get_liquidity_position(&lp);

    // Direct transfer to the pool contract address bypasses AMM accounting.
    ctx.sac_a().mint(pool_id, &500);
    assert_eq!(token_a.balance(pool_id), info_before.reserve_a + 500);
    assert_eq!(token_b.balance(pool_id), info_before.reserve_b);

    // Reserves and LP accounting remain unchanged by the direct transfer.
    let info_after_transfer = pool.get_pool_info();
    assert_eq!(info_after_transfer.reserve_a, 10_000);
    assert_eq!(info_after_transfer.reserve_b, 10_000);
    assert_eq!(
        info_after_transfer.lp_token_supply,
        info_before.lp_token_supply
    );
    assert_eq!(
        pool.get_liquidity_position(&lp).lp_token_balance,
        lp_before.lp_token_balance
    );

    // Swap quote/output is based on tracked reserves, not the inflated token balance.
    let amount_out =
        pool.swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &1_000, &0, &u32::MAX);
    assert_eq!(amount_out, 906);
    let info_after_swap = pool.get_pool_info();
    assert_eq!(info_after_swap.reserve_a, 11_000);
    assert_eq!(info_after_swap.reserve_b, 9_094);
    assert_eq!(info_after_swap.lp_token_supply, 10_000);
    assert_eq!(token_a.balance(pool_id), 11_500);
    assert_eq!(token_b.balance(pool_id), 9_094);

    // LP withdrawal uses tracked reserves; directly transferred tokens stay stranded.
    let (withdrawn_a, withdrawn_b) = pool.remove_liquidity(&lp, &shares, &0, &0, &u32::MAX);
    let info_after_withdraw = pool.get_pool_info();
    assert_eq!(withdrawn_a, 9_900);
    assert_eq!(withdrawn_b, 8_184);
    assert_eq!(info_after_withdraw.reserve_a, 1_100);
    assert_eq!(info_after_withdraw.reserve_b, 910);
    assert_eq!(info_after_withdraw.lp_token_supply, 1_000);

    assert_eq!(pool.get_liquidity_position(&lp).lp_token_balance, 0);
}
