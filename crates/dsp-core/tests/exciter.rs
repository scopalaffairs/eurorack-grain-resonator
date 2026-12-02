mod common;
use common::*;
use ergr_dsp_core::exciter::Exciter;
use ergr_dsp_core::params::ExciteParams;

fn run(e: &mut Exciter, n: usize) -> Vec<f32> {
    (0..n).map(|_| e.next()).collect()
}

#[test]
fn silent_until_triggered() {
    let mut e = Exciter::new(48_000.0, 1);
    assert!(e.is_idle());
    assert!(run(&mut e, 1_000).iter().all(|v| *v == 0.0));
}

#[test]
fn impulse_is_emitted_exactly_once_scaled_by_velocity() {
    let mut e = Exciter::new(48_000.0, 1);
    e.set_params(&ExciteParams { impulse: 0.8, noise: 0.0, ..Default::default() });
    e.trigger(0.5);
    let y = run(&mut e, 100);
    assert!((y[0] - 0.4).abs() < 1e-6);
    assert!(y[1..].iter().all(|v| *v == 0.0));
}

#[test]
fn noise_burst_decays_with_the_configured_time_constant() {
    let sr = 48_000.0;
    let mut e = Exciter::new(sr, 3);
    e.set_params(&ExciteParams { impulse: 0.0, noise: 1.0, noise_decay_ms: 10.0, noise_sustain: 0.0 });
    e.trigger(1.0);
    let y = run(&mut e, 4_800);
    let early = rms(&y[0..48]);
    let after_four_tau = rms(&y[1_920..1_968]); // 40 ms = 4 Zeitkonstanten
    assert!(early > 0.3, "{early}");
    // exp(-4) = -35 dB, mit Rauschstreuung
    assert!((db(after_four_tau / early) + 35.0).abs() < 6.0, "{}", db(after_four_tau / early));
}

#[test]
fn sustain_level_holds_while_the_gate_is_open_and_fades_after_release() {
    let sr = 48_000.0;
    let mut e = Exciter::new(sr, 5);
    e.set_params(&ExciteParams { impulse: 0.0, noise: 1.0, noise_decay_ms: 5.0, noise_sustain: 0.5 });
    e.trigger(1.0);
    let held = run(&mut e, 9_600);
    let held_rms = rms(&held[9_000..]);
    // Gleichverteiltes Rauschen in [-1,1) hat RMS 0,577; mit Sustain 0,5 etwa 0,29.
    assert!((held_rms - 0.29).abs() < 0.04, "{held_rms}");
    e.release();
    let after = run(&mut e, 9_600);
    assert!(rms(&after[9_000..]) < 1e-3);
    assert!(run(&mut e, 48_000).iter().all(|v| v.is_finite()));
    assert!(e.is_idle());
}

#[test]
fn same_seed_gives_identical_noise_and_different_seed_differs() {
    let make = |seed| {
        let mut e = Exciter::new(48_000.0, seed);
        e.set_params(&ExciteParams { impulse: 0.0, noise: 1.0, noise_decay_ms: 50.0, noise_sustain: 0.2 });
        e.trigger(1.0);
        run(&mut e, 512)
    };
    assert_eq!(make(9), make(9));
    assert_ne!(make(9), make(10));
}

#[test]
fn retrigger_restarts_the_envelope_without_blowing_up() {
    let mut e = Exciter::new(48_000.0, 2);
    e.set_params(&ExciteParams { impulse: 1.0, noise: 1.0, noise_decay_ms: 20.0, noise_sustain: 0.0 });
    for _ in 0..50 {
        e.trigger(1.0);
        let y = run(&mut e, 37);
        assert!(peak(&y) <= 2.0 && y.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn noise_scale_affects_only_the_noise_not_the_impulse() {
    let mut e = Exciter::new(48_000.0, 4);
    e.set_params(&ExciteParams { impulse: 0.5, noise: 1.0, noise_decay_ms: 100.0, noise_sustain: 1.0 });
    e.set_noise_scale(0.0);
    e.trigger(1.0);
    let y = run(&mut e, 256);
    assert!((y[0] - 0.5).abs() < 1e-6, "Impuls unverändert: {}", y[0]);
    assert!(y[1..].iter().all(|v| *v == 0.0), "Rauschen stumm bei Skala 0");

    let loud = |scale: f32| {
        let mut e = Exciter::new(48_000.0, 4);
        e.set_params(&ExciteParams { impulse: 0.0, noise: 1.0, noise_decay_ms: 100.0, noise_sustain: 1.0 });
        e.set_noise_scale(scale);
        e.trigger(1.0);
        rms(&run(&mut e, 4_800))
    };
    assert!((loud(0.5) / loud(1.0) - 0.5).abs() < 1e-3);
    // Ungültige Skalen werden unschädlich: NaN -> 1, übergroß -> 1, negativ -> 0.
    assert_eq!(loud(f32::NAN), loud(1.0));
    assert_eq!(loud(50.0), loud(1.0));
    assert_eq!(loud(-1.0), 0.0);
}
