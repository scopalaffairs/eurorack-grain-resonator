//! Messpunkte der Stimme für das Oszilloskop (docs/design.md, Abschnitt 23.2).
mod common;
use common::*;
use ergr_dsp_core::engine::Engine;
use ergr_dsp_core::grain::SampleView;
use ergr_dsp_core::limiter::soft_limit;
use ergr_dsp_core::params::{ExciteParams, GrainParams, MemoryParams, OscParams, VoiceParams, Wave};
use ergr_dsp_core::patch::{Dst, Modules, Patch, Probe, Src};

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

/// Alle Module an, alle Zellen gesetzt, Grains und Gedächtnis hörbar.
fn busy() -> VoiceParams {
    VoiceParams {
        patch: Patch::from_bits(u32::MAX),
        modules: modules(true, true, true, true, true),
        excite: ExciteParams { impulse: 0.3, noise: 0.3, noise_decay_ms: 20.0, noise_sustain: 0.0 },
        grains: GrainParams { level: 1.0, density: 40.0, size_ms: 30.0, ..GrainParams::DEFAULT },
        memory: MemoryParams { amount: 0.6, ..MemoryParams::DEFAULT },
        osc: OscParams { wave: Wave::Saw, level: 0.3, tune_semitones: 0.0 },
        ..base()
    }
}

fn run(p: VoiceParams, events: &[AbsEvent], total: usize, block: usize, probe: Probe) -> (Vec<f32>, Vec<f32>) {
    let data = noise(48_000, 4);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    render_tapped(&mut engine(p), events, &s, total, block, probe)
}

#[test]
fn the_probe_does_not_change_the_sound_and_does_not_depend_on_the_block_size() {
    let data = noise(48_000, 4);
    let s = SampleView { data: &data, sample_rate: SR, generation: 1 };
    // Ereignisse mitten im Block, damit die Teilstücke an verschiedenen Stellen enden.
    let events = [note_on(0, 55, 0.8), note_off(10_100, 55), note_on(14_777, 62, 1.0), note_off(30_000, 62)];
    let plain = render_with(&mut engine(busy()), &events, &s, 60_000, 64);
    for probe in Probe::ALL {
        let mut reference: Option<Vec<f32>> = None;
        for block in [1usize, 64, 1_000] {
            let (out, tap) = run(busy(), &events, 60_000, block, probe);
            assert_eq!(out, plain, "{probe:?}, Block {block}: der Klang ändert sich");
            assert!(tap.iter().all(|v| v.is_finite()), "{probe:?}, Block {block}: nicht beschrieben oder nicht endlich");
            match &reference {
                None => reference = Some(tap),
                Some(r) => assert_eq!(&tap, r, "{probe:?}: der Messpunkt hängt von der Blockgröße {block} ab"),
            }
        }
    }
}

#[test]
fn the_out_probe_equals_the_rendered_output() {
    let (out, tap) = run(busy(), &[note_on(0, 60, 1.0), note_off(20_000, 60)], 40_000, 128, Probe::Out);
    assert!(peak(&out) > 0.05);
    assert_eq!(out, tap);
}

#[test]
fn the_res_probe_is_the_resonator_before_level_and_limiter() {
    let p = VoiceParams {
        patch: cells(&[(Src::Exc, Dst::Res), (Src::Res, Dst::Out)]),
        excite: ExciteParams { impulse: 0.3, noise: 0.0, ..ExciteParams::default() },
        ..base()
    };
    let (out, tap) = run(p, &[note_on(0, 60, 1.0)], 24_000, 128, Probe::Res);
    assert!(peak(&tap) > 0.01, "der Resonator klingt: {}", peak(&tap));
    for (i, (o, t)) in out.iter().zip(&tap).enumerate() {
        assert!((o - soft_limit(t * 0.5)).abs() < 1e-6, "Sample {i}: Ausgang {o}, Messpunkt {t}");
    }
}

#[test]
fn a_module_that_is_off_or_silent_probes_zero() {
    let events = [note_on(0, 60, 1.0)];
    let zero = |p: VoiceParams, probe: Probe| {
        let (_, tap) = run(p, &events, 24_000, 128, probe);
        assert!(tap.iter().all(|v| *v == 0.0), "{probe:?} liefert nicht 0");
    };
    zero(VoiceParams { modules: modules(true, false, true, true, true), ..busy() }, Probe::Osc);
    zero(VoiceParams { modules: modules(false, true, true, true, true), ..busy() }, Probe::Exc);
    zero(VoiceParams { modules: modules(true, true, false, true, true), ..busy() }, Probe::Grn);
    zero(VoiceParams { modules: modules(true, true, true, false, true), ..busy() }, Probe::Mem);
    zero(VoiceParams { modules: modules(true, true, true, true, false), ..busy() }, Probe::Res);
    zero(VoiceParams { grains: GrainParams { level: 0.0, ..busy().grains }, ..busy() }, Probe::Grn);
    zero(VoiceParams { memory: MemoryParams { amount: 0.0, ..busy().memory }, ..busy() }, Probe::Mem);
}

#[test]
fn every_source_probe_shows_something_when_the_module_is_on() {
    let events = [note_on(0, 60, 1.0)];
    for probe in Probe::ALL {
        let (_, tap) = run(busy(), &events, 24_000, 128, probe);
        assert!(peak(&tap) > 1e-4, "{probe:?} bleibt stumm: {}", peak(&tap));
    }
}

#[test]
fn the_osc_probe_shows_the_oscillator_at_its_level_without_the_resonator_scaling() {
    let p = VoiceParams {
        patch: cells(&[(Src::Osc, Dst::Out), (Src::Osc, Dst::Res)]),
        modules: modules(false, true, false, false, true),
        osc: OscParams { wave: Wave::Sine, level: 1.0, tune_semitones: 0.0 },
        ..base()
    };
    let (_, tap) = run(p, &[note_on(0, 69, 1.0)], 24_000, 128, Probe::Osc);
    let top = peak(&tap[4_800..]);
    assert!((0.98..=1.02).contains(&top), "Spitze {top}");
}

#[test]
fn a_silent_voice_probes_zero() {
    let (_, tap) = run(busy(), &[], 4_800, 128, Probe::Res);
    assert!(tap.iter().all(|v| *v == 0.0));
    // Nach dem Einschlafen ebenfalls: Note, loslassen, drei Sekunden.
    let p = VoiceParams { patch: cells(&[(Src::Exc, Dst::Res), (Src::Res, Dst::Out)]), ..base() };
    let (_, tap) = run(p, &[note_on(0, 60, 1.0), note_off(2_000, 60)], 144_000, 128, Probe::Res);
    assert!(peak(&tap[..4_000]) > 0.0);
    assert!(tap[120_000..].iter().all(|v| *v == 0.0), "nach dem Einschlafen bleibt der Messpunkt 0");
}

#[test]
fn probe_indices_round_trip_and_unknown_values_fall_back_to_out() {
    for probe in Probe::ALL {
        assert_eq!(Probe::from_index(probe.index()), probe);
    }
    assert_eq!(Probe::from_index(6), Probe::Out);
    assert_eq!(Probe::from_index(u32::MAX), Probe::Out);
    assert_eq!(Probe::ALL.len(), 6);
}
