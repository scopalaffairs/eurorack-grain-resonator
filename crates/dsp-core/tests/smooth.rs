use ergr_dsp_core::smooth::Smoother;

#[test]
fn reaches_about_63_percent_after_one_time_constant() {
    let sr = 48_000.0;
    let mut s = Smoother::new(0.0);
    s.set_time(sr, 0.010);
    s.set_target(1.0);
    let mut v = 0.0;
    for _ in 0..480 {
        v = s.next();
    }
    assert!((v - 0.632).abs() < 0.01, "{v}");
}

#[test]
fn without_time_it_jumps_and_jump_sets_value_and_target() {
    let mut s = Smoother::new(0.0);
    s.set_target(2.0);
    assert_eq!(s.next(), 2.0);
    s.jump(5.0);
    assert_eq!(s.value(), 5.0);
    assert_eq!(s.next(), 5.0);
}

#[test]
fn converges_exactly_and_never_overshoots() {
    let mut s = Smoother::new(0.0);
    s.set_time(48_000.0, 0.005);
    s.set_target(1.0);
    let mut prev = 0.0;
    for _ in 0..200_000 {
        let v = s.next();
        assert!(v >= prev && v <= 1.0);
        prev = v;
    }
    assert_eq!(prev, 1.0);
}
