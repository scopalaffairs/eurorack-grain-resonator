//! Robustheitsmatrix (PLAN.md, Etappe 2): Sampleraten, Blockgrößen, Stille, Parameterextreme.
mod common;
use common::*;
use ergr_dsp_core::engine::{Engine, EventKind, TimedEvent};
use ergr_dsp_core::exciter::Exciter;
use ergr_dsp_core::grain::SampleView;
use ergr_dsp_core::params::{ExciteParams, GrainParams, MemoryParams, VoiceParams};
use ergr_dsp_core::resonator::{Mode, Resonator, ResonatorShape};
use ergr_dsp_core::smooth::Smoother;

fn corner_params() -> Vec<VoiceParams> {
    let mut v = Vec::new();
    for material in [0.0f32, 1.0] {
        for brightness in [0.0f32, 1.0] {
            for decay_s in [0.05f32, 10.0] {
                for tune in [-24.0f32, 24.0] {
                    for excite in [
                        ExciteParams { impulse: 1.0, noise: 0.0, noise_decay_ms: 0.1, noise_sustain: 0.0 },
                        ExciteParams { impulse: 1.0, noise: 1.0, noise_decay_ms: 2_000.0, noise_sustain: 1.0 },
                    ] {
                        v.push(VoiceParams {
                            material,
                            brightness,
                            decay_s,
                            release_s: 5.0,
                            tune_semitones: tune,
                            level: 1.0,
                            excite,
                            grains: GrainParams::DEFAULT,
                            memory: MemoryParams::DEFAULT,
                            ..VoiceParams::default()
                        });
                    }
                }
            }
        }
    }
    v
}

#[test]
fn all_sample_rates_blocks_notes_and_parameter_corners_stay_finite_and_within_one() {
    for sr in [8_000.0f32, 44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        for params in corner_params() {
            for (block, note) in [(1usize, 60u8), (32, 0), (64, 127), (512, 36), (4_096, 96)] {
                let mut e = Engine::new(sr, 11);
                e.set_params(&params);
                let total = (sr * 0.6) as usize;
                let off = total / 2;
                let y = render(&mut e, &[note_on(0, note, 1.0), note_off(off, note)], total, block);
                assert!(y.iter().all(|v| v.is_finite()), "sr {sr} block {block} note {note} {params:?}");
                assert!(peak(&y) <= 1.0, "sr {sr} block {block} note {note}: {}", peak(&y));
            }
        }
    }
}

#[test]
fn empty_block_and_empty_event_list_do_nothing() {
    let mut e = Engine::new(48_000.0, 1);
    e.process(&[], &SampleView::EMPTY, &mut []);
    e.process(&[TimedEvent { offset: 0, kind: EventKind::NoteOn { note: 60, velocity: 1.0 } }], &SampleView::EMPTY, &mut []);
    let mut out = [0.0f32; 64];
    e.process(&[], &SampleView::EMPTY, &mut out);
    assert!(peak(&out) > 0.0, "die Note aus dem leeren Block muss wirken");
}

#[test]
fn events_beyond_the_block_end_apply_at_the_end_and_unsorted_events_keep_their_order() {
    let mut e = Engine::new(48_000.0, 1);
    let mut out = [0.0f32; 128];
    let ev = [
        TimedEvent { offset: 9_999, kind: EventKind::NoteOn { note: 60, velocity: 1.0 } },
        TimedEvent { offset: 5, kind: EventKind::NoteOff { note: 60 } },
    ];
    e.process(&ev, &SampleView::EMPTY, &mut out);
    // Das Note-on wirkt am Blockende; das danach genannte Note-off wird unmittelbar danach angewendet.
    assert!(out.iter().all(|v| *v == 0.0), "innerhalb dieses Blocks ist noch nichts zu hören");
    let mut next = vec![0.0f32; 96_000];
    e.process(&[], &SampleView::EMPTY, &mut next);
    assert!(peak(&next[..512]) > 0.0, "die Note wurde angeschlagen");
    // Wäre das Note-off verloren gegangen, würde die Note mit decay_s = 1,5 s ausklingen (> 2 s).
    assert!(e.is_silent(), "Note-off wurde angewendet, die Note ist nach der Release-Zeit verstummt");
}

#[test]
fn non_finite_and_out_of_range_inputs_never_reach_the_output() {
    let mut e = Engine::new(48_000.0, 1);
    let mut p = VoiceParams::default();
    p.material = f32::NAN;
    p.decay_s = f32::INFINITY;
    p.tune_semitones = f32::NEG_INFINITY;
    p.excite.noise = f32::NAN;
    e.set_params(&p);
    let ev = [note_on(0, 200, f32::NAN), note_on(300, 255, f32::INFINITY), note_on(600, 0, -5.0), note_on(900, 60, 99.0)];
    let y = render(&mut e, &ev, 20_000, 128);
    assert!(y.iter().all(|v| v.is_finite()));
    assert!(peak(&y) <= 1.0 && peak(&y) > 0.0);
}

#[test]
fn a_note_too_high_for_the_sample_rate_is_silent_but_harmless() {
    let mut e = Engine::new(8_000.0, 1);
    e.set_params(&VoiceParams { tune_semitones: 24.0, ..Default::default() });
    let y = render(&mut e, &[note_on(0, 127, 1.0)], 8_000, 64);
    assert!(y.iter().all(|v| *v == 0.0), "keine Mode unterhalb von 0,45*fs");
    let z = render(&mut e, &[note_on(0, 60, 1.0)], 8_000, 64);
    assert!(peak(&z) > 0.0, "danach wieder spielbar");
}

#[test]
fn a_long_session_stays_finite_and_ends_in_exact_silence() {
    let sr = 48_000.0;
    let mut e = Engine::new(sr, 5);
    e.set_params(&VoiceParams { decay_s: 10.0, release_s: 0.2, material: 0.7, brightness: 0.9, ..Default::default() });
    let mut events = Vec::new();
    let mut at = 0usize;
    for i in 0..120 {
        events.push(note_on(at, 36 + (i * 7 % 48) as u8, 0.4 + 0.6 * ((i % 5) as f32 / 4.0)));
        events.push(note_off(at + 12_000, 36 + (i * 7 % 48) as u8));
        at += 24_000; // 0,5 s
    }
    let total = at + (sr * 4.0) as usize;
    let y = render(&mut e, &events, total, 256);
    assert!(y.iter().all(|v| v.is_finite()));
    assert!(peak(&y) <= 1.0);
    assert!(y[total - 48_000..].iter().all(|v| *v == 0.0), "Ende muss exakt still sein");
    assert!(e.is_silent());
}

#[test]
fn no_unplanned_sustain_after_note_off_for_any_release_time() {
    for release in [0.01f32, 0.3, 5.0] {
        let sr = 48_000.0;
        let mut e = Engine::new(sr, 5);
        e.set_params(&VoiceParams { decay_s: 10.0, release_s: release, material: 1.0, brightness: 1.0, ..Default::default() });
        let off = 24_000;
        let total = off + (sr * (release * 2.0 + 1.0)) as usize;
        let y = render(&mut e, &[note_on(0, 48, 1.0), note_off(off, 48)], total, 256);
        let before = rms(&y[off - 4_800..off]);
        let tail_start = off + (sr * (release * 1.5)) as usize + 4_800;
        let after = rms(&y[tail_start..tail_start + 4_800]);
        assert!(db(after / before) < -50.0, "release {release}: {} dB", db(after / before));
    }
}

#[test]
fn invalid_sample_rates_never_panic_and_stay_finite() {
    // Die Samplerate kommt vom Host; ein Panic im Audio-Callback würde die DAW beenden.
    for sr in [0.0f32, -48_000.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0, 2.0, 100.0] {
        let mut e = Engine::new(sr, 1);
        e.set_params(&VoiceParams {
            excite: ExciteParams { noise: 1.0, noise_sustain: 1.0, ..Default::default() },
            ..Default::default()
        });
        let y = render(&mut e, &[note_on(0, 60, 1.0), note_off(2_000, 60)], 6_000, 64);
        assert!(y.iter().all(|v| v.is_finite()), "sr {sr}");
        assert!(peak(&y) <= 1.0, "sr {sr}");
    }
    // Einzeln verwendete Bausteine müssen ebenso geschützt sein.
    for sr in [0.0f32, f32::NAN, 1.0] {
        let mut r = Resonator::new(sr);
        r.configure(&ResonatorShape { f0_hz: 220.0, material: 0.5, brightness: 0.5, decay_s: 1.0 });
        assert!(r.process(1.0).is_finite(), "Resonator sr {sr}");
        let mut ex = Exciter::new(sr, 1);
        ex.trigger(1.0);
        assert!(ex.next().is_finite(), "Exciter sr {sr}");
        let mut m = Mode::default();
        m.configure(sr, 440.0, 1.0, 1.0);
        assert!(m.process(1.0).is_finite(), "Mode sr {sr}");
        let mut s = Smoother::new(0.0);
        s.set_time(sr, 0.01);
        s.set_target(1.0);
        assert!(s.next().is_finite(), "Smoother sr {sr}");
    }
}

#[test]
fn grains_stay_finite_and_within_one_over_rates_samples_and_extreme_parameters() {
    for sr in [8_000.0f32, 48_000.0, 192_000.0] {
        let long = noise((sr * 0.25) as usize, 4);
        let three = [0.9f32, -0.9, 0.9];
        let samples: [&[f32]; 3] = [&[], &three, &long];
        for data in samples {
            let view = SampleView { data, sample_rate: sr, generation: 1 };
            for size_ms in [5.0f32, 500.0] {
                for density in [1.0f32, 100.0] {
                    for rate_semitones in [-24.0f32, 24.0] {
                        for key_follow in [0.0f32, 1.0] {
                            let grains = GrainParams {
                                level: 1.0,
                                position: 0.9,
                                size_ms,
                                density,
                                jitter: 1.0,
                                rate_semitones,
                                key_follow,
                                root_note: 0,
                            };
                            let p = VoiceParams {
                                decay_s: 10.0,
                                release_s: 5.0,
                                level: 1.0,
                                grains,
                                excite: ExciteParams { impulse: 0.0, ..Default::default() },
                                ..VoiceParams::default()
                            };
                            for (block, note) in [(1usize, 127u8), (4_096, 0)] {
                                let mut e = Engine::new(sr, 11);
                                e.set_params(&p);
                                let total = (sr * 0.3) as usize;
                                let y = render_with(&mut e, &[note_on(0, note, 1.0), note_off(total / 2, note)], &view, total, block);
                                assert!(y.iter().all(|v| v.is_finite()), "sr {sr} len {} {grains:?} note {note}", data.len());
                                assert!(peak(&y) <= 1.0, "sr {sr} len {} {grains:?} note {note}: {}", data.len(), peak(&y));
                            }
                        }
                    }
                }
            }
        }
    }
}
