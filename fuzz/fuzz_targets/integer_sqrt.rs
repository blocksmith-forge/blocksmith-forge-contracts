#![no_main]

use amm_pool::math::integer_sqrt;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|value: i128| {
    let r = integer_sqrt(value);

    if value <= 0 {
        assert_eq!(r, 0, "integer_sqrt({value}) must return 0 for non-positive inputs");
        return;
    }

    assert!(r >= 1, "integer_sqrt({value}) returned non-positive root {r}");

    let sq = r
        .checked_mul(r)
        .expect("r * r must not overflow i128 for positive sqrt");
    assert!(sq <= value, "r^2 ({sq}) exceeded input {value}");

    if let Some(next_r) = r.checked_add(1) {
        if let Some(next_sq) = next_r.checked_mul(next_r) {
            assert!(
                next_sq > value,
                "(r + 1)^2 ({next_sq}) was not strictly greater than {value}"
            );
        }
    }
});
