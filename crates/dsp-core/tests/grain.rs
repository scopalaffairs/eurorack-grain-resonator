mod common;
use common::*;
use ergr_dsp_core::grain::{GrainPool, SampleView, FADE_S, GRAIN_GAIN, MAX_GRAINS, SAMPLE_LIMIT};
use ergr_dsp_core::params::GrainParams;

const SR: f32 = 48_000.0;

fn sine_sample(freq: f32, len: usize) -> Vec<f32> {
    (0..len).map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / SR).sin()).collect()
}

fn view(data: &[f32]) -> SampleView<'_> {
    SampleView { data, sample_rate: SR, generation: 1 }
}

/// Pool mit festen Parametern (Level 1, kein Jitter) und `n` Ausgabesamples bei gehaltener Note.
fn run(params: GrainParams, data: &[f32], note: u8, n: usize) -> Vec<f32> {
    let mut pool = GrainPool::new(SR, 3);
    pool.set_params(&params);
    let s = view(data);
    (0..n).map(|_| pool.next(&s, note, true)).collect()
}

/// Überlappung 1 (10 Grains/s à 100 ms): die Pegelnormierung ändert den Pegel nicht, und im ersten
/// Block von 4800 Samples klingt genau ein Grain.
fn base() -> GrainParams {
    GrainParams { level: 1.0, jitter: 0.0, density: 10.0, size_ms: 100.0, ..GrainParams::DEFAULT }
}

#[test]
fn without_a_usable_sample_the_output_is_exact_silence() {
    for len in 0..=1 {
        let data = vec![1.0f32; len];
        let y = run(base(), &data, 60, 5_000);
        assert!(y.iter().all(|v| *v == 0.0), "{len} Frames");
    }
    let mut pool = GrainPool::new(SR, 1);
    pool.set_params(&GrainParams { level: 1.0, ..GrainParams::DEFAULT });
    for _ in 0..1_000 {
        assert_eq!(pool.next(&SampleView::EMPTY, 60, true), 0.0);
    }
    assert_eq!(pool.started(), 0);
}

#[test]
fn tiny_samples_never_panic_and_stay_finite() {
    for len in 0..=6usize {
        for position in [0.0f32, 0.5, 1.0] {
            for rate in [-24.0f32, 0.0, 24.0] {
                let data: Vec<f32> = (0..len).map(|i| (i as f32 + 1.0) / 8.0).collect();
                let p = GrainParams { level: 1.0, position, rate_semitones: rate, size_ms: 500.0, density: 100.0, ..GrainParams::DEFAULT };
                let y = run(p, &data, 60, 3_000);
                assert!(y.iter().all(|v| v.is_finite()), "len {len} pos {position} rate {rate}");
            }
        }
    }
}

#[test]
fn the_window_is_zero_at_both_ends_and_peaks_in_the_middle() {
    let data = vec![1.0f32; 48_000];
    let y = run(base(), &data, 60, 4_800); // genau ein Grain: 100 ms bei 48 kHz
    assert_eq!(y[0], 0.0);
    assert!(y[4_799].abs() < 1e-4 * GRAIN_GAIN, "{}", y[4_799]);
    // Konstantes Sample: die Ausgabe ist das Fenster mal der festen Verstärkung.
    assert!(y[2_400] > 0.999 * GRAIN_GAIN, "{}", y[2_400]);
    // Hann-Fenster: Mittelwert 0,5, symmetrisch.
    let mean = y.iter().sum::<f32>() / y.len() as f32;
    assert!((mean / GRAIN_GAIN - 0.5).abs() < 0.01, "{mean}");
    assert!((y[1_000] - y[3_799]).abs() < 1e-3 * GRAIN_GAIN);
    assert!(peak(&y) <= GRAIN_GAIN);
}

#[test]
fn rate_in_semitones_changes_the_playback_speed() {
    let data = sine_sample(1_000.0, 48_000);
    let p = GrainParams { size_ms: 400.0, ..base() };
    let one = run(p, &data, 60, 19_200);
    assert_tone_at(&one, SR as f64, 1_000.0, 9.0);
    let up = run(GrainParams { rate_semitones: 12.0, ..p }, &data, 60, 19_200);
    assert_tone_at(&up, SR as f64, 2_000.0, 9.0);
    let down = run(GrainParams { rate_semitones: -12.0, ..p }, &data, 60, 19_200);
    assert_tone_at(&down, SR as f64, 500.0, 9.0);
}

#[test]
fn key_follow_blends_between_a_fixed_rate_and_the_note() {
    let data = sine_sample(1_000.0, 48_000);
    let p = GrainParams { size_ms: 400.0, root_note: 60, ..base() };
    let tone = |key_follow: f32, note: u8, expected: f64| {
        let y = run(GrainParams { key_follow, ..p }, &data, note, 19_200);
        assert_tone_at(&y, SR as f64, expected, 9.0);
    };
    // Key Follow 0: die Note ändert die Grain-Tonhöhe nicht.
    tone(0.0, 84, 1_000.0);
    // Key Follow 1: Note 72 liegt eine Oktave über Root 60.
    tone(1.0, 72, 2_000.0);
    // Key Follow 0,5: nur ein halber Weg, also sechs Halbtöne.
    tone(0.5, 72, 1_000.0 * 2f64.powf(6.0 / 12.0));
    // Eine Note unter Root senkt die Rate.
    tone(1.0, 48, 500.0);
}

#[test]
fn a_sample_rate_that_differs_from_the_engine_rate_changes_pitch_only() {
    let data = sine_sample(1_000.0, 48_000);
    let mut pool = GrainPool::new(SR, 3);
    pool.set_params(&GrainParams { size_ms: 400.0, ..base() });
    let slow = SampleView { data: &data, sample_rate: 24_000.0, generation: 1 };
    let y: Vec<f32> = (0..19_200).map(|_| pool.next(&slow, 60, true)).collect();
    assert_tone_at(&y, SR as f64, 500.0, 9.0);
    for bad in [0.0f32, -1.0, f32::NAN, f32::INFINITY] {
        let mut pool = GrainPool::new(SR, 3);
        pool.set_params(&base());
        let s = SampleView { data: &data, sample_rate: bad, generation: 1 };
        assert!((0..5_000).all(|_| pool.next(&s, 60, true).is_finite()), "{bad}");
    }
}

#[test]
fn a_grain_is_shortened_at_the_end_of_the_sample_and_fades_out_without_a_jump() {
    let data = vec![1.0f32; 4_800]; // 100 ms
    // Dichte 1: der nächste Grain käme erst nach einer Sekunde, im Messfenster klingt nur dieser eine.
    let p = GrainParams { position: 0.5, size_ms: 500.0, density: 1.0, ..base() };
    let y = run(p, &data, 60, 6_000);
    // Verfügbar sind ca. 2400 Samples ab der Mitte: Der Grain endet mit dem Sample (Fenster = 0), danach Stille.
    assert!(y[2_390..].iter().all(|v| v.abs() < 1e-3), "kein Wrap, kein Nachklang");
    assert!(y[1_000..2_000].iter().any(|v| *v > 0.5), "der gekürzte Grain klingt");
    let max_step = y.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    assert!(max_step < 0.01, "{max_step}");
    // Position 1 liegt auf dem letzten Frame: kein Platz für einen Grain.
    let none = run(GrainParams { position: 1.0, ..base() }, &data, 60, 6_000);
    assert!(none.iter().all(|v| *v == 0.0));
}

#[test]
fn a_full_pool_skips_new_grains_instead_of_overwriting() {
    let data = vec![0.5f32; 48_000];
    let mut pool = GrainPool::new(SR, 9);
    pool.set_params(&GrainParams { level: 1.0, density: 100.0, size_ms: 500.0, jitter: 0.0, ..GrainParams::DEFAULT });
    let s = view(&data);
    let mut max_active = 0;
    let mut all_finite = true;
    for _ in 0..96_000 {
        all_finite &= pool.next(&s, 60, true).is_finite();
        max_active = max_active.max(pool.active_grains());
    }
    assert!(all_finite);
    assert_eq!(max_active, MAX_GRAINS);
}

#[test]
fn density_sets_the_start_rate_and_jitter_keeps_the_average() {
    let data = vec![0.5f32; 48_000];
    let started = |density: f32, jitter: f32| {
        let mut pool = GrainPool::new(SR, 5);
        pool.set_params(&GrainParams { level: 1.0, density, jitter, size_ms: 20.0, ..GrainParams::DEFAULT });
        let s = view(&data);
        for _ in 0..(SR as usize * 10) {
            pool.next(&s, 60, true);
        }
        pool.started() as f32
    };
    // Ohne Jitter ein Grain je 1/Dichte Sekunde; der erste startet sofort.
    assert_eq!(started(10.0, 0.0), 101.0);
    assert!((started(20.0, 1.0) - 200.0).abs() < 20.0, "{}", started(20.0, 1.0));
    assert_ne!(started(20.0, 0.0), started(20.0, 1.0));
}

#[test]
fn no_new_grains_start_without_the_spawn_flag_and_running_ones_finish() {
    let data = vec![0.5f32; 48_000];
    let mut pool = GrainPool::new(SR, 5);
    pool.set_params(&GrainParams { level: 1.0, density: 50.0, size_ms: 100.0, ..GrainParams::DEFAULT });
    let s = view(&data);
    for _ in 0..24_000 {
        pool.next(&s, 60, true);
    }
    let started = pool.started();
    assert!(pool.active_grains() > 0);
    for _ in 0..4_900 {
        pool.next(&s, 60, false);
    }
    assert_eq!(pool.started(), started);
    assert!(pool.is_idle(), "nach der Grain-Dauer ist der Pool leer");
}

#[test]
fn a_new_sample_generation_fades_old_grains_out_without_a_jump() {
    let a = vec![1.0f32; 48_000];
    let b = vec![-1.0f32; 48_000];
    let mut pool = GrainPool::new(SR, 5);
    pool.set_params(&GrainParams { level: 1.0, density: 4.0, size_ms: 500.0, jitter: 0.0, ..GrainParams::DEFAULT });
    let sa = SampleView { data: &a, sample_rate: SR, generation: 1 };
    let sb = SampleView { data: &b, sample_rate: SR, generation: 2 };
    let mut y: Vec<f32> = (0..30_000).map(|_| pool.next(&sa, 60, true)).collect();
    let change = y.len();
    y.extend((0..30_000).map(|_| pool.next(&sb, 60, true)));
    // Ohne Ausblenden springt der Wert beim Wechsel von +1 auf -1 (Schritt ≈ 2).
    let steps: Vec<f32> = y[change - 10..change + 10].windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    assert!(steps.iter().all(|s| *s < 0.01), "{steps:?}");
    // Nach FADE_S sind die alten Grains weg: nur noch das neue Sample (negativ) ist hörbar.
    let after = change + (FADE_S * SR) as usize + 2;
    assert!(y[after..].iter().all(|v| *v <= 1e-6), "alter Grain klingt nach");
    assert!(y[after..].iter().any(|v| *v < -0.1), "neuer Grain muss klingen");
}

#[test]
fn generation_changes_including_a_wrap_around_never_panic() {
    let data = vec![0.5f32; 4_800];
    let mut pool = GrainPool::new(SR, 5);
    pool.set_params(&GrainParams { level: 1.0, density: 100.0, size_ms: 50.0, ..GrainParams::DEFAULT });
    for generation in [u32::MAX - 1, u32::MAX, 0, 1, 1, 7] {
        let s = SampleView { data: &data, sample_rate: SR, generation };
        assert!((0..1_000).all(|_| pool.next(&s, 60, true).is_finite()));
    }
}

#[test]
fn a_shorter_sample_with_the_same_generation_never_panics() {
    // Fehlverhalten des Aufrufers: ein kürzeres Sample übergeben, ohne `generation` zu erhöhen.
    // Laufende Grains lesen dann hinter dem Ende; alle Zugriffe müssen geklammert bleiben.
    let long = vec![0.5f32; 48_000];
    let mut pool = GrainPool::new(SR, 5);
    pool.set_params(&GrainParams { level: 1.0, density: 100.0, size_ms: 500.0, position: 0.9, jitter: 0.0, ..GrainParams::DEFAULT });
    let long_view = SampleView { data: &long, sample_rate: SR, generation: 1 };
    for _ in 0..20_000 {
        pool.next(&long_view, 60, true);
    }
    assert!(pool.active_grains() > 0, "Voraussetzung: es laufen Grains");
    for len in [3usize, 100, 1, 0] {
        let short = vec![0.5f32; len];
        let short_view = SampleView { data: &short, sample_rate: SR, generation: 1 };
        assert!((0..5_000).all(|_| pool.next(&short_view, 60, true).is_finite()), "len {len}");
    }
}

#[test]
fn the_same_seed_reproduces_the_same_grains_and_reseed_restarts_the_sequence() {
    let data = sine_sample(700.0, 48_000);
    let p = GrainParams { level: 1.0, density: 30.0, jitter: 1.0, size_ms: 40.0, position: 0.3, ..GrainParams::DEFAULT };
    let make = |seed| {
        let mut pool = GrainPool::new(SR, seed);
        pool.set_params(&p);
        let s = view(&data);
        let y: Vec<f32> = (0..20_000).map(|_| pool.next(&s, 60, true)).collect();
        (pool, y)
    };
    let (mut pool, first) = make(4);
    assert_eq!(first, make(4).1);
    assert_ne!(first, make(5).1);
    pool.clear();
    pool.reseed();
    let s = view(&data);
    let again: Vec<f32> = (0..20_000).map(|_| pool.next(&s, 60, true)).collect();
    assert_eq!(first, again);
}

#[test]
fn parameter_extremes_stay_finite_and_bounded() {
    let noise: Vec<f32> = (0..24_000).map(|i| ((i * 7919) % 2001) as f32 / 1000.0 - 1.0).collect();
    for size_ms in [5.0f32, 500.0] {
        for density in [1.0f32, 100.0] {
            for rate in [-24.0f32, 24.0] {
                for key_follow in [0.0f32, 1.0] {
                    for (note, root) in [(0u8, 127u8), (127, 0)] {
                        let p = GrainParams { level: 1.0, size_ms, density, jitter: 1.0, rate_semitones: rate, key_follow, root_note: root, position: 0.7 };
                        let y = run(p, &noise, note, 12_000);
                        assert!(y.iter().all(|v| v.is_finite() && v.abs() <= MAX_GRAINS as f32), "{p:?} note {note}");
                    }
                }
            }
        }
    }
}

#[test]
fn huge_sample_values_are_limited_before_they_reach_the_output() {
    let data = vec![1e30f32; 48_000];
    let y = run(base(), &data, 60, 9_600);
    assert!(y.iter().all(|v| v.is_finite()));
    // Begrenzung auf SAMPLE_LIMIT, dazu Fenster, Verstärkung und Normierung (höchstens 4,5-fach).
    assert!(peak(&y) <= SAMPLE_LIMIT * GRAIN_GAIN * 4.5, "{}", peak(&y));
}
