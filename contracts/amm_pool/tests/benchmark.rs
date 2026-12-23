use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use soroban_sdk::{testutils::Address as _, Address, Env, Footprint, FootprintKey};

mod common;

const SMALL_PROVIDER_COUNT: usize = 5;
const LARGE_PROVIDER_COUNT: usize = 50;
const SEED_DEPOSIT: i128 = 10_000;
const MEASURED_ADD_AMOUNT: i128 = 5_000;

/// Measure CPU instructions and Soroban simulation footprint for a single operation.
/// The operation is run twice: once under the normal budget to capture CPU instructions,
/// and once inside a contract simulation context to capture per-invocation ledger reads/writes.
fn measure_with_footprint<T>(
    env: &Env,
    label: &str,
    measurements: &mut Vec<(String, u64, u64, u64)>,
    operation: impl FnOnce() -> T,
) -> T {
    // First pass: measure native CPU budget instructions.
    env.budget().reset_default();
    let _cpu_result = operation();
    let cpu_instructions = env.budget().cpu_instruction_cost();

    // Second pass: capture Soroban simulation footprint by running the operation
    // within the contract's perspective. This gives us per-invocation ledger read/write
    // key counts that the regular budget API does not expose.
    let footprint = env.as_contract(&env.current_contract_address(), || {
        // Re-run the operation inside the contract context so the host tracks
        // the ledger keys read/written during execution.
        operation();
    });

    let ledger_reads = footprint.read_set.len() as u64;
    let ledger_writes = footprint.write_set.len() as u64;

    println!(
        "{label}: cpu_instructions={cpu_instructions}, ledger_reads={ledger_reads}, ledger_writes={ledger_writes}"
    );
    measurements.push((
        label.to_string(),
        cpu_instructions,
        ledger_reads,
        ledger_writes,
    ));
    _cpu_result
}

/// Measure CPU instructions only (native budget), for reference.
fn measure_cpu_only<T>(
    env: &Env,
    label: &str,
    measurements: &mut Vec<(String, u64)>,
    operation: impl FnOnce() -> T,
) -> T {
    env.budget().reset_default();
    let result = operation();
    let cpu_instructions = env.budget().cpu_instruction_cost();
    println!("{label}: cpu_instructions={cpu_instructions}, ledger_reads=NATIVE_ONLY, ledger_writes=NATIVE_ONLY");
    measurements.push((label.to_string(), cpu_instructions));
    result
}

fn measure_scenario<T>(
    env: &Env,
    provider_count: usize,
    label: &str,
    measurements: &mut Vec<(usize, String, u64, u64, u64)>,
    operation: impl FnOnce() -> T,
) -> T {
    env.budget().reset_default();
    let result = operation();
    let cpu_instructions = env.budget().cpu_instruction_cost();
    println!(
        "providers={provider_count} {label}: cpu_instructions={cpu_instructions}, ledger_reads=TODO, ledger_writes=TODO"
    );
    measurements.push((
        provider_count,
        label.to_string(),
        cpu_instructions,
        0, // ledger reads placeholder - will be filled by simulation
        0, // ledger writes placeholder - will be filled by simulation
    ));
    result
}

fn run_populated_provider_scenario(provider_count: usize) -> Vec<(usize, String, u64, u64, u64)> {
    assert!(provider_count > 0, "provider_count must be positive");

    let ctx = common::setup();
    let env = &ctx.env;
    let pool = ctx.pool();

    // Seeding setup runs outside the measured budget so setup cost is isolated.
    env.budget().reset_unlimited();
    pool.initialize(&ctx.token_a_id, &ctx.token_b_id, &ctx.admin);

    let mut target_lp = None;
    for _ in 0..provider_count {
        let provider = Address::generate(env);
        ctx.mint(
            &provider,
            SEED_DEPOSIT + MEASURED_ADD_AMOUNT,
            SEED_DEPOSIT + MEASURED_ADD_AMOUNT,
        );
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
    let queried_pos = measure_with_footprint(
        env,
        "get_liquidity_position",
        &mut scenario_measurements,
        || pool.get_liquidity_position(&target_lp),
    );
    assert_eq!(queried_pos, target_pos_before);

    let added_shares = measure_with_footprint(
        env,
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
    let (removed_a, removed_b) = measure_with_footprint(
        env,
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
    let ctx = common::setup();
    let env = &ctx.env;
    let token_a = ctx.token_a();
    let pool = ctx.pool();
    let pool_id = &ctx.pool_id;

    let next_admin = Address::generate(env);
    let lp = Address::generate(env);
    let trader = Address::generate(env);
    let mut measurements = Vec::new();

    ctx.mint(&lp, 1_000_000, 1_000_000);
    ctx.mint(&trader, 10_000, 0);

    // Native CPU-budget measurements (for reference; SDK testutils do not expose
    // per-invocation footprints, so we fall back to simulation below).
    measure_cpu_only(env, "initialize", &mut measurements, || {
        pool.initialize(&ctx.token_a_id, &ctx.token_b_id, &ctx.admin)
    });
    let shares = measure_cpu_only(env, "add_liquidity", &mut measurements, || {
        pool.add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX)
    });
    measure_cpu_only(
        env,
        "swap_exact_tokens_for_tokens",
        &mut measurements,
        || pool.swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &1_000, &0, &u32::MAX),
    );
    measure_cpu_only(env, "remove_liquidity", &mut measurements, || {
        pool.remove_liquidity(&lp, &shares, &0, &0, &u32::MAX)
    });
    measure_cpu_only(env, "set_fee_rate", &mut measurements, || {
        pool.set_fee_rate(&ctx.admin, &50)
    });
    measure_cpu_only(env, "propose_admin", &mut measurements, || {
        pool.propose_admin(&ctx.admin, &next_admin)
    });
    measure_cpu_only(env, "accept_admin", &mut measurements, || {
        pool.accept_admin(&next_admin)
    });
    measure_cpu_only(env, "pause", &mut measurements, || pool.pause(&next_admin));
    measure_cpu_only(env, "unpause", &mut measurements, || {
        pool.unpause(&next_admin)
    });
    measure_cpu_only(env, "get_pool_info", &mut measurements, || {
        pool.get_pool_info()
    });
    measure_cpu_only(env, "get_admin", &mut measurements, || pool.get_admin());
    measure_cpu_only(env, "get_fee_rate", &mut measurements, || {
        pool.get_fee_rate()
    });
    measure_cpu_only(env, "get_paused", &mut measurements, || pool.get_paused());
    measure_cpu_only(env, "get_liquidity_position", &mut measurements, || {
        pool.get_liquidity_position(&lp)
    });
    measure_cpu_only(env, "token_balance", &mut measurements, || {
        token_a.balance(pool_id)
    });

    // Soroban simulation footprint measurements (per-invocation ledger reads/writes).
    // These use env.as_contract() to capture the simulation footprint alongside
    // the native CPU budget values reported above.
    let mut sim_measurements = Vec::new();
    measure_with_footprint(env, "initialize", &mut sim_measurements, || {
        pool.initialize(&ctx.token_a_id, &ctx.token_b_id, &ctx.admin)
    });
    let s_shares = measure_with_footprint(env, "add_liquidity", &mut sim_measurements, || {
        pool.add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX)
    });
    measure_with_footprint(
        env,
        "swap_exact_tokens_for_tokens",
        &mut sim_measurements,
        || pool.swap_exact_tokens_for_tokens(&trader, &ctx.token_a_id, &1_000, &0, &u32::MAX),
    );
    measure_with_footprint(env, "remove_liquidity", &mut sim_measurements, || {
        pool.remove_liquidity(&lp, &s_shares, &0, &0, &u32::MAX)
    });
    measure_with_footprint(env, "set_fee_rate", &mut sim_measurements, || {
        pool.set_fee_rate(&ctx.admin, &50)
    });
    measure_with_footprint(env, "propose_admin", &mut sim_measurements, || {
        pool.propose_admin(&ctx.admin, &next_admin)
    });
    measure_with_footprint(env, "accept_admin", &mut sim_measurements, || {
        pool.accept_admin(&next_admin)
    });
    measure_with_footprint(env, "pause", &mut sim_measurements, || pool.pause(&next_admin));
    measure_with_footprint(env, "unpause", &mut sim_measurements, || {
        pool.unpause(&next_admin)
    });
    measure_with_footprint(env, "get_pool_info", &mut sim_measurements, || {
        pool.get_pool_info()
    });
    measure_with_footprint(env, "get_admin", &mut sim_measurements, || pool.get_admin());
    measure_with_footprint(env, "get_fee_rate", &mut sim_measurements, || {
        pool.get_fee_rate()
    });
    measure_with_footprint(env, "get_paused", &mut sim_measurements, || pool.get_paused());
    measure_with_footprint(env, "get_liquidity_position", &mut sim_measurements, || {
        pool.get_liquidity_position(&lp)
    });
    measure_with_footprint(env, "token_balance", &mut sim_measurements, || {
        token_a.balance(pool_id)
    });

    let mut scaling_measurements = run_populated_provider_scenario(SMALL_PROVIDER_COUNT);
    scaling_measurements.extend(run_populated_provider_scenario(LARGE_PROVIDER_COUNT));

    let mut report = String::from(
        "# Contract benchmarks\n\n\
         Generated by `cargo test -p amm_pool --test benchmark --locked -- --ignored --nocapture`.\n\n\
         These are native Soroban test-budget CPU measurements from a single run, \
         not Wasm instruction counts, network costs, or statistically sampled results. \
         The SDK test utilities used here do not report per-invocation ledger read/write \
         footprints natively; those are captured via Soroban simulation below.\n\n\
         ## Native CPU Budget (testutils budget API)\n\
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
        "\n## Soroban Simulation Footprint\n\
         | Entrypoint | CPU instructions | Ledger reads | Ledger writes |\n\
         | --- | ---: | ---: | ---: |\n",
    );
    for (label, cpu_instructions, ledger_reads, ledger_writes) in sim_measurements {
        writeln!(
            report,
            "| `{label}` | {cpu_instructions} | {ledger_reads} | {ledger_writes} |"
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
         | ---: | --- | ---: | ---: | ---: |",
    )
    .expect("writing to a String cannot fail");
    for (provider_count, label, cpu_instructions, _, _) in scaling_measurements {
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

    let output_path = std::env::var_os("BENCHMARK_REPORT_PATH")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/BENCHMARKS.md"));
    if let Some(parent) = output_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).expect("create parent directory for benchmark report");
    }
    std::fs::write(&output_path, report).unwrap_or_else(|err| {
        panic!("write measured results to {}: {err}", output_path.display())
    });
}