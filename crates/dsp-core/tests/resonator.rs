mod common;
use common::*;
use ergr_dsp_core::resonator::{Resonator, ResonatorShape, MAX_MODES};

fn ring(sr: f32, shape: ResonatorShape, len: usize) -> Vec<f32> {
    let mut r = Resonator::new(sr);
    r.configure(&shape);
    (0..len).map(|i| r.process(if i == 0 { 1.0 } else { 0.0 })).collect()
}

fn shape(f0: f32, material: f32, brightness: f32, decay: f32) -> ResonatorShape {
    ResonatorShape { f0_hz: f0, material, brightness, decay_s: decay }
}

#[test]
fn harmonic_material_sounds_at_f0_and_is_in_tune() {
    let sr = 48_000.0;
    let y = ring(sr, shape(220.0, 0.0, 0.5, 3.0), sr as usize);
    let est = estimate_freq(&y, sr as f64, 220.0);
    assert!(cents_between(est, 220.0).abs() < 3.0, "{} Hz", est);
}

#[test]
fn modes_above_the_frequency_limit_are_switched_off() {
    let mut r = Resonator::new(48_000.0);
    r.configure(&shape(1_000.0, 0.0, 1.0, 1.0));
    // Harmonisch: Moden bis 0,45 * 48000 = 21600 Hz, also n = 1..=21.
    assert_eq!(r.active_modes(), 21);
    r.configure(&shape(100.0, 0.0, 1.0, 1.0));
    assert_eq!(r.active_modes(), MAX_MODES);
    r.configure(&shape(30_000.0, 0.0, 1.0, 1.0));
    assert_eq!(r.active_modes(), 0);
}

#[test]
fn brightness_moves_energy_to_higher_modes() {
    let sr = 48_000.0;
    let dark = ring(sr, shape(220.0, 0.0, 0.0, 1.0), 24_000);
    let bright = ring(sr, shape(220.0, 0.0, 1.0, 1.0), 24_000);
    let hf = |x: &[f32]| rms(&x.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>()) / rms(x);
    assert!(hf(&bright) > 1.5 * hf(&dark), "{} vs {}", hf(&bright), hf(&dark));
}

#[test]
fn decay_parameter_scales_the_ringing_time() {
    let sr = 48_000.0;
    let short = ring(sr, shape(220.0, 0.0, 0.6, 0.2), 48_000);
    let long = ring(sr, shape(220.0, 0.0, 0.6, 4.0), 48_000);
    let tail_db = |x: &[f32]| db(rms(&x[40_000..]) / rms(&x[..4_800]));
    // Grundmode mit T60 = 4 s liegt nach ca. 0,9 s rund 13 dB unter dem Start, Obertöne noch tiefer.
    assert!(tail_db(&short) < -50.0, "{}", tail_db(&short));
    assert!(tail_db(&long) > -20.0, "{}", tail_db(&long));
    assert!(tail_db(&long) - tail_db(&short) > 30.0);
}

#[test]
fn output_stays_bounded_for_a_unit_impulse_over_the_parameter_grid() {
    for sr in [44_100.0f32, 48_000.0, 96_000.0] {
        for f0 in [20.0f32, 110.0, 880.0, 4_000.0, 12_000.0] {
            for material in [0.0f32, 0.34, 0.67, 1.0] {
                for brightness in [0.0f32, 1.0] {
                    for decay in [0.05f32, 10.0] {
                        let y = ring(sr, shape(f0, material, brightness, decay), sr as usize);
                        assert!(y.iter().all(|v| v.is_finite()));
                        let p = peak(&y);
                        assert!(p < 1.6, "sr {sr} f0 {f0} m {material} b {brightness} d {decay}: {p}");
                    }
                }
            }
        }
    }
}

#[test]
fn reconfiguring_does_not_reset_the_state_so_a_ring_continues_smoothly() {
    let sr = 48_000.0;
    let mut r = Resonator::new(sr);
    r.configure(&shape(220.0, 0.0, 0.6, 2.0));
    let mut prev = r.process(1.0);
    let mut max_step = 0.0f32;
    for i in 1..9_600 {
        if i % 32 == 0 {
            // Control-Rate-Updates mit leicht wanderndem f0, wie die Stimme sie ausführt.
            r.configure(&shape(220.0 + i as f32 * 0.002, 0.0, 0.6, 2.0));
        }
        let y = r.process(0.0);
        if i > 3 {
            max_step = max_step.max((y - prev).abs());
        }
        prev = y;
    }
    assert!(max_step < 0.25, "{max_step}");
}

#[test]
fn non_finite_shape_silences_the_resonator_instead_of_poisoning_it() {
    let mut r = Resonator::new(48_000.0);
    r.configure(&shape(220.0, 0.0, 0.6, 2.0));
    r.process(1.0);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        r.configure(&ResonatorShape { f0_hz: bad, material: 0.0, brightness: 0.5, decay_s: 1.0 });
        assert_eq!(r.active_modes(), 0);
        assert_eq!(r.process(1.0), 0.0);
        r.configure(&ResonatorShape { f0_hz: 220.0, material: bad, brightness: 0.5, decay_s: 1.0 });
        assert_eq!(r.process(1.0), 0.0);
    }
    // Danach wieder normal spielbar, ohne Restzustand.
    r.configure(&shape(220.0, 0.0, 0.6, 2.0));
    let y: Vec<f32> = (0..4_800).map(|i| r.process(if i == 0 { 1.0 } else { 0.0 })).collect();
    assert!(y.iter().all(|v| v.is_finite()) && peak(&y) > 0.5);
}
