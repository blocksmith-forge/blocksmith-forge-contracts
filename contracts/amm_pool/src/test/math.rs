use super::*;
#[test]
fn test_math_unit_edge_cases() {
    assert_eq!(
        checked_add(i128::MAX, 1),
        Err(ContractError::ArithmeticOverflow)
    );
    assert_eq!(
        checked_sub(i128::MIN, 1),
        Err(ContractError::ArithmeticOverflow)
    );
    assert_eq!(
        checked_mul(i128::MAX, 2),
        Err(ContractError::ArithmeticOverflow)
    );
    assert_eq!(checked_div(10, 0), Err(ContractError::DivisionByZero));
    assert_eq!(
        checked_div(i128::MIN, -1),
        Err(ContractError::ArithmeticOverflow)
    );

    assert_eq!(integer_sqrt(-5), 0);
    assert_eq!(integer_sqrt(0), 0);
    assert_eq!(integer_sqrt(1), 1);
    assert_eq!(integer_sqrt(16), 4);
    assert_eq!(integer_sqrt(17), 4);
    assert!(integer_sqrt(i128::MAX) > 0);

    let bad_pool = PoolInfo {
        token_a: Address::generate(&Env::default()),
        token_b: Address::generate(&Env::default()),
        reserve_a: 100,
        reserve_b: 0,
        total_liquidity: 0,
        lp_token_supply: 0,
    };
    assert_eq!(
        quote_deposit(&bad_pool, 10_000, 10_000),
        Err(ContractError::InvalidReserve)
    );

    let bad_pool2 = PoolInfo {
        lp_token_supply: 100,
        ..bad_pool
    };
    assert_eq!(
        quote_deposit(&bad_pool2, 10_000, 10_000),
        Err(ContractError::InvalidReserve)
    );

    let rounding_pool = PoolInfo {
        reserve_a: 3,
        reserve_b: 2,
        lp_token_supply: 6,
        ..bad_pool2.clone()
    };
    let deposit = quote_deposit(&rounding_pool, 2, 2).unwrap();
    assert_eq!(
        (deposit.used_a, deposit.used_b, deposit.lp_tokens),
        (2, 2, 4)
    );
    assert_eq!(
        quote_deposit(&rounding_pool, 0, 1),
        Err(ContractError::InvalidPoolRatio)
    );

    assert_eq!(
        quote_withdrawal(0, 100, 100, 10),
        Err(ContractError::InvalidReserve)
    );
    assert_eq!(
        quote_swap_output(0, 100, 10, 30),
        Err(ContractError::InvalidReserve)
    );
    assert_eq!(
        quote_swap_output(100, 100, 10, MAX_FEE_BPS + 1),
        Err(ContractError::InvalidFeeRate)
    );
    assert_eq!(
        quote_swap_output(100, 100, 0, 30),
        Err(Ok(ContractError::InvalidAmount)
            .err()
            .unwrap_or(ContractError::InvalidAmount))
    );
}
#[test]
fn test_public_entrypoints_return_arithmetic_overflow() {
    let ctx = setup_initialized();
    let lp = Address::generate(&ctx.env);
    let trader = Address::generate(&ctx.env);

    // Initial deposit overflows `checked_mul(amount_a, amount_b)` before any token transfer.
    assert_eq!(
        ctx.pool
            .try_add_liquidity(&lp, &i128::MAX, &2, &0, &0, &u32::MAX),
        Err(Ok(ContractError::ArithmeticOverflow))
    );

    // Seed a valid pool and verify swap quote + swap overflow `checked_mul(amount_in, fee_multiplier)`.
    ctx.token_a_admin.mint(&lp, &100_000);
    ctx.token_b_admin.mint(&lp, &100_000);
    ctx.pool
        .add_liquidity(&lp, &100_000, &100_000, &0, &0, &u32::MAX);

    assert_eq!(
        ctx.pool.try_get_swap_quote(&ctx.token_a_id, &i128::MAX),
        Err(Ok(ContractError::ArithmeticOverflow))
    );
    assert_eq!(
        ctx.pool.try_swap_exact_tokens_for_tokens(
            &trader,
            &ctx.token_a_id,
            &i128::MAX,
            &0,
            &u32::MAX,
        ),
        Err(Ok(ContractError::ArithmeticOverflow))
    );
}
#[test]
fn test_unreachable_math_error_helpers() {
    // DivisionByZero: every public caller checks divisors > 0 first; cover checked_div directly.
    assert_eq!(checked_div(10, 0), Err(ContractError::DivisionByZero));
    assert_eq!(checked_div(0, 0), Err(ContractError::DivisionByZero));

    // InvalidPoolRatio: add_liquidity rejects non-positive amounts and div_ceil on positive
    // inputs is always >= 1; cover both branches of compute_optimal_amounts via quote_deposit.
    let env = Env::default();
    let pool = PoolInfo {
        token_a: Address::generate(&env),
        token_b: Address::generate(&env),
        reserve_a: 100,
        reserve_b: 100,
        total_liquidity: 200,
        lp_token_supply: 100,
    };
    // First branch: optimal_b = div_ceil(0 * 100, 100) = 0 <= amount_b -> InvalidPoolRatio.
    assert_eq!(
        quote_deposit(&pool, 0, 10),
        Err(ContractError::InvalidPoolRatio)
    );
    // Second branch: optimal_b = 10 > amount_b (0), optimal_a = div_ceil(0 * 100, 100) = 0 -> InvalidPoolRatio.
    assert_eq!(
        quote_deposit(&pool, 10, 0),
        Err(ContractError::InvalidPoolRatio)
    );
}
