//! Engine-Ebene: das Klanggedächtnis (docs/design.md, Abschnitt 17).
mod common;
use common::*;
use ergr_dsp_core::engine::{Engine, EventKind};
use ergr_dsp_core::grain::SampleView;
use ergr_dsp_core::params::{ExciteParams, GrainParams, MemoryParams, VoiceParams};

const SR: f32 = 48_000.0;

fn params(amount: f32, order: f32) -> VoiceParams {
    VoiceParams {
        material: 0.0,
        brightness: 0.5,
        decay_s: 1.0,
        release_s: 0.3,
        level: 0.5,
        excite: ExciteParams { impulse: 1.0, noise: 0.0, noise_decay_ms: 5.0, noise_sustain: 0.0 },
        grains: GrainParams { level: 0.0, position: 0.3, size_ms: 60.0, density: 20.0, jitter: 0.2, ..GrainParams::DEFAULT },
        // Rückblick 0,6 s: so weit lag vor der eigenen Zeit-Einstellung die Grain-Position 0,3.
        memory: MemoryParams { amount, order, freeze: false, time_s: 0.6 },
        ..VoiceParams::default()
    }
}

fn engine(p: VoiceParams) -> Engine {
    let mut e = Engine::new(SR, 7);
    e.set_params(&p);
    e
}

fn clear_at(at: usize) -> AbsEvent {
    AbsEvent { at, kind: EventKind::ClearMemory }
}

/// Eine kurze Note, danach genug Stille, bis die Stimme abgeschaltet ist.
fn play_one_note_and_wait(e: &mut Engine) {
    render(e, &[note_on(0, 60, 1.0), note_off(12_000, 60)], 5 * 48_000, 256);
    assert!(e.is_silent(), "die Stimme muss abgeschaltet sein, damit der Test etwas aussagt");
}

#[test]
fn with_memory_off_the_output_ignores_order_and_freeze_and_matches_the_previous_stages() {
    let data = noise(48_000, 4);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let events = [note_on(0, 55, 0.8), note_off(10_000, 55), note_on(14_000, 62, 1.0)];
    let base = VoiceParams { grains: GrainParams { level: 1.0, density: 40.0, size_ms: 30.0, ..GrainParams::DEFAULT }, ..params(0.0, 0.5) };
    let reference = render_with(&mut engine(base), &events, &s, 40_000, 256);
    for (order, freeze) in [(0.0, false), (1.0, false), (0.3, true), (1.0, true)] {
        let p = VoiceParams { memory: MemoryParams { amount: 0.0, order, freeze, time_s: 0.6 }, ..base };
        assert_eq!(render_with(&mut engine(p), &events, &s, 40_000, 256), reference, "order {order} freeze {freeze}");
    }
}

#[test]
fn the_memory_survives_a_pause_and_feeds_the_next_note() {
    // Zweite Note ohne eigene Anregung: hörbar wird nur, was das Gedächtnis aus der ersten Note zurückspielt.
    let silent_excite = VoiceParams { excite: ExciteParams { impulse: 0.0, ..params(1.0, 0.0).excite }, ..params(1.0, 0.0) };

    let mut kept = engine(params(1.0, 0.0));
    play_one_note_and_wait(&mut kept);
    kept.set_params(&silent_excite);
    let with_memory = render(&mut kept, &[note_on(0, 60, 1.0)], 48_000, 256);

    let mut cleared = engine(params(1.0, 0.0));
    play_one_note_and_wait(&mut cleared);
    render(&mut cleared, &[clear_at(0)], 16, 16);
    cleared.set_params(&silent_excite);
    let without_memory = render(&mut cleared, &[note_on(0, 60, 1.0)], 48_000, 256);

    assert!(without_memory.iter().all(|v| *v == 0.0), "ohne Gedächtnis und ohne Anregung bleibt es still");
    assert!(peak(&with_memory) > 0.005, "das Gedächtnis regt die zweite Note an: {}", peak(&with_memory));
}

#[test]
fn with_memory_zero_the_second_note_stays_silent_even_though_the_ring_is_recording() {
    let mut e = engine(params(0.0, 0.5));
    play_one_note_and_wait(&mut e);
    assert!(e.memory_written() > 10_000, "geschrieben wird auch bei memory = 0");
    e.set_params(&VoiceParams { excite: ExciteParams { impulse: 0.0, ..params(0.0, 0.5).excite }, ..params(0.0, 0.5) });
    let y = render(&mut e, &[note_on(0, 60, 1.0)], 24_000, 256);
    assert!(y.iter().all(|v| *v == 0.0));
}

#[test]
fn raising_memory_later_replays_what_was_recorded_at_memory_zero() {
    let mut e = engine(params(0.0, 0.0));
    play_one_note_and_wait(&mut e);
    e.set_params(&VoiceParams { excite: ExciteParams { impulse: 0.0, ..params(1.0, 0.0).excite }, ..params(1.0, 0.0) });
    let y = render(&mut e, &[note_on(0, 60, 1.0)], 48_000, 256);
    assert!(peak(&y) > 0.005, "{}", peak(&y));
}

#[test]
fn reset_empties_the_memory_and_restores_a_fresh_engine_bit_exactly() {
    let p = params(0.8, 0.5);
    let events = [note_on(0, 55, 0.8), note_off(10_000, 55), note_on(14_000, 62, 1.0)];
    let mut used = engine(p);
    render(&mut used, &events, 60_000, 128);
    assert!(used.memory_written() > 0);
    used.reset();
    assert_eq!(used.memory_written(), 0);
    let again = render(&mut used, &events, 60_000, 128);
    let reference = render(&mut engine(p), &events, 60_000, 128);
    assert_eq!(again, reference, "nach reset() wie eine neue Engine");
}

#[test]
fn clear_memory_leaves_the_resonator_ringing_and_ends_the_feedback() {
    let p = params(1.0, 0.0);
    let events = [note_on(0, 60, 1.0)];
    let plain = render(&mut engine(p), &events, 48_000, 256);
    let mut with_clear = events.to_vec();
    with_clear.push(clear_at(20_000));
    let cleared = render(&mut engine(p), &with_clear, 48_000, 256);
    assert_eq!(plain[..20_000], cleared[..20_000], "vor dem Leeren identisch");
    assert!(plain[20_000..] != cleared[20_000..], "danach fehlt die Rückführung");
    // Der Resonator klingt weiter: kein Sprung und kein Verstummen beim Leeren.
    let step = (cleared[20_000] - cleared[19_999]).abs();
    assert!(step < 0.05, "Sprung beim Leeren: {step}");
    let before = peak(&cleared[18_000..20_000]);
    let after = peak(&cleared[20_000..22_000]);
    assert!(after > 0.5 * before, "der Resonator klingt weiter: {after} gegen {before}");
}

#[test]
fn clear_memory_resets_the_counter_and_is_safe_on_a_fresh_engine() {
    let mut e = engine(params(1.0, 0.5));
    render(&mut e, &[clear_at(0)], 100, 100);
    assert_eq!(e.memory_written(), 0);
    render(&mut e, &[note_on(0, 60, 1.0)], 5_000, 256);
    assert!(e.memory_written() > 0);
    e.clear_memory();
    assert_eq!(e.memory_written(), 0);
}

#[test]
fn the_output_does_not_depend_on_the_block_size_with_memory_order_and_freeze() {
    let events = [note_on(0, 57, 0.9), note_on(7_000, 64, 0.6), note_off(9_000, 64), clear_at(15_000), note_on(20_000, 48, 1.0), note_off(40_000, 48)];
    for freeze in [false, true] {
        let p = VoiceParams { memory: MemoryParams { amount: 0.9, order: 0.7, freeze, time_s: 0.6 }, ..params(0.9, 0.7) };
        let reference = render(&mut engine(p), &events, 70_000, 70_000);
        assert!(peak(&reference) > 0.01);
        for block in [1usize, 7, 64, 480, 1_000, 4_096] {
            assert_eq!(render(&mut engine(p), &events, 70_000, block), reference, "freeze {freeze} Blockgröße {block}");
        }
    }
}

#[test]
fn freeze_stops_the_recording_and_unfrozen_recording_counts_the_active_samples() {
    let events = [note_on(0, 60, 1.0)];
    let mut live = engine(params(0.5, 0.5));
    render(&mut live, &events, 10_000, 100);
    assert_eq!(live.memory_written(), 10_000);

    let mut frozen = engine(VoiceParams { memory: MemoryParams { amount: 0.5, order: 0.5, freeze: true, time_s: 0.6 }, ..params(0.5, 0.5) });
    render(&mut frozen, &events, 10_000, 100);
    assert_eq!(frozen.memory_written(), 0, "gefroren wird nichts aufgenommen");
    // Vorher aufgenommen, dann gefroren: der Zähler bleibt stehen.
    let mut e = engine(params(0.5, 0.5));
    render(&mut e, &events, 5_000, 100);
    e.set_params(&VoiceParams { memory: MemoryParams { amount: 0.5, order: 0.5, freeze: true, time_s: 0.6 }, ..params(0.5, 0.5) });
    render(&mut e, &[], 5_000, 100);
    assert_eq!(e.memory_written(), 5_000);
}

#[test]
fn nothing_is_recorded_while_the_voice_is_silent() {
    let mut e = engine(params(0.5, 0.5));
    play_one_note_and_wait(&mut e);
    let written = e.memory_written();
    render(&mut e, &[], 48_000, 256);
    assert_eq!(e.memory_written(), written, "das Band läuft nur, solange die Stimme klingt");
}

#[test]
fn memory_never_keeps_the_voice_alive_after_the_note_is_released() {
    for amount in [0.5f32, 1.0] {
        let mut e = engine(VoiceParams { grains: GrainParams { level: 1.0, ..params(amount, 0.5).grains }, ..params(amount, 0.5) });
        let data = noise(48_000, 6);
        let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
        render_with(&mut e, &[note_on(0, 60, 1.0), note_off(96_000, 60)], &s, 96_000 + 10 * 48_000, 256);
        assert!(e.is_silent(), "memory {amount}: die Stimme muss nach dem Loslassen enden");
    }
}

#[test]
fn the_output_and_the_memory_do_not_depend_on_the_block_size_when_the_voice_switches_itself_off_mid_block() {
    // Kurzer Decay und schwache Rückführung: die Stimme schaltet sich nach der ersten Note von selbst ab,
    // die zweite Note beginnt aus der Stille und liest das Gedächtnis der ersten.
    let p = VoiceParams { decay_s: 0.2, release_s: 0.1, ..params(0.3, 0.5) };
    let events = [note_on(0, 60, 1.0), note_off(6_000, 60), note_on(60_000, 64, 1.0), note_off(70_000, 64)];
    let mut one = engine(p);
    let reference = render(&mut one, &events, 100_000, 100_000);
    assert!(peak(&reference[60_000..70_000]) > 0.01, "die zweite Note klingt");
    for block in [1usize, 7, 63, 64, 65, 480, 1_000, 4_096] {
        let mut e = engine(p);
        assert!(render(&mut e, &events, 100_000, block) == reference, "Blockgröße {block}");
        assert_eq!(e.memory_written(), one.memory_written(), "geschriebene Samples bei Blockgröße {block}");
    }
}

#[test]
fn order_does_nothing_for_a_single_note_in_a_fresh_ring() {
    // Eine einzige Note: Aufnahmenote und gespielte Note sind gleich, alles andere im Ring ist unbeschrieben.
    // Order darf deshalb auch in den ersten Sekunden (und nach dem Leeren) nichts am Klang ändern.
    let play = |order: f32, clear_first: bool| {
        let mut e = engine(params(0.7, order));
        if clear_first {
            render(&mut e, &[clear_at(0)], 16, 16);
        }
        render(&mut e, &[note_on(0, 60, 1.0)], 3 * 48_000, 256)
    };
    for clear_first in [false, true] {
        let reference = play(0.0, clear_first);
        assert!(peak(&reference) > 0.01);
        for o in [0.5f32, 1.0] {
            assert!(play(o, clear_first) == reference, "Order {o}, vorher geleert: {clear_first}");
        }
    }
}
