mod common;
use common::*;
use ergr_dsp_core::engine::{Engine, EventKind, TimedEvent};
use ergr_dsp_core::grain::SampleView;
use ergr_dsp_core::params::{ExciteParams, GrainParams, MemoryParams, OscParams, VoiceParams};
use ergr_dsp_core::patch::{Modules, Patch};

const SR: f32 = 48_000.0;

fn engine(params: VoiceParams) -> Engine {
    let mut e = Engine::new(SR, 7);
    e.set_params(&params);
    e
}

fn tonal() -> VoiceParams {
    VoiceParams { material: 0.0, brightness: 0.5, decay_s: 3.0, release_s: 0.3, ..Default::default() }
}

#[test]
fn silent_engine_outputs_exact_zeros() {
    let mut e = engine(VoiceParams::default());
    let y = render(&mut e, &[], 10_000, 64);
    assert!(y.iter().all(|v| *v == 0.0));
    assert!(e.is_silent());
}

#[test]
fn note_on_starts_exactly_at_its_offset() {
    let mut e = engine(tonal());
    let y = render(&mut e, &[note_on(100, 69, 1.0)], 2_000, 512);
    assert!(y[..100].iter().all(|v| *v == 0.0));
    assert!(peak(&y[100..400]) > 0.05);
}

#[test]
fn a4_rings_at_440_hz_within_three_cents() {
    let mut e = engine(tonal());
    let y = render(&mut e, &[note_on(0, 69, 1.0)], 48_000, 128);
    let est = estimate_freq(&y, SR as f64, 440.0);
    assert!(cents_between(est, 440.0).abs() < 3.0, "{est}");
}

#[test]
fn tune_parameter_shifts_pitch_by_semitones() {
    let mut p = tonal();
    p.tune_semitones = 12.0;
    let mut e = engine(p);
    let y = render(&mut e, &[note_on(0, 57, 1.0)], 48_000, 128);
    let est = estimate_freq(&y, SR as f64, 440.0);
    assert!(cents_between(est, 440.0).abs() < 3.0, "{est}");
}

#[test]
fn note_off_shortens_the_ring_to_the_release_time() {
    let mut e = engine(VoiceParams { decay_s: 10.0, release_s: 0.3, ..tonal() });
    let y = render(&mut e, &[note_on(0, 60, 1.0), note_off(24_000, 60)], 144_000, 256);
    let before = rms(&y[19_200..24_000]);
    let late = rms(&y[96_000..144_000]); // 1,5 s bis 3 s nach Note-off
    assert!(db(late / before) < -60.0, "{} dB", db(late / before));
    // Ohne Note-off wäre der Klang nach 3 s kaum leiser geworden.
    let mut held = engine(VoiceParams { decay_s: 10.0, release_s: 0.3, ..tonal() });
    let h = render(&mut held, &[note_on(0, 60, 1.0)], 144_000, 256);
    assert!(db(rms(&h[96_000..144_000]) / rms(&h[19_200..24_000])) > -25.0);
}

#[test]
fn voice_switches_itself_off_and_then_writes_exact_zeros() {
    let mut e = engine(VoiceParams { decay_s: 0.2, release_s: 0.05, ..tonal() });
    let y = render(&mut e, &[note_on(0, 72, 1.0), note_off(4_800, 72)], 96_000, 256);
    assert!(e.is_silent());
    assert!(y[90_000..].iter().all(|v| *v == 0.0));
}

#[test]
fn note_off_for_a_different_note_is_ignored() {
    let mut e = engine(VoiceParams { decay_s: 10.0, ..tonal() });
    let y = render(&mut e, &[note_on(0, 60, 1.0), note_off(2_000, 61)], 96_000, 256);
    assert!(rms(&y[84_000..96_000]) > 0.001);
}

#[test]
fn all_sound_off_silences_immediately() {
    let mut e = engine(VoiceParams { decay_s: 10.0, ..tonal() });
    let ev = [note_on(0, 60, 1.0), AbsEvent { at: 5_000, kind: EventKind::AllSoundOff }];
    let y = render(&mut e, &ev, 10_000, 256);
    assert!(peak(&y[..5_000]) > 0.1);
    assert!(y[5_000..].iter().all(|v| *v == 0.0));
    assert!(e.is_silent());
}

#[test]
fn output_is_bit_identical_for_every_block_size() {
    let events = [note_on(10, 60, 0.9), note_on(7_000, 64, 0.6), note_off(9_000, 64), note_on(20_000, 48, 1.0)];
    let p = VoiceParams {
        excite: ExciteParams { impulse: 0.6, noise: 0.7, noise_decay_ms: 30.0, noise_sustain: 0.1 },
        ..VoiceParams::default()
    };
    let reference = render(&mut engine(p), &events, 40_000, 40_000);
    for block in [1usize, 7, 32, 64, 500, 4_096] {
        let y = render(&mut engine(p), &events, 40_000, block);
        assert_eq!(y, reference, "Blockgröße {block}");
    }
}

#[test]
fn same_seed_reproduces_and_different_seed_changes_noise_excitation() {
    let p = VoiceParams {
        excite: ExciteParams { impulse: 0.0, noise: 1.0, noise_decay_ms: 40.0, noise_sustain: 0.0 },
        ..VoiceParams::default()
    };
    let run = |seed| {
        let mut e = Engine::new(SR, seed);
        e.set_params(&p);
        render(&mut e, &[note_on(0, 60, 1.0)], 10_000, 128)
    };
    assert_eq!(run(1), run(1));
    assert_ne!(run(1), run(2));
}

#[test]
fn retriggering_a_ringing_note_stays_finite_and_bounded() {
    let mut e = engine(VoiceParams { decay_s: 10.0, material: 1.0, brightness: 1.0, ..Default::default() });
    let events: Vec<AbsEvent> = (0..200).map(|i| note_on(i * 97, 36 + (i % 40) as u8, 1.0)).collect();
    let y = render(&mut e, &events, 40_000, 64);
    assert!(y.iter().all(|v| v.is_finite()));
    // Ohne Ausgangsschutz summiert sich dieses Muster auf eine Spitze von ca. 3,4 (6,8 bei Level 1).
    assert!(peak(&y) <= 1.0, "{}", peak(&y));
    assert!(peak(&y) > 0.5, "Muster soll den Limiter tatsächlich fordern");
}

/// Rendert denselben Anschlag zweimal: ungestört und mit einem abrupten Parametersprung bei Sample 10 000.
fn run_with_jump(change: Option<VoiceParams>) -> Vec<f32> {
    let mut e = Engine::new(SR, 3);
    e.set_params(&BASE);
    let mut out = vec![0.0f32; 24_000];
    let on = [TimedEvent { offset: 0, kind: EventKind::NoteOn { note: 57, velocity: 1.0 } }];
    e.process(&on, &SampleView::EMPTY, &mut out[..10_000]);
    if let Some(p) = change {
        e.set_params(&p);
    }
    e.process(&[], &SampleView::EMPTY, &mut out[10_000..]);
    out
}

const BASE: VoiceParams = VoiceParams {
    material: 0.0,
    brightness: 0.5,
    decay_s: 5.0,
    release_s: 0.3,
    tune_semitones: 0.0,
    level: 0.5,
    excite: ExciteParams { impulse: 1.0, noise: 0.0, noise_decay_ms: 5.0, noise_sustain: 0.0 },
    grains: GrainParams::DEFAULT,
    memory: MemoryParams::DEFAULT,
    osc: OscParams::DEFAULT,
    modules: Modules::DEFAULT,
    patch: Patch::DEFAULT,
};

#[test]
fn abrupt_parameter_jumps_glide_instead_of_clicking() {
    let reference = run_with_jump(None);
    let ref_peak = peak(&reference[10_000..]);
    let cases = [
        ("tune +12", VoiceParams { tune_semitones: 12.0, ..BASE }),
        ("tune -24", VoiceParams { tune_semitones: -24.0, ..BASE }),
        ("material 1", VoiceParams { material: 1.0, ..BASE }),
        ("brightness 1", VoiceParams { brightness: 1.0, ..BASE }),
        ("brightness 0", VoiceParams { brightness: 0.0, ..BASE }),
        ("decay 0.05", VoiceParams { decay_s: 0.05, ..BASE }),
        ("level 1", VoiceParams { level: 1.0, ..BASE }),
    ];
    for (name, p) in cases {
        let jumped = run_with_jump(Some(p));
        assert_eq!(reference[..10_000], jumped[..10_000], "{name}: vor dem Sprung identisch");
        let diff: Vec<f32> = reference.iter().zip(&jumped).map(|(a, b)| b - a).collect();
        // Ein harter Koeffizienten- oder Zustandssprung wäre sofort so groß wie das Signal (≈0,2).
        assert!(peak(&diff[10_000..10_032]) < 0.01, "{name}: erste 32 Samples {}", peak(&diff[10_000..10_032]));
        assert!(peak(&diff[10_000..10_064]) < 0.02, "{name}: erste 64 Samples {}", peak(&diff[10_000..10_064]));
        // Beim Umstimmen darf die Lautstärke nicht mit 1/f anwachsen (zwei Oktaven tiefer: 4x).
        assert!(peak(&jumped[10_000..]) < 1.7 * ref_peak, "{name}: Spitze {} gegen {}", peak(&jumped[10_000..]), ref_peak);
        assert!(jumped.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn sustained_noise_has_similar_loudness_for_short_and_long_decay_times() {
    let rms_for = |decay_s: f32| {
        let mut e = engine(VoiceParams {
            material: 0.3,
            brightness: 0.6,
            decay_s,
            level: 0.5,
            excite: ExciteParams { impulse: 0.0, noise: 1.0, noise_decay_ms: 100.0, noise_sustain: 1.0 },
            ..Default::default()
        });
        let y = render(&mut e, &[note_on(0, 48, 1.0)], 8 * 48_000, 128);
        assert!(peak(&y) <= 1.0);
        rms(&y[48_000..])
    };
    let values: Vec<f32> = [0.05f32, 0.5, 3.0, 10.0].iter().map(|d| rms_for(*d)).collect();
    let (lo, hi) = values.iter().fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
    // Ohne Normierung läge der Unterschied bei mehr als Faktor 10 (sqrt(T60)).
    assert!(hi / lo < 2.0, "{values:?}");
    assert!(lo > 0.05, "Rauschanregung soll hörbar bleiben: {values:?}");
}

#[test]
fn first_note_after_set_params_in_silence_starts_at_the_final_values() {
    // Werden Parameter gesetzt, solange die Stimme still ist, darf nichts in die erste Note gleiten.
    // Note 57 mit Tune +24 und Note 81 mit Tune 0 klingen beide bei 880 Hz: die Ausgabe muss gleich sein.
    let loud = VoiceParams { material: 0.9, brightness: 0.9, level: 0.9, ..tonal() };
    let mut a = engine(VoiceParams { tune_semitones: 24.0, ..loud });
    let mut b = engine(VoiceParams { tune_semitones: 0.0, ..loud });
    let ya = render(&mut a, &[note_on(0, 57, 1.0)], 4_800, 64);
    let yb = render(&mut b, &[note_on(0, 81, 1.0)], 4_800, 64);
    assert_eq!(ya, yb);
}

#[test]
fn parameters_changed_while_silent_do_not_glide_into_the_next_note() {
    let mut used = engine(tonal());
    render(&mut used, &[note_on(0, 60, 1.0), note_off(2_000, 60)], 48_000, 128);
    assert!(used.is_silent(), "Voraussetzung: die Stimme ist nach 1 s verstummt");
    let changed = VoiceParams { tune_semitones: 24.0, brightness: 1.0, level: 1.0, ..tonal() };
    used.set_params(&changed);
    let after = render(&mut used, &[note_on(0, 57, 1.0)], 4_800, 64);
    let mut fresh = engine(changed);
    let reference = render(&mut fresh, &[note_on(0, 57, 1.0)], 4_800, 64);
    assert_eq!(after, reference);
}

#[test]
fn reset_restores_a_fresh_engine_bit_exactly() {
    let p = VoiceParams {
        excite: ExciteParams { impulse: 0.5, noise: 1.0, noise_decay_ms: 80.0, noise_sustain: 0.3 },
        ..tonal()
    };
    let events = [note_on(0, 55, 0.8), note_off(10_000, 55), note_on(14_000, 62, 1.0)];
    let mut used = engine(p);
    render(&mut used, &events, 30_000, 128);
    used.reset();
    let again = render(&mut used, &events, 30_000, 128);
    let mut fresh = engine(p);
    let reference = render(&mut fresh, &events, 30_000, 128);
    assert_eq!(again, reference, "nach reset() muss die Ausgabe der einer neuen Engine entsprechen");
}
