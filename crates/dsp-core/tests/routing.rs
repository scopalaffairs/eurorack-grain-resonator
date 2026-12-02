//! Engine-Ebene: die Patch-Matrix, Modul-Schalter und der Oszillator (docs/design.md, Abschnitt 18.3).
mod common;
use common::*;
use ergr_dsp_core::engine::Engine;
use ergr_dsp_core::grain::SampleView;
use ergr_dsp_core::params::{ExciteParams, GrainParams, MemoryParams, OscParams, VoiceParams, Wave};
use ergr_dsp_core::patch::{Dst, Modules, Patch, Src};

const SR: f32 = 48_000.0;

fn engine(p: VoiceParams) -> Engine {
    let mut e = Engine::new(SR, 7);
    e.set_params(&p);
    e
}

fn cells(list: &[(Src, Dst)]) -> Patch {
    list.iter().fold(Patch::EMPTY, |p, (s, d)| p.with(*s, *d, true))
}

fn modules(exc: bool, osc: bool, grn: bool, mem: bool, res: bool) -> Modules {
    Modules { exc, osc, grn, mem, res }
}

fn base() -> VoiceParams {
    VoiceParams { material: 0.0, brightness: 0.5, decay_s: 1.0, release_s: 0.1, level: 0.5, ..VoiceParams::default() }
}

#[test]
fn the_oscillator_alone_reaches_the_output_at_its_pitch() {
    let p = VoiceParams {
        patch: cells(&[(Src::Osc, Dst::Out)]),
        modules: modules(false, true, false, false, false),
        osc: OscParams { wave: Wave::Sine, level: 1.0, tune_semitones: 0.0 },
        ..base()
    };
    let y = render(&mut engine(p), &[note_on(0, 69, 1.0)], 48_000, 128);
    let est = estimate_freq(&y[4_800..], SR as f64, 440.0);
    assert!(cents_between(est, 440.0).abs() < 1.0, "{est}");
    let top = peak(&y[4_800..]);
    assert!((0.45..=0.51).contains(&top), "Spitze {top} (Erwartung: osc 1,0 × level 0,5)");
}

#[test]
fn the_exciter_alone_is_a_single_click_at_the_output() {
    let p = VoiceParams {
        patch: cells(&[(Src::Exc, Dst::Out)]),
        modules: modules(true, false, false, false, false),
        excite: ExciteParams { impulse: 1.0, noise: 0.0, ..ExciteParams::default() },
        ..base()
    };
    let y = render(&mut engine(p), &[note_on(0, 60, 1.0)], 4_800, 128);
    assert_eq!(y[0], 0.5);
    assert!(y[1..].iter().all(|v| *v == 0.0));
}

#[test]
fn a_resonator_that_goes_nowhere_is_silent_at_the_output() {
    let p = VoiceParams { patch: cells(&[(Src::Exc, Dst::Res)]), ..base() };
    let y = render(&mut engine(p), &[note_on(0, 60, 1.0)], 24_000, 128);
    assert!(y.iter().all(|v| *v == 0.0));
}

fn late_rms(p: VoiceParams, note: u8) -> f32 {
    let y = render(&mut engine(p), &[note_on(0, note, 1.0)], 72_000, 128);
    rms(&y[36_000..])
}

fn sine_into_resonator(decay: f32, tune: f32) -> VoiceParams {
    VoiceParams {
        patch: cells(&[(Src::Osc, Dst::Res), (Src::Res, Dst::Out)]),
        modules: modules(false, true, false, false, true),
        osc: OscParams { wave: Wave::Sine, level: 0.5, tune_semitones: tune },
        decay_s: decay,
        ..base()
    }
}

#[test]
fn a_tone_in_tune_is_about_as_loud_through_the_resonator_as_directly_whatever_decay_and_pitch() {
    for decay in [0.2, 2.0, 8.0] {
        for note in [45u8, 69, 93] {
            let direct = VoiceParams {
                patch: cells(&[(Src::Osc, Dst::Out)]),
                modules: modules(false, true, false, false, false),
                ..sine_into_resonator(decay, 0.0)
            };
            let through = late_rms(sine_into_resonator(decay, 0.0), note);
            let ratio = through / late_rms(direct, note);
            println!("decay {decay} note {note}: durch den Resonator {ratio:.3}-mal der direkte Pegel");
            assert!((0.5..=2.0).contains(&ratio), "decay {decay} note {note}: durch den Resonator {ratio}-mal der direkte Pegel");
        }
    }
}

#[test]
fn a_tone_out_of_tune_is_quieter_through_the_resonator_than_one_in_tune() {
    let in_tune = late_rms(sine_into_resonator(2.0, 0.0), 69);
    let off_tune = late_rms(sine_into_resonator(2.0, 5.5), 69); // 605 Hz: zwischen zwei Moden
    assert!(in_tune > 1.5 * off_tune, "in der Stimmung {in_tune}, verstimmt {off_tune}");
}

#[test]
fn a_module_that_is_off_is_silent_from_the_first_sample_and_the_voice_goes_to_sleep() {
    let p = VoiceParams { modules: modules(true, false, true, true, false), ..base() };
    let mut e = engine(p);
    let y = render(&mut e, &[note_on(0, 60, 1.0), note_off(4_800, 60)], 96_000, 256);
    assert!(y.iter().all(|v| *v == 0.0));
    assert!(e.is_silent());
}

#[test]
fn switching_a_module_off_fades_instead_of_jumping() {
    let on = VoiceParams {
        patch: cells(&[(Src::Osc, Dst::Out)]),
        modules: modules(false, true, false, false, false),
        osc: OscParams { wave: Wave::Sine, level: 1.0, tune_semitones: 0.0 },
        ..base()
    };
    let mut e = engine(on);
    let mut y = render(&mut e, &[note_on(0, 69, 1.0)], 9_600, 128);
    e.set_params(&VoiceParams { modules: modules(false, false, false, false, false), ..on });
    y.extend(render(&mut e, &[], 9_600, 128));
    let step = y.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    assert!(step < 0.06, "größter Sprung {step}: ohne Ausblenden wären es bis 0,5");
    assert!(y[9_600 + 1_000..].iter().all(|v| *v == 0.0), "nach 20 ms exakt still");
}

#[test]
fn an_oscillator_without_a_route_changes_nothing_audible() {
    let events = [note_on(0, 60, 1.0), note_off(20_000, 60)];
    let reference = render(&mut engine(base()), &events, 96_000, 256);
    let with_osc = VoiceParams { modules: Modules { osc: true, ..Modules::DEFAULT }, ..base() };
    let y = render(&mut engine(with_osc), &events, 96_000, 256);
    // Bitgleich, solange die Stimme klingt. Im Auslauf bleibt sie mit laufendem Oszillator etwas länger wach
    // und rendert Reste unter der Stillegrenze (1e-6), wo die Referenz schon exakte Nullen schreibt.
    assert_eq!(y[..30_000], reference[..30_000]);
    let worst = y.iter().zip(&reference).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(worst < 1e-6, "größte Abweichung {worst}");
}

#[test]
fn the_voice_sleeps_after_the_oscillator_has_released() {
    let p = VoiceParams {
        patch: cells(&[(Src::Osc, Dst::Out)]),
        modules: modules(false, true, false, false, false),
        ..base()
    };
    let mut e = engine(p);
    render(&mut e, &[note_on(0, 60, 1.0), note_off(4_800, 60)], 96_000, 256);
    assert!(e.is_silent());
}

fn self_feedback(material: f32, brightness: f32, decay: f32, feedback: bool) -> VoiceParams {
    VoiceParams {
        material,
        brightness,
        decay_s: decay,
        release_s: 0.3,
        level: 0.4,
        excite: ExciteParams { impulse: 1.0, noise: 0.0, ..ExciteParams::default() },
        patch: cells(&[(Src::Exc, Dst::Res), (Src::Res, Dst::Out)]).with(Src::Res, Dst::Res, feedback),
        modules: modules(true, false, false, false, true),
        ..VoiceParams::default()
    }
}

#[test]
fn the_self_feedback_roughly_doubles_the_ring_time() {
    // Abfall in dB zwischen 0,3 s und 0,8 s nach dem Impuls; mit Rückführung (amount 0,5) etwa halb so schnell.
    let slope = |feedback: bool| {
        let y = render(&mut engine(self_feedback(0.0, 0.5, 1.0, feedback)), &[note_on(0, 57, 1.0)], 48_000, 256);
        let at = |t: f32| rms(&y[(t * 48_000.0) as usize..((t + 0.05) * 48_000.0) as usize]);
        db(at(0.8) / at(0.3))
    };
    let ratio = slope(false) / slope(true);
    assert!((1.7..=2.3).contains(&ratio), "Verhältnis der Abklingzeiten {ratio}");
}

#[test]
fn the_self_feedback_never_leaves_a_hanging_note() {
    // Ein fester Rückführungsfaktor (Erstentwurf 0,5) schwang sofort in die Sättigung und endete nie.
    // Die normierte Rückführung klingt bei jeder Einstellung nach dem Loslassen aus und lässt die Stimme schlafen.
    for material in [0.0, 1.0] {
        for brightness in [0.0, 1.0] {
            for decay in [0.2, 4.0] {
                let mut e = engine(self_feedback(material, brightness, decay, true));
                let y = render(&mut e, &[note_on(0, 60, 1.0), note_off(48_000, 60)], 4 * 48_000, 256);
                assert!(y.iter().all(|v| v.is_finite()));
                assert!(e.is_silent(), "hängende Note bei Material {material}, Helligkeit {brightness}, Decay {decay}");
            }
        }
    }
}

fn extreme() -> VoiceParams {
    VoiceParams {
        material: 1.0,
        brightness: 1.0,
        decay_s: 10.0,
        release_s: 5.0,
        level: 1.0,
        excite: ExciteParams { impulse: 1.0, noise: 1.0, noise_decay_ms: 2_000.0, noise_sustain: 1.0 },
        grains: GrainParams { level: 1.0, density: 100.0, size_ms: 20.0, jitter: 1.0, ..GrainParams::DEFAULT },
        memory: MemoryParams { amount: 1.0, order: 1.0, ..MemoryParams::DEFAULT },
        osc: OscParams { wave: Wave::Saw, level: 1.0, tune_semitones: 0.0 },
        modules: modules(true, true, true, true, true),
        patch: Patch::from_bits(u32::MAX),
        ..VoiceParams::default()
    }
}

#[test]
fn with_every_cell_on_and_extreme_settings_the_output_stays_finite_and_limited() {
    let data = noise(48_000, 4);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let events = [note_on(0, 36, 1.0), note_on(96_000, 84, 1.0), note_off(240_000, 84), note_on(300_000, 60, 1.0)];
    let y = render_with(&mut engine(extreme()), &events, &s, 480_000, 256);
    assert!(y.iter().all(|v| v.is_finite()));
    assert!(peak(&y) <= 1.0, "Spitze {}", peak(&y));
}

#[test]
fn the_output_does_not_depend_on_the_block_size_with_a_custom_patch() {
    let data = noise(48_000, 4);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let p = VoiceParams {
        patch: Patch::DEFAULT
            .with(Src::Osc, Dst::Res, true)
            .with(Src::Res, Dst::Res, true)
            .with(Src::Osc, Dst::Out, true)
            .with(Src::Mem, Dst::Out, true),
        modules: modules(true, true, true, true, true),
        grains: GrainParams { level: 1.0, density: 40.0, size_ms: 30.0, ..GrainParams::DEFAULT },
        memory: MemoryParams { amount: 0.8, order: 0.5, ..MemoryParams::DEFAULT },
        ..base()
    };
    let events = [note_on(0, 55, 0.8), note_off(10_000, 55), note_on(14_000, 62, 1.0), note_off(30_000, 62)];
    let a = render_with(&mut engine(p), &events, &s, 90_000, 64);
    let b = render_with(&mut engine(p), &events, &s, 90_000, 1_000);
    assert_eq!(a, b);
}

#[test]
fn memory_at_the_output_is_about_as_loud_as_the_resonator_it_replays() {
    // Der Resonator klingt über res>out; dieselbe Aufnahme kommt über res>mem und mem>out aus dem Gedächtnis.
    // Rückmeldung des Nutzers (6. November 2026): Memory → Ausgang war etwa 50 dB zu leise, weil die Quelle auf den
    // Eingang des Resonators skaliert ist.
    let events = [note_on(0, 60, 1.0)];
    let direct = VoiceParams { patch: cells(&[(Src::Exc, Dst::Res), (Src::Res, Dst::Out)]), ..base() };
    let replay = VoiceParams {
        patch: cells(&[(Src::Exc, Dst::Res), (Src::Res, Dst::Mem), (Src::Mem, Dst::Out)]),
        memory: MemoryParams { amount: 1.0, ..MemoryParams::DEFAULT },
        ..base()
    };
    let a = render(&mut engine(direct), &events, 24_000, 128);
    let b = render(&mut engine(replay), &events, 24_000, 128);
    let ratio = db(rms(&b) / rms(&a));
    assert!((-12.0..=3.0).contains(&ratio), "Memory gegen Resonator am Ausgang: {ratio:.1} dB");
}

#[test]
fn memory_at_the_output_scales_with_the_memory_amount() {
    let events = [note_on(0, 60, 1.0)];
    let at = |amount: f32| {
        let p = VoiceParams {
            patch: cells(&[(Src::Exc, Dst::Res), (Src::Res, Dst::Mem), (Src::Mem, Dst::Out)]),
            memory: MemoryParams { amount, ..MemoryParams::DEFAULT },
            ..base()
        };
        rms(&render(&mut engine(p), &events, 24_000, 128))
    };
    let (full, half, off) = (at(1.0), at(0.5), at(0.0));
    assert_eq!(off, 0.0, "Memory 0 gibt nichts aus");
    assert!((db(half / full) + 6.0).abs() < 1.5, "halbe Menge: {:.1} dB", db(half / full));
}
