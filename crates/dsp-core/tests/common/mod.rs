#![allow(dead_code)]
//! Gemeinsame Messhilfen für die Tests.

pub fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0f32, |m, v| m.max(v.abs()))
}

pub fn rms(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / x.len() as f64).sqrt() as f32
}

pub fn db(ratio: f32) -> f32 {
    20.0 * ratio.max(1e-30).log10()
}

/// Betrag der Hann-gefensterten DFT bei genau einer Frequenz.
pub fn dft_mag(x: &[f32], freq: f64, sr: f64) -> f64 {
    let n = x.len();
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (i, s) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (n as f64 - 1.0)).cos();
        let ph = 2.0 * std::f64::consts::PI * freq * i as f64 / sr;
        re += *s as f64 * w * ph.cos();
        im -= *s as f64 * w * ph.sin();
    }
    (re * re + im * im).sqrt()
}

/// Schätzt die Frequenz um `guess_hz` in 0,5-Cent-Schritten (±50 Cent).
pub fn estimate_freq(x: &[f32], sr: f64, guess_hz: f64) -> f64 {
    let mut best = (guess_hz, f64::MIN);
    let mut cents = -50.0;
    while cents <= 50.0 {
        let f = guess_hz * 2f64.powf(cents / 1200.0);
        let m = dft_mag(x, f, sr);
        if m > best.1 {
            best = (f, m);
        }
        cents += 0.5;
    }
    best.0
}

/// Prüft, dass ein Ton bei `expected_hz` (± `tol_cents`) liegt. `estimate_freq` allein genügt dafür
/// nicht: Ohne Energie liefert es trotzdem einen Wert nahe der Vorgabe. Deshalb muss die Energie am
/// Spitzenwert mindestens 10-mal größer sein als bei den Vergleichsfrequenzen 0,7× und 1,4×.
pub fn assert_tone_at(x: &[f32], sr: f64, expected_hz: f64, tol_cents: f64) {
    let mut best = 0.0f64;
    let mut cents = -tol_cents;
    while cents <= tol_cents {
        best = best.max(dft_mag(x, expected_hz * 2f64.powf(cents / 1200.0), sr));
        cents += 0.5;
    }
    let control = dft_mag(x, expected_hz * 0.7, sr).max(dft_mag(x, expected_hz * 1.4, sr));
    assert!(best > 10.0 * control.max(1e-9), "kein Ton bei {expected_hz} Hz: Spitze {best}, Vergleich {control}");
}

pub fn cents_between(a: f64, b: f64) -> f64 {
    1200.0 * (a / b).log2()
}

use ergr_dsp_core::engine::{Engine, EventKind, TimedEvent};
use ergr_dsp_core::grain::SampleView;

/// Ereignis mit absoluter Sampleposition (für Tests, die Blockgrößen vergleichen).
#[derive(Clone, Copy, Debug)]
pub struct AbsEvent {
    pub at: usize,
    pub kind: EventKind,
}

/// Rendert `total` Samples in Blöcken der Länge `block` und verteilt die Ereignisse sample-genau.
pub fn render(engine: &mut Engine, events: &[AbsEvent], total: usize, block: usize) -> Vec<f32> {
    render_with(engine, events, &SampleView::EMPTY, total, block)
}

/// Wie `render`, mit einem Sample für die Grains (in jedem Block dasselbe).
pub fn render_with(
    engine: &mut Engine,
    events: &[AbsEvent],
    sample: &SampleView<'_>,
    total: usize,
    block: usize,
) -> Vec<f32> {
    let mut out = vec![0.0f32; total];
    let mut start = 0;
    while start < total {
        let end = (start + block).min(total);
        let local: Vec<TimedEvent> = events
            .iter()
            .filter(|e| e.at >= start && e.at < end)
            .map(|e| TimedEvent { offset: (e.at - start) as u32, kind: e.kind })
            .collect();
        engine.process(&local, sample, &mut out[start..end]);
        start = end;
    }
    out
}

/// Deterministisches weißes Rauschen in [-1, 1) für Testsamples.
pub fn noise(len: usize, seed: u32) -> Vec<f32> {
    let mut x = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
    (0..len)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 8) as f32 / 8_388_608.0 - 1.0
        })
        .collect()
}

pub fn note_on(at: usize, note: u8, velocity: f32) -> AbsEvent {
    AbsEvent { at, kind: EventKind::NoteOn { note, velocity } }
}

pub fn note_off(at: usize, note: u8) -> AbsEvent {
    AbsEvent { at, kind: EventKind::NoteOff { note } }
}

/// Wie `render_with`, dazu der Messpunkt `probe` (gleiche Länge wie die Ausgabe).
pub fn render_tapped(
    engine: &mut Engine,
    events: &[AbsEvent],
    sample: &SampleView<'_>,
    total: usize,
    block: usize,
    probe: ergr_dsp_core::patch::Probe,
) -> (Vec<f32>, Vec<f32>) {
    let mut out = vec![0.0f32; total];
    let mut tap = vec![f32::NAN; total];
    let mut start = 0;
    while start < total {
        let end = (start + block).min(total);
        let local: Vec<TimedEvent> = events
            .iter()
            .filter(|e| e.at >= start && e.at < end)
            .map(|e| TimedEvent { offset: (e.at - start) as u32, kind: e.kind })
            .collect();
        engine.process_tapped(&local, sample, &mut out[start..end], probe, &mut tap[start..end]);
        start = end;
    }
    (out, tap)
}

