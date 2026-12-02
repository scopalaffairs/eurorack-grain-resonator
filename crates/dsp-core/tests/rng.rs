use ergr_dsp_core::rng::Pcg32;

#[test]
fn matches_pcg32_reference_sequence() {
    // Referenz: pcg32-demo.c mit pcg32_srandom(42, 54).
    let mut rng = Pcg32::new(42, 54);
    let expected = [
        0xa15c02b7u32,
        0x7b47f409,
        0xba1d3330,
        0x83d2f293,
        0xbfa4784b,
        0xcbed606e,
    ];
    for e in expected {
        assert_eq!(rng.next_u32(), e);
    }
}

#[test]
fn same_seed_same_sequence_different_seed_differs() {
    let mut a = Pcg32::new(7, 1);
    let mut b = Pcg32::new(7, 1);
    let mut c = Pcg32::new(8, 1);
    let mut differs = false;
    for _ in 0..64 {
        let (x, y, z) = (a.next_u32(), b.next_u32(), c.next_u32());
        assert_eq!(x, y);
        differs |= x != z;
    }
    assert!(differs);
}

#[test]
fn bipolar_stays_in_range_and_is_roughly_centered() {
    let mut rng = Pcg32::new(1, 1);
    let mut sum = 0.0f64;
    for _ in 0..100_000 {
        let v = rng.next_bipolar();
        assert!((-1.0..1.0).contains(&v), "{v}");
        sum += v as f64;
    }
    assert!((sum / 100_000.0).abs() < 0.01);
}
