mod common;
use common::*;
use ergr_dsp_core::memory::{Leveler, MemoryBuffer, LEVELER_THRESHOLD, MIN_DELAY, NOTE_UNKNOWN, RING_CEILING};

const SR: f32 = 48_000.0;

#[test]
fn a_new_buffer_holds_two_seconds_and_reads_silence() {
    let m = MemoryBuffer::new(SR);
    assert_eq!(m.len(), 96_000);
    assert_eq!(m.max_delay(), (96_000 - MIN_DELAY) as f64);
    assert_eq!(m.read(MIN_DELAY as f64), 0.0);
    assert_eq!(m.read(m.max_delay()), 0.0);
    assert_eq!(m.note_at(MIN_DELAY as f64), NOTE_UNKNOWN, "nie beschriebene Stellen haben keine Aufnahmenote");
    assert_eq!(MemoryBuffer::new(96_000.0).len(), 192_000, "zwei Sekunden bei jeder Rate");
    assert_eq!(MemoryBuffer::new(f32::NAN).len(), 96_000, "ungültige Rate: Standardrate");
}

#[test]
fn a_sample_is_read_back_at_its_delay_and_fractions_interpolate() {
    let mut m = MemoryBuffer::new(SR);
    for i in 0..1_000 {
        m.write_raw(i as f32 * 0.001, 0);
    }
    // Das neueste Sample (Index 999) hat den Abstand 1.
    for d in [4usize, 5, 100, 999] {
        assert!((m.read(d as f64) - (1_000 - d) as f32 * 0.001).abs() < 1e-6, "Abstand {d}");
    }
    assert!((m.read(10.5) - 989.5 * 0.001).abs() < 1e-6);
}

#[test]
fn the_ring_wraps_and_the_oldest_readable_sample_is_still_correct() {
    let mut m = MemoryBuffer::new(SR);
    let total = 96_000 * 2 + 777;
    for i in 0..total {
        m.write_raw((i % 1_000) as f32 * 0.001, (i % 100) as u8);
    }
    for d in [4usize, 50, 40_000, 96_000 - MIN_DELAY] {
        let idx = total - d;
        assert!((m.read(d as f64) - (idx % 1_000) as f32 * 0.001).abs() < 1e-6, "Abstand {d}");
        assert_eq!(m.note_at(d as f64), (idx % 100) as u8, "Note bei Abstand {d}");
    }
}

#[test]
fn reads_outside_the_allowed_delay_range_are_clamped_and_never_panic() {
    let mut m = MemoryBuffer::new(SR);
    for i in 0..500 {
        m.write_raw(i as f32 * 0.001, 1);
    }
    for d in [-5.0, 0.0, 1.0, 3.9, 1.0e9, f64::NAN, f64::INFINITY] {
        assert!(m.read(d).is_finite(), "{d}");
        let _ = m.note_at(d);
    }
    let near = MIN_DELAY as f64;
    let far = m.max_delay();
    for d in [-5.0, 0.0, 1.0, 3.9, f64::NAN] {
        assert_eq!(m.read(d), m.read(near), "{d} gilt als kleinster Abstand");
    }
    for d in [far + 1.0, 1.0e9, f64::INFINITY] {
        assert_eq!(m.read(d), m.read(far), "{d} gilt als größter Abstand");
    }
}

#[test]
fn the_write_path_removes_dc() {
    let mut m = MemoryBuffer::new(SR);
    for _ in 0..96_000 {
        m.write(0.5, 60);
    }
    let tail: Vec<f32> = (4..2_000).map(|d| m.read(d as f64)).collect();
    assert!(peak(&tail) < 1e-3, "Gleichanteil bleibt im Ring: {}", peak(&tail));
}

#[test]
fn the_write_path_passes_audio_and_limits_it_below_the_ceiling() {
    let mut m = MemoryBuffer::new(SR);
    for i in 0..4_800 {
        m.write(0.3 * (i as f32 * 0.1).sin(), 60);
    }
    let seg: Vec<f32> = (4..2_000).map(|d| m.read(d as f64)).collect();
    assert!(peak(&seg) > 0.25, "Signal geht verloren: {}", peak(&seg));
    for i in 0..4_800 {
        m.write(50.0 * (i as f32 * 0.1).sin(), 60);
    }
    let seg: Vec<f32> = (4..2_000).map(|d| m.read(d as f64)).collect();
    assert!(peak(&seg) < RING_CEILING, "über dem Deckel: {}", peak(&seg));
    assert!(peak(&seg) > 0.9 * RING_CEILING, "der Deckel wird erreicht: {}", peak(&seg));
}

#[test]
fn non_finite_and_huge_inputs_never_reach_the_ring() {
    let mut m = MemoryBuffer::new(SR);
    for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e30, -1.0e30, f32::MAX, f32::MIN] {
        for _ in 0..50 {
            m.write(x, 60);
        }
    }
    for i in 0..20_000 {
        m.write(0.3 * (i as f32 * 0.1).sin(), 60);
    }
    let seg: Vec<f32> = (4..3_000).map(|d| m.read(d as f64)).collect();
    assert!(seg.iter().all(|v| v.is_finite() && v.abs() < RING_CEILING));
    assert!(peak(&seg) > 0.25, "nach den Fehleingaben muss wieder Signal durchkommen: {}", peak(&seg));
}

#[test]
fn clear_empties_the_ring_and_restarts_the_write_position() {
    let mut m = MemoryBuffer::new(SR);
    for i in 0..5_000 {
        m.write(0.5 * (i as f32 * 0.05).sin(), 70);
    }
    assert!(m.written() > 0);
    m.clear();
    assert_eq!(m.written(), 0);
    for d in [4usize, 100, 4_000, 90_000] {
        assert_eq!(m.read(d as f64), 0.0);
        assert_eq!(m.note_at(d as f64), NOTE_UNKNOWN);
    }
    // Danach verhält sich der Puffer wie ein frischer (Hochpass-Zustand zurückgesetzt).
    let mut fresh = MemoryBuffer::new(SR);
    for i in 0..300 {
        let x = 0.4 * (i as f32 * 0.07).sin();
        m.write(x, 61);
        fresh.write(x, 61);
    }
    for d in 4..300 {
        assert_eq!(m.read(d as f64), fresh.read(d as f64), "Abstand {d}");
    }
}

#[test]
fn the_leveler_is_transparent_for_silence_and_halves_the_gain_at_the_threshold() {
    let mut l = Leveler::new(SR);
    assert_eq!(l.gain(), 1.0);
    for _ in 0..48_000 {
        l.update(LEVELER_THRESHOLD);
    }
    assert!((l.gain() - 0.5).abs() < 0.01, "{}", l.gain());
    for _ in 0..48_000 {
        l.update(-10.0 * LEVELER_THRESHOLD); // der Betrag zählt, das Vorzeichen nicht
    }
    assert!((l.gain() - 1.0 / 101.0).abs() < 1e-3, "{}", l.gain());
}

#[test]
fn the_leveler_attacks_in_milliseconds_and_releases_in_a_fraction_of_a_second() {
    let mut l = Leveler::new(SR);
    for _ in 0..240 {
        l.update(LEVELER_THRESHOLD); // 5 ms: etwa 63 % des Pegels
    }
    let after_attack = LEVELER_THRESHOLD * 0.632;
    let expected = 1.0 / (1.0 + (after_attack / LEVELER_THRESHOLD).powi(2));
    assert!((l.gain() - expected).abs() < 0.02, "{} gegen {expected}", l.gain());
    for _ in 0..48_000 {
        l.update(LEVELER_THRESHOLD);
    }
    for _ in 0..240 {
        l.update(0.0); // 5 ms Stille: der Pegel fällt erst um ein paar Prozent
    }
    assert!(l.gain() < 0.56, "Release zu schnell: {}", l.gain());
    for _ in 0..48_000 {
        l.update(0.0);
    }
    assert!(l.gain() > 0.99, "nach einer Sekunde Stille wieder offen: {}", l.gain());
}

#[test]
fn the_leveler_ignores_non_finite_values_and_resets() {
    let mut l = Leveler::new(SR);
    for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        l.update(x);
        assert_eq!(l.gain(), 1.0);
    }
    for _ in 0..10_000 {
        l.update(1.0);
    }
    assert!(l.gain() < 0.1);
    l.reset();
    assert_eq!(l.gain(), 1.0);
}

#[test]
fn the_ring_reports_its_heap_size() {
    let m = MemoryBuffer::new(SR);
    assert_eq!(m.heap_bytes(), 96_000 * (std::mem::size_of::<f32>() + 1), "Audio und Aufnahmenoten");
}
