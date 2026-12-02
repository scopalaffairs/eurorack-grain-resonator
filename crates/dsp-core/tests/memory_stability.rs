//! Stabilität der Rückführung (docs/design.md, Abschnitt 17.4). Die Grenzen stammen aus Messungen
//! (Kalibrierung `MEMORY_GAIN`, `RING_CEILING`, `LEVELER_THRESHOLD`) und gelten für diesen Build.
mod common;
use common::*;
use ergr_dsp_core::engine::Engine;
use ergr_dsp_core::params::{ExciteParams, GrainParams, MemoryParams, VoiceParams};

const SR: f32 = 48_000.0;

#[derive(Clone, Copy, Debug)]
struct Case {
    decay: f32,
    material: f32,
    order: f32,
    density: f32,
    size: f32,
    position: f32,
    rate: f32,
    impulse: f32,
    note: u8,
}

/// Reproduzierbar gestreute Parameter über die ganzen Bereiche (Decay und Größe exponentiell).
fn cases(n: usize, seed: u32, rate_zero_only: bool) -> Vec<Case> {
    let mut x = seed;
    let mut r = move || {
        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (x >> 8) as f32 / 16_777_216.0
    };
    (0..n)
        .map(|_| Case {
            decay: 0.05 * 200f32.powf(r()),
            material: r(),
            order: r(),
            density: 100f32.powf(r()),
            size: 5.0 * 100f32.powf(r()),
            position: r(),
            rate: if rate_zero_only || r() < 0.5 { 0.0 } else { (r() * 2.0 - 1.0) * 24.0 },
            impulse: r().max(0.2),
            note: 36 + (r() * 60.0) as u8,
        })
        .collect()
}

fn params(c: Case, amount: f32) -> VoiceParams {
    VoiceParams {
        material: c.material,
        brightness: 0.5,
        decay_s: c.decay,
        release_s: 0.3,
        level: 0.5,
        excite: ExciteParams { impulse: c.impulse, noise: 0.0, noise_decay_ms: 5.0, noise_sustain: 0.0 },
        grains: GrainParams { level: 0.0, position: c.position, size_ms: c.size, density: c.density, jitter: 0.5, rate_semitones: c.rate, ..GrainParams::DEFAULT },
        // Rückblick: die frühere Grain-Position der Fälle mal 2 s (Ringlänge).
        memory: MemoryParams { amount, order: c.order, freeze: false, time_s: c.position * 2.0 },
        ..VoiceParams::default()
    }
}

/// Eine gehaltene Note mit einem einzigen Anschlag (Impuls), `secs` Sekunden lang.
fn hold(c: Case, amount: f32, secs: usize) -> Vec<f32> {
    let mut e = Engine::new(SR, 7);
    e.set_params(&params(c, amount));
    render(&mut e, &[note_on(0, c.note, 1.0)], secs * 48_000, 256)
}

fn mean(x: &[f32]) -> f32 {
    x.iter().map(|v| *v as f64).sum::<f64>() as f32 / x.len() as f32
}

#[test]
fn at_full_memory_a_held_note_stays_bounded_below_the_limiter_and_free_of_dc() {
    for c in cases(12, 12345, false) {
        let y = hold(c, 1.0, 8);
        let tail = &y[5 * 48_000..];
        assert!(y.iter().all(|v| v.is_finite()), "{c:?}");
        assert!(peak(&y) < 0.9, "Spitze {} bei {c:?}", peak(&y));
        assert!(rms(tail) < 0.35, "RMS {} bei {c:?}", rms(tail));
        assert!(mean(tail).abs() < 0.01, "Gleichanteil {} bei {c:?}", mean(tail));
    }
}

#[test]
fn at_small_memory_the_feedback_never_runs_away() {
    for c in cases(12, 777, false) {
        let y = hold(c, 0.1, 8);
        assert!(peak(&y) < 0.9, "{c:?}");
        // Bei 0,1 liegt die Rückführung unter der Selbsterregung: der Nachklang bleibt weit unter einer Note.
        assert!(rms(&y[7 * 48_000..]) < 0.05, "RMS {} bei {c:?}", rms(&y[7 * 48_000..]));
    }
}

#[test]
fn a_very_long_hold_neither_grows_nor_fades_out_in_the_self_sustaining_regime() {
    // Fall aus der Kalibrierung mit der höchsten Spitze (kurze Grains, dünne Dichte, Order 0,6).
    let c = Case { decay: 0.75, material: 0.69, order: 0.58, density: 3.8, size: 25.0, position: 0.83, rate: 0.0, impulse: 0.73, note: 60 };
    let y = hold(c, 1.0, 60);
    assert!(y.iter().all(|v| v.is_finite()));
    assert!(peak(&y) < 0.9, "Spitze {}", peak(&y));
    let (a, b) = (rms(&y[40 * 48_000..50 * 48_000]), rms(&y[50 * 48_000..]));
    assert!(a > 0.01, "die Textur hält sich: {a}");
    assert!(db(b / a).abs() < 3.0, "Pegel driftet: {} dB", db(b / a));
}

#[test]
fn a_transposed_feedback_does_not_sustain_it_only_adds_texture() {
    for rate in [-12.0f32, 7.0, 24.0] {
        let c = Case { decay: 1.5, material: 0.3, order: 0.0, density: 20.0, size: 60.0, position: 0.05, rate, impulse: 1.0, note: 60 };
        let y = hold(c, 1.0, 8);
        assert!(rms(&y[7 * 48_000..]) < 0.01, "Rate {rate}: {}", rms(&y[7 * 48_000..]));
    }
}

#[test]
fn a_single_attack_turns_into_a_sustained_texture_at_full_memory() {
    // Ein Impuls, gleiche Parameter mit und ohne Gedächtnis: ohne verklingt der Ton (Decay 1 s),
    // mit Gedächtnis hält er sich (Textur aus dem eigenen Nachklang).
    let c = Case { decay: 1.0, material: 0.3, order: 0.0, density: 20.0, size: 60.0, position: 0.05, rate: 0.0, impulse: 1.0, note: 60 };
    let without = hold(c, 0.0, 8);
    let with = hold(c, 1.0, 8);
    let (late_without, late_with) = (rms(&without[6 * 48_000..]), rms(&with[6 * 48_000..]));
    assert!(late_without < 1e-3, "{late_without}");
    assert!(late_with > 0.05, "{late_with}");
    assert!(db(late_with / late_without.max(1e-9)) > 30.0);
}

#[test]
fn the_voice_ends_after_the_release_even_from_a_self_sustaining_texture() {
    let c = Case { decay: 3.0, material: 0.3, order: 0.5, density: 20.0, size: 60.0, position: 0.05, rate: 0.0, impulse: 1.0, note: 60 };
    let mut e = Engine::new(SR, 7);
    e.set_params(&params(c, 1.0));
    let events = [note_on(0, 60, 1.0), note_off(5 * 48_000, 60)];
    let y = render(&mut e, &events, 5 * 48_000, 256);
    assert!(rms(&y[4 * 48_000..]) > 0.05, "die Textur trägt sich bis zum Loslassen");
    render(&mut e, &[note_off(0, 60)], 48_000 * 5, 256);
    assert!(e.is_silent(), "nach dem Loslassen muss die Stimme enden");
}
