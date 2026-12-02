mod common;
use common::*;
use ergr_dsp_core::oscillator::Oscillator;
use ergr_dsp_core::params::{OscParams, Wave};

const SR: f32 = 48_000.0;

fn run(wave: Wave, hz: f32, n: usize) -> Vec<f32> {
    let mut o = Oscillator::new(SR);
    o.set_params(&OscParams { wave, level: 1.0, tune_semitones: 0.0 });
    o.set_frequency(hz);
    o.note_on(1.0);
    (0..n).map(|_| o.next()).collect()
}

#[test]
fn every_wave_sounds_at_its_frequency_within_one_cent() {
    for wave in [Wave::Sine, Wave::Triangle, Wave::Saw, Wave::Pulse] {
        let y = run(wave, 440.0, 48_000);
        let est = estimate_freq(&y[4_800..], SR as f64, 440.0);
        assert!(cents_between(est, 440.0).abs() < 1.0, "{wave:?}: {est}");
    }
}

#[test]
fn the_sine_and_the_triangle_start_at_zero() {
    for wave in [Wave::Sine, Wave::Triangle] {
        assert_eq!(run(wave, 440.0, 1)[0], 0.0, "{wave:?}");
    }
}

/// Naive Säge in doppelter Genauigkeit der Phase, als Vergleich für die Aliasspitze.
fn naive_saw(hz: f64, n: usize) -> Vec<f32> {
    (0..n).map(|i| (2.0 * (i as f64 * hz / SR as f64).fract() - 1.0) as f32).collect()
}

#[test]
fn the_saw_aliases_at_least_12_db_less_than_a_naive_saw_at_1_khz() {
    // 1000 Hz: die 25. Oberwelle (25 000 Hz) spiegelt sich auf 23 000 Hz. Gemessen: PolyBLEP -47,2 dB,
    // naiv -23,7 dB gegen die Grundwelle. Bei 3951 Hz sind es nur 10,6 dB Unterschied und bei 440 Hz
    // 8 dB: Zweipunkt-PolyBLEP dämpft die Spitze direkt unter Nyquist nur mäßig (docs/design.md, 18.8).
    let (hz, alias_hz) = (1_000.0f64, 48_000.0 - 25.0 * 1_000.0);
    let y = run(Wave::Saw, hz as f32, 48_000);
    let naive = naive_saw(hz, 43_200);
    let ours = db((dft_mag(&y[4_800..], alias_hz, SR as f64) / dft_mag(&y[4_800..], hz, SR as f64)) as f32);
    let theirs = db((dft_mag(&naive, alias_hz, SR as f64) / dft_mag(&naive, hz, SR as f64)) as f32);
    assert!(ours < theirs - 12.0, "PolyBLEP {ours} dB, naiv {theirs} dB");
}

#[test]
fn the_release_ends_in_exact_zeros_and_the_oscillator_reports_idle() {
    let mut o = Oscillator::new(SR);
    o.set_params(&OscParams { wave: Wave::Saw, level: 1.0, tune_semitones: 0.0 });
    o.set_release(0.05);
    o.set_frequency(220.0);
    o.note_on(1.0);
    for _ in 0..4_800 {
        o.next();
    }
    assert!(!o.is_idle());
    o.note_off();
    let tail: Vec<f32> = (0..9_600).map(|_| o.next()).collect(); // 0,2 s bei 0,05 s Ausklingzeit
    assert!(o.is_idle());
    assert!(tail[tail.len() - 100..].iter().all(|v| *v == 0.0));
}

#[test]
fn non_finite_and_extreme_frequencies_stay_finite() {
    let mut o = Oscillator::new(SR);
    o.note_on(1.0);
    for hz in [f32::NAN, f32::INFINITY, -50.0, 1e9] {
        o.set_frequency(hz);
        for wave in [Wave::Sine, Wave::Triangle, Wave::Saw, Wave::Pulse] {
            o.set_params(&OscParams { wave, level: 1.0, tune_semitones: 0.0 });
            assert!((0..512).all(|_| o.next().is_finite()), "{hz} {wave:?}");
        }
    }
}
