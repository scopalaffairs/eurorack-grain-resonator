mod common;
use common::*;
use ergr_dsp_core::resonator::Mode;

fn impulse_response(sr: f32, f: f32, t60: f32, len: usize) -> Vec<f32> {
    let mut m = Mode::default();
    m.configure(sr, f, t60, 1.0);
    (0..len).map(|i| m.process(if i == 0 { 1.0 } else { 0.0 })).collect()
}

#[test]
fn unit_impulse_rings_with_peak_amplitude_equal_to_weight() {
    for (sr, f) in [(48_000.0f32, 110.0f32), (48_000.0, 440.0), (96_000.0, 3_000.0), (44_100.0, 8_000.0)] {
        let mut m = Mode::default();
        m.configure(sr, f, 4.0, 0.7);
        let y: Vec<f32> = (0..4_800).map(|i| m.process(if i == 0 { 1.0 } else { 0.0 })).collect();
        let p = peak(&y);
        assert!((p - 0.7).abs() < 0.07, "sr {sr} f {f}: peak {p}");
    }
}

#[test]
fn rings_at_the_requested_frequency_within_three_cents() {
    for sr in [44_100.0f32, 48_000.0, 96_000.0] {
        for f in [55.0f32, 440.0, 3_000.0] {
            let y = impulse_response(sr, f, 3.0, sr as usize);
            let est = estimate_freq(&y, sr as f64, f as f64);
            let err = cents_between(est, f as f64).abs();
            assert!(err < 3.0, "sr {sr} f {f}: {err} cent");
        }
    }
}

#[test]
fn decays_by_60_db_in_t60_seconds() {
    let sr = 48_000.0;
    let y = impulse_response(sr, 440.0, 1.0, sr as usize);
    let w = 2_205; // 46 ms, ca. 20 Perioden
    let early = rms(&y[(0.1 * sr) as usize - w / 2..][..w]);
    let late = rms(&y[(0.9 * sr) as usize - w / 2..][..w]);
    let drop = db(late / early);
    // 0,8 s Abstand bei 60 dB/s: -48 dB.
    assert!((drop + 48.0).abs() < 1.5, "{drop} dB");
}

#[test]
fn long_decay_at_low_frequency_stays_finite_and_decays() {
    let sr = 96_000.0;
    let y = impulse_response(sr, 20.0, 10.0, (sr * 12.0) as usize);
    assert!(y.iter().all(|v| v.is_finite()));
    assert!(peak(&y) < 2.0, "{}", peak(&y));
    let tail = rms(&y[(sr * 11.0) as usize..]);
    let head = rms(&y[..(sr * 0.5) as usize]);
    assert!(db(tail / head) < -60.0, "{} dB", db(tail / head));
}

#[test]
fn reconfiguring_while_ringing_does_not_jump() {
    let sr = 48_000.0;
    let mut m = Mode::default();
    m.configure(sr, 440.0, 2.0, 1.0);
    m.process(1.0);
    let mut prev = m.process(0.0); // Die ersten beiden Samples sind der Impulsanstieg; ab Sample 2 messen.
    let mut max_step = 0.0f32;
    for i in 2..4_800 {
        if i == 2_000 {
            m.configure(sr, 445.0, 2.0, 1.0);
        }
        let y = m.process(0.0);
        max_step = max_step.max((y - prev).abs());
        prev = y;
    }
    // Eine reine 440-Hz-Schwingung mit Amplitude 1 hat höchstens 2*pi*440/48000 = 0,0576 Schritt.
    assert!(max_step < 0.07, "{max_step}");
}

#[test]
fn decay_time_is_accurate_up_to_the_frequency_limit() {
    // Der Dämpfungsterm des TPT-Filters ist g*k/(1+g^2), nicht pi*f*k/fs: ohne Korrektur klingen
    // hohe Moden (ab ca. fs/8) zu lange nach, bei 0,44*fs etwa 8-mal.
    for (sr, f) in [
        (48_000.0f32, 440.0f32),
        (48_000.0, 5_000.0),
        (48_000.0, 12_000.0),
        (48_000.0, 18_000.0),
        (48_000.0, 21_000.0),
        (44_100.0, 19_000.0),
        (96_000.0, 40_000.0),
    ] {
        let y = impulse_response(sr, f, 1.0, sr as usize);
        let w = 1_000;
        let early = rms(&y[(0.1 * sr) as usize - w / 2..][..w]);
        let late = rms(&y[(0.5 * sr) as usize - w / 2..][..w]);
        let drop = db(late / early);
        // 0,4 s Abstand bei 60 dB/s: -24 dB.
        assert!((drop + 24.0).abs() < 3.0, "sr {sr} f {f}: {drop} dB statt -24 dB");
    }
}
