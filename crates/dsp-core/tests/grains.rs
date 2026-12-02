//! Engine-Ebene: Grains als Anregung des Resonators (docs/design.md, Abschnitt 15).
mod common;
use common::*;
use ergr_dsp_core::engine::Engine;
use ergr_dsp_core::grain::SampleView;
use ergr_dsp_core::limiter::KNEE;
use ergr_dsp_core::params::{ExciteParams, GrainParams, MemoryParams, VoiceParams};

const SR: f32 = 48_000.0;

fn fnv1a(samples: &[f32]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for s in samples {
        for b in s.to_bits().to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

fn only_grains(grains: GrainParams) -> VoiceParams {
    VoiceParams {
        material: 0.0,
        brightness: 0.5,
        decay_s: 1.5,
        release_s: 0.3,
        level: 0.5,
        excite: ExciteParams { impulse: 0.0, noise: 0.0, noise_decay_ms: 5.0, noise_sustain: 0.0 },
        grains,
        ..VoiceParams::default()
    }
}

fn on(grain_level: f32) -> GrainParams {
    GrainParams { level: grain_level, density: 40.0, size_ms: 30.0, jitter: 0.2, position: 0.2, ..GrainParams::DEFAULT }
}

#[test]
fn with_grains_off_the_output_is_bit_identical_to_etappe_2() {
    // Referenz: Hash der Ausgabe des Etappe-2-Kerns (Stand de9cb69 + Schlussreview) für dieses Szenario.
    let p = VoiceParams {
        material: 0.4,
        brightness: 0.7,
        decay_s: 2.0,
        release_s: 0.4,
        tune_semitones: 0.0,
        level: 0.5,
        excite: ExciteParams { impulse: 0.6, noise: 0.8, noise_decay_ms: 60.0, noise_sustain: 0.2 },
        grains: GrainParams::DEFAULT,
        memory: MemoryParams::DEFAULT,
        ..VoiceParams::default()
    };
    let mut e = Engine::new(SR, 7);
    e.set_params(&p);
    let events = [note_on(0, 57, 0.9), note_off(20_000, 57), note_on(24_000, 64, 1.0), note_on(30_000, 52, 0.5), note_off(40_000, 52)];
    let y = render(&mut e, &events, 60_000, 256);
    assert_eq!(fnv1a(&y), 0xa9aa_6005_479d_822b, "Spitze {}", peak(&y));
    // Auch mit einem Sample in der Hand bleibt es bitgleich, solange level = 0 ist.
    let data = noise(48_000, 1);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let mut e = Engine::new(SR, 7);
    e.set_params(&p);
    assert_eq!(fnv1a(&render_with(&mut e, &events, &s, 60_000, 256)), 0xa9aa_6005_479d_822b);
}

#[test]
fn without_a_sample_grains_add_nothing() {
    let mut a = Engine::new(SR, 3);
    a.set_params(&only_grains(on(1.0)));
    let y = render(&mut a, &[note_on(0, 60, 1.0)], 24_000, 128);
    assert!(y.iter().all(|v| *v == 0.0), "ohne Sample und ohne Impuls/Rauschen bleibt es still");
    // Mit zusätzlichem Impuls klingt es exakt wie ohne Grains.
    let with_impulse = |level: f32| {
        let mut p = only_grains(on(level));
        p.excite.impulse = 1.0;
        let mut e = Engine::new(SR, 3);
        e.set_params(&p);
        render(&mut e, &[note_on(0, 60, 1.0)], 24_000, 128)
    };
    assert_eq!(with_impulse(0.0), with_impulse(1.0));
}

#[test]
fn grains_excite_the_resonator_so_the_pitch_comes_from_the_resonator() {
    // Rauschen als Grain-Quelle: das Spektrum der Ausgabe zeigt die Moden des Resonators (A4 = 440 Hz,
    // harmonisch), nicht die des Samples.
    let data = noise(48_000, 1);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let mut e = Engine::new(SR, 3);
    e.set_params(&only_grains(on(1.0)));
    let y = render_with(&mut e, &[note_on(0, 69, 1.0)], &s, 3 * 48_000, 128);
    let seg = &y[48_000..48_000 + 24_000];
    let at_mode = dft_mag(seg, 440.0, SR as f64);
    let between = dft_mag(seg, 660.0, SR as f64); // zwischen 1. und 2. Mode
    assert!(db((at_mode / between) as f32) > 12.0, "{} dB", db((at_mode / between) as f32));
    assert!(peak(&y) > 0.01, "hörbar");
}

#[test]
fn grain_loudness_is_similar_across_decay_density_and_size() {
    let data = noise(48_000, 1);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let mut values = Vec::new();
    for decay_s in [0.1f32, 1.0, 5.0] {
        for density in [5.0f32, 50.0] {
            for size_ms in [20.0f32, 200.0] {
                let mut p = only_grains(GrainParams { level: 1.0, density, size_ms, position: 0.1, ..GrainParams::DEFAULT });
                p.material = 0.3;
                p.brightness = 0.6;
                p.decay_s = decay_s;
                let mut e = Engine::new(SR, 3);
                e.set_params(&p);
                let y = render_with(&mut e, &[note_on(0, 48, 1.0)], &s, 6 * 48_000, 128);
                // Bei Überlappung >= 1 bleibt die Spitze unter dem Limiter-Knick: der Ausgangsschutz
                // verdeckt hier nichts. Seltene, kurze Grains (Überlappung 0,1) haben bei gleichem
                // Effektivwert einen hohen Crest-Faktor und können den Knick erreichen (bekannte
                // Eigenschaft, siehe design.md 15.4).
                let overlap = density * size_ms / 1000.0;
                let bound = if overlap >= 1.0 { KNEE } else { 1.0 };
                assert!(peak(&y) < bound, "decay {decay_s} density {density} size {size_ms}: Spitze {}", peak(&y));
                values.push(rms(&y[2 * 48_000..]));
            }
        }
    }
    let (lo, hi) = values.iter().fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
    // Ohne Normierung läge die Spanne bei einem Vielfachen von 10 (Überlappung, Abklingzeit).
    assert!(hi / lo < 2.0, "{values:?}");
    assert!(lo > 0.01, "{values:?}");
}

#[test]
fn velocity_scales_the_grain_excitation_linearly() {
    let data = noise(48_000, 1);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let level_for = |velocity: f32| {
        let mut e = Engine::new(SR, 3);
        e.set_params(&only_grains(on(1.0)));
        rms(&render_with(&mut e, &[note_on(0, 60, velocity)], &s, 48_000, 128)[10_000..])
    };
    assert!((level_for(0.5) / level_for(1.0) - 0.5).abs() < 0.02);
}

#[test]
fn output_is_bit_identical_for_every_block_size_with_grains() {
    let data = noise(48_000, 2);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let events = [note_on(10, 60, 0.9), note_on(7_000, 64, 0.6), note_off(9_000, 64), note_on(20_000, 48, 1.0)];
    let p = only_grains(GrainParams { level: 0.8, density: 60.0, size_ms: 25.0, jitter: 0.7, key_follow: 0.5, ..GrainParams::DEFAULT });
    let run = |block| {
        let mut e = Engine::new(SR, 5);
        e.set_params(&p);
        render_with(&mut e, &events, &s, 40_000, block)
    };
    let reference = run(40_000);
    for block in [1usize, 7, 32, 64, 500, 4_096] {
        assert_eq!(run(block), reference, "Blockgröße {block}");
    }
}

#[test]
fn reset_restores_a_fresh_engine_bit_exactly_with_grains() {
    let data = noise(48_000, 3);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let p = only_grains(GrainParams { jitter: 1.0, ..on(1.0) });
    let events = [note_on(0, 55, 0.8), note_off(10_000, 55), note_on(14_000, 62, 1.0)];
    let mut used = Engine::new(SR, 9);
    used.set_params(&p);
    render_with(&mut used, &events, &s, 30_000, 128);
    used.reset();
    let again = render_with(&mut used, &events, &s, 30_000, 128);
    let mut fresh = Engine::new(SR, 9);
    fresh.set_params(&p);
    assert_eq!(again, render_with(&mut fresh, &events, &s, 30_000, 128));
}

#[test]
fn the_seed_decides_the_grain_pattern() {
    let data = noise(48_000, 3);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let run = |seed| {
        let mut e = Engine::new(SR, seed);
        e.set_params(&only_grains(GrainParams { jitter: 1.0, ..on(1.0) }));
        render_with(&mut e, &[note_on(0, 60, 1.0)], &s, 20_000, 128)
    };
    assert_eq!(run(1), run(1));
    assert_ne!(run(1), run(2));
}

#[test]
fn a_released_note_with_long_grains_ends_in_exact_silence() {
    let data = noise(48_000, 4);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let mut e = Engine::new(SR, 5);
    e.set_params(&only_grains(GrainParams { size_ms: 500.0, density: 30.0, ..on(1.0) }));
    let y = render_with(&mut e, &[note_on(0, 60, 1.0), note_off(24_000, 60)], &s, 6 * 48_000, 128);
    assert!(e.is_silent());
    assert!(y[5 * 48_000..].iter().all(|v| *v == 0.0));
}

#[test]
fn replacing_the_sample_during_a_note_creates_no_audible_jump() {
    let a = noise(48_000, 10);
    let b = noise(48_000, 11);
    let sa = SampleView { data: &a, sample_rate: SR, generation: 1 };
    let sb = SampleView { data: &b, sample_rate: SR, generation: 2 };
    let p = only_grains(GrainParams { size_ms: 200.0, density: 30.0, ..on(1.0) });
    let mut e = Engine::new(SR, 5);
    e.set_params(&p);
    let mut y = render_with(&mut e, &[note_on(0, 48, 1.0)], &sa, 48_000, 128);
    let change = y.len();
    y.extend(render_with(&mut e, &[], &sb, 48_000, 128));
    let max_step = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    let before = max_step(&y[change - 8_000..change - 100]);
    let around = max_step(&y[change - 100..change + 400]);
    assert!(around < 1.5 * before, "Schritt am Wechsel {around}, davor {before}");
    assert!(y.iter().all(|v| v.is_finite()));
}

#[test]
fn a_sample_with_another_sample_rate_still_plays_and_the_engine_survives_bad_views() {
    let data = noise(48_000, 5);
    for sample_rate in [8_000.0f32, 96_000.0, 0.0, f32::NAN] {
        let s = SampleView { data: &data, sample_rate, generation: 1 };
        let mut e = Engine::new(SR, 5);
        e.set_params(&only_grains(on(1.0)));
        let y = render_with(&mut e, &[note_on(0, 60, 1.0)], &s, 12_000, 128);
        assert!(y.iter().all(|v| v.is_finite()) && peak(&y) <= 1.0, "{sample_rate}");
    }
}

#[test]
fn a_new_note_starts_its_first_grain_immediately() {
    // Dichte 1: ohne Sofortstart käme der nächste Grain erst bis zu eine Sekunde nach dem Anschlag.
    let data = noise(48_000, 6);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let mut p = only_grains(GrainParams { density: 1.0, size_ms: 50.0, jitter: 0.0, ..on(1.0) });
    p.decay_s = 0.05; // der Resonator klingt schnell aus, so bleibt zwischen den Noten nichts übrig
    p.release_s = 0.01;
    let mut e = Engine::new(SR, 3);
    e.set_params(&p);
    let events = [note_on(0, 60, 1.0), note_off(4_800, 60), note_on(24_000, 60, 1.0)];
    let y = render_with(&mut e, &events, &s, 48_000, 128);
    let second_note = rms(&y[24_000..26_400]);
    let before = rms(&y[19_200..24_000]);
    assert!(before < 1e-4, "vor dem zweiten Anschlag ist es still: {before}");
    assert!(second_note > 1e-3, "der zweite Anschlag startet sofort einen Grain: {second_note}");
}

#[test]
fn grain_level_one_is_about_as_loud_as_sustained_noise_excitation() {
    // Gleiche Parameter, einmal Rauschanregung (noise = 1, sustain = 1) und einmal Grains aus
    // Rauschen (level = 1): bei rauschartigem Material soll der Pegel vergleichbar sein.
    let data = noise(48_000, 1);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    for decay_s in [0.1f32, 1.0, 5.0] {
        let base = VoiceParams { material: 0.3, brightness: 0.6, decay_s, release_s: 0.3, level: 0.5, ..VoiceParams::default() };
        let mut en = Engine::new(SR, 3);
        en.set_params(&VoiceParams { excite: ExciteParams { impulse: 0.0, noise: 1.0, noise_decay_ms: 5.0, noise_sustain: 1.0 }, ..base });
        let noise_rms = rms(&render(&mut en, &[note_on(0, 48, 1.0)], 6 * 48_000, 128)[2 * 48_000..]);
        for (density, size_ms) in [(5.0f32, 200.0f32), (50.0, 20.0), (50.0, 200.0)] {
            let mut eg = Engine::new(SR, 3);
            let mut p = only_grains(GrainParams { level: 1.0, density, size_ms, position: 0.1, ..GrainParams::DEFAULT });
            p.material = 0.3;
            p.brightness = 0.6;
            p.decay_s = decay_s;
            eg.set_params(&p);
            let grain_rms = rms(&render_with(&mut eg, &[note_on(0, 48, 1.0)], &s, 6 * 48_000, 128)[2 * 48_000..]);
            let ratio = noise_rms / grain_rms;
            assert!((0.6..1.7).contains(&ratio), "decay {decay_s} density {density} size {size_ms}: Rauschen/Grains = {ratio}");
        }
    }
}

#[test]
fn switching_the_grain_level_to_zero_during_the_release_still_lets_the_voice_end() {
    // Grains auszublenden ist eine normale Automation. Mit Level 0 läuft der Pool nicht mehr weiter;
    // die Stimme darf deshalb nicht auf ewig auf "noch Grains aktiv" warten.
    let data = noise(48_000, 7);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let mut e = Engine::new(SR, 3);
    e.set_params(&only_grains(GrainParams { size_ms: 500.0, ..on(1.0) }));
    render_with(&mut e, &[note_on(0, 60, 1.0), note_off(10_000, 60)], &s, 10_100, 128);
    e.set_params(&only_grains(GrainParams { size_ms: 500.0, ..on(0.0) }));
    let tail = render_with(&mut e, &[], &s, 10 * 48_000, 128);
    assert!(e.is_silent(), "die Stimme hängt an inaktiven Grains");
    assert!(tail[9 * 48_000..].iter().all(|v| *v == 0.0));
}

#[test]
fn grain_voices_always_end_in_exact_silence_after_note_off() {
    // Der Ausgangsbegrenzer verdeckt NaN und Überläufe; dass jede Stimme verstummt, tut er nicht.
    let long = noise(48_000, 8);
    let three = [0.9f32, -0.9, 0.9];
    let samples: [&[f32]; 3] = [&long, &three, &[]];
    for data in samples {
        let s = SampleView { data, sample_rate: SR, generation: 1 };
        for size_ms in [5.0f32, 500.0] {
            for density in [1.0f32, 100.0] {
                for rate_semitones in [-24.0f32, 24.0] {
                    let mut p = only_grains(GrainParams { level: 1.0, density, size_ms, rate_semitones, position: 0.5, jitter: 1.0, ..GrainParams::DEFAULT });
                    p.decay_s = 0.05;
                    p.release_s = 0.01;
                    let mut e = Engine::new(SR, 3);
                    e.set_params(&p);
                    let y = render_with(&mut e, &[note_on(0, 60, 1.0), note_off(12_000, 60)], &s, 4 * 48_000, 256);
                    let what = format!("len {} size {size_ms} density {density} rate {rate_semitones}", data.len());
                    assert!(e.is_silent(), "{what}");
                    assert!(y[3 * 48_000..].iter().all(|v| *v == 0.0), "{what}");
                }
            }
        }
    }
}

#[test]
fn a_sample_with_huge_finite_values_does_not_make_the_resonator_ring_on() {
    // 1e30 im Sample (beschädigte Datei): ohne Begrenzung klingt der Resonator minutenlang nach.
    let data: Vec<f32> = noise(48_000, 9).iter().map(|v| v * 1e30).collect();
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let mut e = Engine::new(SR, 3);
    e.set_params(&only_grains(on(1.0)));
    let y = render_with(&mut e, &[note_on(0, 60, 1.0), note_off(24_000, 60)], &s, 4 * 48_000, 128);
    assert!(y.iter().all(|v| v.is_finite()) && peak(&y) <= 1.0);
    assert!(e.is_silent(), "der Zustand des Resonators ist durch riesige Sampleswerte aufgebläht");
}
