use std::fmt::Write as _;
use std::path::Path;

use soroban_sdk::{
    testutils::Address as _,
    token::{StellarAssetClient, TokenClient},
    Address, Env,
};

use amm_pool::{AMMPool, AMMPoolClient};

const SMALL_PROVIDER_COUNT: usize = 5;
const LARGE_PROVIDER_COUNT: usize = 50;
const SEED_DEPOSIT: i128 = 10_000;
const MEASURED_ADD_AMOUNT: i128 = 5_000;

fn measure<T>(
    env: &Env,
    label: &str,
    measurements: &mut Vec<(String, u64)>,
    operation: impl FnOnce() -> T,
) -> T {
    env.budget().reset_default();
    let result = operation();
    let cpu_instructions = env.budget().cpu_instruction_cost();
    println!("{label}: cpu_instructions={cpu_instructions}, ledger_reads=TODO, ledger_writes=TODO");
    measurements.push((label.to_string(), cpu_instructions));
    result
}

fn measure_scenario<T>(
    env: &Env,
    provider_count: usize,
    label: &str,
    measurements: &mut Vec<(usize, String, u64)>,
    operation: impl FnOnce() -> T,
) -> T {
    env.budget().reset_default();
    let result = operation();
    let cpu_instructions = env.budget().cpu_instruction_cost();
    println!(
        "providers={provider_count} {label}: cpu_instructions={cpu_instructions}, ledger_reads=TODO, ledger_writes=TODO"
    );
    measurements.push((provider_count, label.to_string(), cpu_instructions));
    result
}

fn run_populated_provider_scenario(provider_count: usize) -> Vec<(usize, String, u64)> {
    assert!(provider_count > 0, "provider_count must be positive");

    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let issuer = Address::generate(&env);
    let token_a_id = env
        .register_stellar_asset_contract_v2(issuer.clone())
        .address();
    let token_b_id = env.register_stellar_asset_contract_v2(issuer).address();
    let sac_a = StellarAssetClient::new(&env, &token_a_id);
    let sac_b = StellarAssetClient::new(&env, &token_b_id);
    let pool_id = env.register_contract(None, AMMPool);
    let pool = AMMPoolClient::new(&env, &pool_id);

    // Seeding setup runs outside the measured budget so setup cost is isolated.
    env.budget().reset_unlimited();
    pool.initialize(&token_a_id, &token_b_id, &admin);

    let mut target_lp = None;
    for _ in 0..provider_count {
        let provider = Address::generate(&env);
        sac_a.mint(&provider, &(SEED_DEPOSIT + MEASURED_ADD_AMOUNT));
        sac_b.mint(&provider, &(SEED_DEPOSIT + MEASURED_ADD_AMOUNT));
        let minted = pool.add_liquidity(&provider, &SEED_DEPOSIT, &SEED_DEPOSIT, &0, &0, &u32::MAX);
        assert!(minted > 0);
        target_lp = Some(provider);
    }

    let target_lp = target_lp.expect("at least one provider was seeded");
    let info_before = pool.get_pool_info();
    assert_eq!(
        info_before.reserve_a,
        (provider_count as i128) * SEED_DEPOSIT
    );
    assert_eq!(
        info_before.reserve_b,
        (provider_count as i128) * SEED_DEPOSIT
    );
    let target_pos_before = pool.get_liquidity_position(&target_lp);
    assert!(target_pos_before.lp_token_balance > 0);

    let mut scenario_measurements = Vec::new();
    let queried_pos = measure_scenario(
        &env,
        provider_count,
        "get_liquidity_position",
        &mut scenario_measurements,
        || pool.get_liquidity_position(&target_lp),
    );
    assert_eq!(queried_pos, target_pos_before);

    let added_shares = measure_scenario(
        &env,
        provider_count,
        "add_liquidity",
        &mut scenario_measurements,
        || {
            pool.add_liquidity(
                &target_lp,
                &MEASURED_ADD_AMOUNT,
                &MEASURED_ADD_AMOUNT,
                &0,
                &0,
                &u32::MAX,
            )
        },
    );
    assert!(added_shares > 0);

    let partial_burn = target_pos_before.lp_token_balance / 2;
    let (removed_a, removed_b) = measure_scenario(
        &env,
        provider_count,
        "remove_liquidity",
        &mut scenario_measurements,
        || pool.remove_liquidity(&target_lp, &partial_burn, &0, &0, &u32::MAX),
    );
    assert!(removed_a > 0 && removed_b > 0);

    // Confirm reserves and active positions remain valid after measurements.
    env.budget().reset_unlimited();
    let info_after = pool.get_pool_info();
    assert!(info_after.reserve_a > 0 && info_after.reserve_b > 0);
    assert!(pool.get_liquidity_position(&target_lp).lp_token_balance > 0);

    scenario_measurements
}

#[test]
#[ignore = "run explicitly in CI to print benchmark measurements"]
fn benchmark_pool_entrypoints() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let next_admin = Address::generate(&env);
    let lp = Address::generate(&env);
    let trader = Address::generate(&env);
    let issuer = Address::generate(&env);
    let token_a_id = env
        .register_stellar_asset_contract_v2(issuer.clone())
        .address();
    let token_b_id = env.register_stellar_asset_contract_v2(issuer).address();
    let token_a = TokenClient::new(&env, &token_a_id);
    let sac_a = StellarAssetClient::new(&env, &token_a_id);
    let sac_b = StellarAssetClient::new(&env, &token_b_id);
    let pool_id = env.register_contract(None, AMMPool);
    let pool = AMMPoolClient::new(&env, &pool_id);
    let mut measurements = Vec::new();

    sac_a.mint(&lp, &1_000_000);
    sac_b.mint(&lp, &1_000_000);
    sac_a.mint(&trader, &10_000);

    measure(&env, "initialize", &mut measurements, || {
        pool.initialize(&token_a_id, &token_b_id, &admin)
    });
    let shares = measure(&env, "add_liquidity", &mut measurements, || {
        pool.add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX)
    });
    measure(
        &env,
        "swap_exact_tokens_for_tokens",
        &mut measurements,
        || pool.swap_exact_tokens_for_tokens(&trader, &token_a_id, &1_000, &0, &u32::MAX),
    );
    measure(&env, "remove_liquidity", &mut measurements, || {
        pool.remove_liquidity(&lp, &shares, &0, &0, &u32::MAX)
    });
    measure(&env, "set_fee_rate", &mut measurements, || {
        pool.set_fee_rate(&admin, &50)
    });
    measure(&env, "propose_admin", &mut measurements, || {
        pool.propose_admin(&admin, &next_admin)
    });
    measure(&env, "accept_admin", &mut measurements, || {
        pool.accept_admin(&next_admin)
    });
    measure(&env, "pause", &mut measurements, || pool.pause(&next_admin));
    measure(&env, "unpause", &mut measurements, || {
        pool.unpause(&next_admin)
    });
    measure(&env, "get_pool_info", &mut measurements, || {
        pool.get_pool_info()
    });
    measure(&env, "get_admin", &mut measurements, || pool.get_admin());
    measure(&env, "get_fee_rate", &mut measurements, || {
        pool.get_fee_rate()
    });
    measure(&env, "get_paused", &mut measurements, || pool.get_paused());
    measure(&env, "get_liquidity_position", &mut measurements, || {
        pool.get_liquidity_position(&lp)
    });
    measure(&env, "token_balance", &mut measurements, || {
        token_a.balance(&pool_id)
    });

    let mut scaling_measurements = run_populated_provider_scenario(SMALL_PROVIDER_COUNT);
    scaling_measurements.extend(run_populated_provider_scenario(LARGE_PROVIDER_COUNT));

    let mut report = String::from(
        "# Contract benchmarks\n\n\
         Generated by `cargo test -p amm_pool --test benchmark --locked -- --ignored --nocapture`.\n\n\
         These are native Soroban test-budget CPU measurements from a single run, \
         not Wasm instruction counts, network costs, or statistically sampled results. \
         The SDK test utilities used here do not report per-invocation ledger read/write \
         footprints; those remain TODO until measured with Soroban simulation.\n\n\
         | Entrypoint | CPU instructions | Ledger reads | Ledger writes |\n\
         | --- | ---: | ---: | ---: |\n",
    );
    for (label, cpu_instructions) in measurements {
        writeln!(
            report,
            "| `{label}` | {cpu_instructions} | `TODO: Soroban simulation` | `TODO: Soroban simulation` |"
        )
        .expect("writing to a String cannot fail");
    }
    writeln!(
        report,
        "\nRun environment: {} / {}. Values are overwritten by the next real benchmark run.\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    )
    .expect("writing to a String cannot fail");

    writeln!(
        report,
        "## Multi-Provider Scaling Scenarios\n\n\
         Repeatable scenarios seeding a small (`{SMALL_PROVIDER_COUNT}`) and a larger (`{LARGE_PROVIDER_COUNT}`) \
         number of active liquidity providers before measuring a single provider's isolated \
         `get_liquidity_position`, `add_liquidity`, and partial `remove_liquidity` calls \
         (with provider seeding excluded from the measured budget and valid reserves/positions preserved).\n\n\
         These are one-run native Soroban test-budget CPU measurements; they do not report \
         ledger read/write footprints or constitute an asymptotic complexity proof.\n\n\
         | Active providers | Entrypoint | CPU instructions | Ledger reads | Ledger writes |\n\
         | ---: | --- | ---: | ---: | ---: |"
    )
    .expect("writing to a String cannot fail");
    for (provider_count, label, cpu_instructions) in scaling_measurements {
        writeln!(
            report,
            "| {provider_count} | `{label}` | {cpu_instructions} | `TODO: Soroban simulation` | `TODO: Soroban simulation` |"
        )
        .expect("writing to a String cannot fail");
    }
    writeln!(
        report,
        "\nScenario sizes: `{SMALL_PROVIDER_COUNT}` and `{LARGE_PROVIDER_COUNT}` active LP positions. \
         Run environment: {} / {}.\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    )
    .expect("writing to a String cannot fail");

    report.push_str(
        "## Wasm Size Budget\n\n\
         The `Build Wasm` CI job in `.github/workflows/ci.yml` enforces a maximum release Wasm size \
         for `target/wasm32-unknown-unknown/release/amm_pool.wasm` and publishes the exact size and \
         utilization table to the GitHub Actions job summary.\n\n\
         | Artifact | Budget (bytes) | Current release size | Rationale |\n\
         | --- | ---: | --- | --- |\n\
         | `amm_pool.wasm` | `65536` (64 KiB) | Reported in the `Build Wasm` CI job summary | Matches the Soroban 64 KiB contract Wasm size limit while leaving headroom for minor contract additions and Rust toolchain variance; tighten after recording a release-optimized baseline (`stellar contract optimize` / `opt-level = \"z\"`). |\n",
    );

    let output_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/BENCHMARKS.md");
    std::fs::write(output_path, report).expect("write measured results to docs/BENCHMARKS.md");
}
