mod common;
use common::*;
use ergr_dsp_core::grain::MAX_GRAINS;
use ergr_dsp_core::memory::{MemoryBuffer, MemoryGrains};
use ergr_dsp_core::params::{GrainParams, MemoryParams};

const SR: f32 = 48_000.0;

fn sine(freq: f32, i: usize) -> f32 {
    0.5 * (2.0 * std::f32::consts::PI * freq * i as f32 / SR).sin()
}

/// Ring mit einer Sekunde Sinus; `note` ist die Aufnahmenote.
fn ring_with_sine(freq: f32, note: u8) -> MemoryBuffer {
    let mut m = MemoryBuffer::new(SR);
    for i in 0..SR as usize {
        m.write_raw(sine(freq, i), note);
    }
    m
}

/// Gleichmäßige Grains ohne Jitter: 20 pro Sekunde à 60 ms. Die Grain-Position steht auf einem Wert, der nicht 0 ist:
/// Für das Gedächtnis zählt nur `MemoryParams::time_s` (docs/design.md, 22.1), und jeder Test hier zeigt das mit.
fn steady(rate_semitones: f32) -> GrainParams {
    GrainParams { level: 1.0, position: 0.77, size_ms: 60.0, density: 20.0, jitter: 0.0, rate_semitones, ..GrainParams::DEFAULT }
}

/// Kürzester Rückblick (Zeit 0 = kleinster erlaubter Abstand).
fn order(order: f32) -> MemoryParams {
    mem(order, 0.0)
}

fn mem(order: f32, time_s: f32) -> MemoryParams {
    MemoryParams { amount: 1.0, order, freeze: false, time_s }
}

/// Gefrorener Ring (es wird nicht geschrieben): `n` Ausgabesamples bei gehaltener Note.
fn run_frozen(ring: &MemoryBuffer, p: &GrainParams, m: &MemoryParams, note: u8, n: usize) -> Vec<f32> {
    let mut g = MemoryGrains::new(SR, 3);
    g.set_params(p, m);
    (0..n).map(|_| g.next(ring, note, true, false)).collect()
}

#[test]
fn an_empty_ring_gives_silence_while_grains_keep_starting() {
    let ring = MemoryBuffer::new(SR);
    let mut g = MemoryGrains::new(SR, 3);
    g.set_params(&steady(0.0), &order(0.5));
    let out: Vec<f32> = (0..24_000).map(|_| g.next(&ring, 60, true, false)).collect();
    assert!(out.iter().all(|v| *v == 0.0));
    assert!(g.started() >= 8, "{}", g.started());
}

#[test]
fn grains_replay_the_recorded_tone() {
    let ring = ring_with_sine(440.0, 69);
    let out = run_frozen(&ring, &steady(0.0), &order(0.0), 69, 24_000);
    assert!(peak(&out[4_800..]) > 0.05, "{}", peak(&out));
    assert_tone_at(&out[4_800..], SR as f64, 440.0, 20.0);
}

#[test]
fn the_free_rate_transposes_the_replay() {
    let ring = ring_with_sine(440.0, 69);
    let out = run_frozen(&ring, &steady(12.0), &order(0.0), 69, 24_000);
    assert_tone_at(&out[4_800..], SR as f64, 880.0, 20.0);
}

#[test]
fn order_retunes_the_replay_to_the_played_note_in_semitones() {
    let ring = ring_with_sine(440.0, 69); // aufgenommen auf A4
    let p = steady(0.0);
    // Gespielt wird A5 (+12): Order 0 lässt den Ton, Order 1 stimmt ihn um, Order 0,5 liegt dazwischen.
    let at = |o: f32| run_frozen(&ring, &p, &order(o), 81, 24_000);
    assert_tone_at(&at(0.0)[4_800..], SR as f64, 440.0, 20.0);
    assert_tone_at(&at(1.0)[4_800..], SR as f64, 880.0, 20.0);
    assert_tone_at(&at(0.5)[4_800..], SR as f64, 440.0 * 2f64.powf(6.0 / 12.0), 20.0);
}

#[test]
fn the_note_recorded_where_the_grain_starts_decides_the_retuning() {
    // Älterer Teil (Abstand 24 000 bis 48 000): 261,63 Hz auf Note 60. Neuerer Teil: 523,25 Hz auf Note 72.
    let mut ring = MemoryBuffer::new(SR);
    for i in 0..24_000 {
        ring.write_raw(sine(261.63, i), 60);
    }
    for i in 0..24_000 {
        ring.write_raw(sine(523.25, i), 72);
    }
    // Zeit 0,75 s liegt im älteren Teil; gespielt wird Note 72, Order 1: +12 Halbtöne auf 261,63 Hz.
    let out = run_frozen(&ring, &steady(0.0), &mem(1.0, 0.75), 72, 24_000);
    assert_tone_at(&out[4_800..], SR as f64, 523.25, 20.0);
    // Dieselbe Stelle, gespielt wird Note 60: Retuning 0, der alte Ton bleibt bei 261,63 Hz.
    let out = run_frozen(&ring, &steady(0.0), &mem(1.0, 0.75), 60, 24_000);
    assert_tone_at(&out[4_800..], SR as f64, 261.63, 20.0);
}

#[test]
fn the_read_head_never_leaves_the_allowed_range() {
    // `MemoryGrains::next` prüft den Abstand mit `debug_assert!`; die Tests laufen mit Debug-Prüfungen.
    for writing in [false, true] {
        for rate in [-24.0f32, -7.0, 0.0, 7.0, 24.0] {
            for ord in [0.0f32, 1.0] {
                for size in [5.0f32, 60.0, 500.0] {
                    for time_s in [0.0f32, 1.0, 2.0] {
                        let mut ring = MemoryBuffer::new(SR);
                        let mut g = MemoryGrains::new(SR, 9);
                        let p = GrainParams { level: 1.0, size_ms: size, density: 100.0, jitter: 1.0, rate_semitones: rate, ..GrainParams::DEFAULT };
                        g.set_params(&p, &MemoryParams { amount: 1.0, order: ord, freeze: !writing, time_s });
                        // Vorher Material mit wechselnden Noten (große Halbtonunterschiede) aufnehmen.
                        for i in 0..70_000 {
                            ring.write_raw(sine(300.0, i), ((i / 700) % 128) as u8);
                        }
                        let mut out = Vec::with_capacity(48_000);
                        for i in 0..48_000 {
                            if writing {
                                ring.write_raw(sine(300.0, i), ((i / 500) % 128) as u8);
                            }
                            out.push(g.next(&ring, ((i / 3_000) % 128) as u8, true, writing));
                        }
                        assert!(out.iter().all(|v| v.is_finite()), "writing {writing} rate {rate} order {ord} size {size} time {time_s}");
                    }
                }
            }
        }
    }
}

#[test]
fn toggling_freeze_while_grains_run_stays_continuous() {
    let mut ring = MemoryBuffer::new(SR);
    for i in 0..SR as usize {
        ring.write_raw(sine(100.0, i), 60);
    }
    let mut g = MemoryGrains::new(SR, 5);
    let p = GrainParams { level: 1.0, size_ms: 500.0, density: 20.0, jitter: 0.0, rate_semitones: 7.0, ..GrainParams::DEFAULT };
    g.set_params(&p, &mem(0.0, 0.2));
    let mut out = Vec::new();
    let mut t = 0usize;
    for i in 0..96_000 {
        let writing = (i / 1_333) % 2 == 0;
        if writing {
            ring.write_raw(sine(100.0, SR as usize + t), 60);
            t += 1;
        }
        out.push(g.next(&ring, 60, true, writing));
    }
    let max_step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    assert!(out.iter().all(|v| v.is_finite()));
    assert!(peak(&out) > 0.05, "es klingt: {}", peak(&out));
    assert!(max_step < 0.05, "Sprung im Ausgang: {max_step}");
}

#[test]
fn new_grains_start_only_while_spawn_is_true_and_running_ones_finish() {
    let ring = ring_with_sine(440.0, 69);
    let mut g = MemoryGrains::new(SR, 3);
    g.set_params(&steady(0.0), &order(0.5));
    for _ in 0..4_800 {
        g.next(&ring, 69, false, false);
    }
    assert_eq!((g.started(), g.active_grains()), (0, 0));
    for _ in 0..24_000 {
        g.next(&ring, 69, true, false);
    }
    let started = g.started();
    assert!(started > 0 && g.active_grains() > 0);
    for _ in 0..48_000 {
        g.next(&ring, 69, false, false);
    }
    assert_eq!(g.started(), started, "ohne spawn startet nichts");
    assert!(g.is_idle(), "laufende Grains klingen zu Ende");
}

#[test]
fn the_pool_never_exceeds_its_size_even_at_maximum_density() {
    let ring = ring_with_sine(440.0, 69);
    let mut g = MemoryGrains::new(SR, 3);
    let p = GrainParams { level: 1.0, size_ms: 500.0, density: 100.0, jitter: 0.0, ..GrainParams::DEFAULT };
    g.set_params(&p, &order(0.0));
    for _ in 0..48_000 {
        g.next(&ring, 69, true, false);
        assert!(g.active_grains() <= MAX_GRAINS);
    }
    assert_eq!(g.active_grains(), MAX_GRAINS);
}

#[test]
fn the_same_seed_gives_the_same_output_and_reseed_restarts_the_stream() {
    let ring = ring_with_sine(440.0, 69);
    let p = GrainParams { level: 1.0, jitter: 0.8, ..GrainParams::DEFAULT };
    let mk = || {
        let mut g = MemoryGrains::new(SR, 11);
        g.set_params(&p, &order(0.3));
        g
    };
    let (mut a, mut b) = (mk(), mk());
    let ya: Vec<f32> = (0..20_000).map(|_| a.next(&ring, 64, true, false)).collect();
    let yb: Vec<f32> = (0..20_000).map(|_| b.next(&ring, 64, true, false)).collect();
    assert_eq!(ya, yb);
    a.clear();
    a.reseed();
    let yc: Vec<f32> = (0..20_000).map(|_| a.next(&ring, 64, true, false)).collect();
    assert_eq!(ya, yc, "nach clear und reseed wie neu");
}

#[test]
fn clear_ends_all_grains_at_once() {
    let ring = ring_with_sine(440.0, 69);
    let mut g = MemoryGrains::new(SR, 3);
    g.set_params(&steady(0.0), &order(0.5));
    for _ in 0..10_000 {
        g.next(&ring, 69, true, false);
    }
    assert!(!g.is_idle());
    g.clear();
    assert!(g.is_idle());
    assert_eq!(g.next(&ring, 69, false, false), 0.0);
}

#[test]
fn the_level_does_not_depend_much_on_density_and_size() {
    let ring = ring_with_sine(440.0, 69);
    let level = |density: f32, size_ms: f32| {
        let p = GrainParams { level: 1.0, position: 0.0, size_ms, density, jitter: 0.3, ..GrainParams::DEFAULT };
        rms(&run_frozen(&ring, &p, &order(0.0), 69, 96_000)[9_600..])
    };
    let reference = level(20.0, 60.0);
    for (density, size) in [(80.0, 20.0), (5.0, 200.0), (50.0, 100.0)] {
        let d = db(level(density, size) / reference);
        assert!(d.abs() < 4.0, "Dichte {density}, Größe {size}: {d} dB");
    }
}

#[test]
fn invalid_parameters_are_sanitized_and_the_output_stays_finite() {
    let ring = ring_with_sine(440.0, 69);
    let bad = GrainParams { level: f32::NAN, position: f32::INFINITY, size_ms: f32::NAN, density: -5.0, jitter: f32::NAN, rate_semitones: f32::NEG_INFINITY, key_follow: 9.0, root_note: 255 };
    let worst = MemoryParams { amount: f32::NAN, order: f32::NAN, freeze: false, time_s: f32::NAN };
    let out = run_frozen(&ring, &bad, &worst, 255, 20_000);
    assert!(out.iter().all(|v| v.is_finite()));
}

#[test]
fn a_grain_that_would_cross_the_write_pointer_after_a_freeze_fades_out_in_two_milliseconds() {
    let mut ring = MemoryBuffer::new(SR);
    let mut g = MemoryGrains::new(SR, 3);
    // Ein Grain pro Sekunde, 5 ms, Rate 0, Position 0: Abstand knapp über dem Mindestabstand.
    let p = GrainParams { level: 1.0, position: 0.0, size_ms: 5.0, density: 1.0, jitter: 0.0, ..GrainParams::DEFAULT };
    g.set_params(&p, &order(0.0));
    for _ in 0..4_800 {
        ring.write_raw(0.5, 60);
    }
    // 100 Samples beim Schreiben (Abstand bleibt), dann Freeze: der Abstand schrumpft und unterschritte den Mindestabstand.
    for _ in 0..100 {
        ring.write_raw(0.5, 60);
        g.next(&ring, 60, true, true);
    }
    assert_eq!(g.active_grains(), 1);
    let after: Vec<f32> = (0..300).map(|_| g.next(&ring, 60, false, false)).collect();
    assert!(after[0] > 0.1, "der Grain hält seinen Wert: {}", after[0]);
    assert!(after[10..].windows(2).all(|w| w[1] <= w[0] + 1e-6), "monoton ausblenden");
    assert!(after[150..].iter().all(|v| *v == 0.0), "nach etwa 2 ms ist Stille");
    assert!(g.is_idle());
}

#[test]
fn the_retuning_is_limited_to_four_octaves() {
    // Aufgenommen auf Note 0 mit 100 Hz, gespielt Note 127, Order 1: ungedeckelt wäre die Rate 2^(127/12).
    let ring = ring_with_sine(100.0, 0);
    let out = run_frozen(&ring, &steady(0.0), &order(1.0), 127, 24_000);
    assert_tone_at(&out[4_800..], SR as f64, 1_600.0, 30.0); // 100 Hz · 2^4
}

#[test]
fn an_unwritten_part_of_the_ring_is_never_retuned_by_order() {
    // Eine halbe Sekunde Sinus auf Note 72; Zeit 1,2 s liegt weit dahinter im nie beschriebenen Teil.
    // Gespielt wird dieselbe Note: Order darf nichts verändern, und dort ist nur Stille zu hören.
    let mut ring = MemoryBuffer::new(SR);
    for i in 0..24_000 {
        ring.write_raw(sine(440.0, i), 72);
    }
    let at = |o: f32| run_frozen(&ring, &steady(0.0), &mem(o, 1.2), 72, 24_000);
    let reference = at(0.0);
    assert_eq!(peak(&reference), 0.0, "nichts beschrieben, nichts zu hören");
    for o in [0.5f32, 1.0] {
        assert!(at(o) == reference, "Order {o} darf in unbeschriebenem Bereich nichts ändern");
    }
}

#[test]
fn the_look_back_time_sets_the_replay_distance_and_the_grain_position_does_not() {
    // Ring mit einer Sekunde: zuerst 0,2 s Sinus, danach 0,8 s Stille (Rückmeldung des Nutzers, 6. November 2026:
    // Die Rückblickzeit hing am Grain-Regler „Position“ und lag bei 0,77 s im leeren Teil).
    let mut ring = MemoryBuffer::new(SR);
    for i in 0..9_600 {
        ring.write_raw(sine(440.0, i), 69);
    }
    for _ in 0..38_400 {
        ring.write_raw(0.0, 69);
    }
    // Zeit 0,9 s trifft den Sinus, Zeit 0,3 s die Stille.
    let far = run_frozen(&ring, &steady(0.0), &mem(0.0, 0.9), 69, 6_000);
    assert!(peak(&far) > 0.05, "Zeit 0,9 s: {}", peak(&far));
    let near = run_frozen(&ring, &steady(0.0), &mem(0.0, 0.3), 69, 6_000);
    assert_eq!(peak(&near), 0.0, "Zeit 0,3 s liegt in der Stille");
    // Die Grain-Position ändert nichts.
    for position in [0.0f32, 0.3, 1.0] {
        let p = GrainParams { position, ..steady(0.0) };
        assert_eq!(run_frozen(&ring, &p, &mem(0.0, 0.9), 69, 6_000), far, "Position {position}");
    }
}

#[test]
fn the_jitter_spreads_the_look_back_time_by_at_most_twenty_percent() {
    // Gefrorener Ring mit einer Stufe: älter als 0,5 s Gleichanteil 1, neuer als 0,5 s Stille.
    let mut ring = MemoryBuffer::new(SR);
    for _ in 0..48_000 - 24_000 {
        ring.write_raw(1.0, 60);
    }
    for _ in 0..24_000 {
        ring.write_raw(0.0, 60);
    }
    let p = GrainParams { jitter: 1.0, size_ms: 20.0, ..steady(0.0) };
    // Zeit 0,4 s streut höchstens bis 0,48 s und bleibt in der Stille; Zeit 0,7 s streut höchstens bis 0,56 s herunter
    // und trifft immer den Gleichanteil.
    let silent = run_frozen(&ring, &p, &mem(0.0, 0.4), 60, 48_000);
    assert_eq!(peak(&silent), 0.0);
    let loud = run_frozen(&ring, &p, &mem(0.0, 0.7), 60, 48_000);
    assert!(peak(&loud) > 0.1, "{}", peak(&loud));
}
