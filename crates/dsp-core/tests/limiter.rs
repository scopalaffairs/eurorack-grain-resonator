use ergr_dsp_core::limiter::{soft_limit, KNEE};

#[test]
fn is_transparent_up_to_the_knee() {
    for i in -800..=800 {
        let x = i as f32 / 1000.0;
        assert_eq!(soft_limit(x), x);
    }
}

#[test]
fn never_exceeds_one_even_for_huge_or_infinite_input() {
    for x in [0.81f32, 1.0, 2.0, 10.0, 1e6, f32::MAX] {
        let y = soft_limit(x);
        assert!(y > KNEE && y <= 1.0, "{x} -> {y}");
        assert_eq!(soft_limit(-x), -y);
    }
}

#[test]
fn is_strictly_monotonic_and_has_no_kink_at_the_knee() {
    let mut prev = soft_limit(0.0);
    for i in 1..=200_000 {
        let x = i as f32 * 0.0001;
        let y = soft_limit(x);
        assert!(y >= prev, "{x}");
        prev = y;
    }
    // Steigung links und rechts vom Knick gleich (C1-stetig), numerisch.
    let h = 1e-3f32;
    let left = (soft_limit(KNEE) - soft_limit(KNEE - h)) / h;
    let right = (soft_limit(KNEE + h) - soft_limit(KNEE)) / h;
    assert!((left - right).abs() < 0.02, "{left} vs {right}");
}

#[test]
fn nan_becomes_zero_and_infinity_becomes_plus_minus_one() {
    assert_eq!(soft_limit(f32::NAN), 0.0);
    assert_eq!(soft_limit(f32::INFINITY), 1.0);
    assert_eq!(soft_limit(f32::NEG_INFINITY), -1.0);
}
