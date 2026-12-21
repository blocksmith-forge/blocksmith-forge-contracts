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
