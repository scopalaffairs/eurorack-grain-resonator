mod common;
use ergr_dsp_core::params::*;
use ergr_dsp_core::patch::{Dst, Patch, Src};
use ergr_plugin::params::{voice_params, ErgrParams, ParamValues, DEFAULT_SAMPLE_CHOICE};
use nice_plug::prelude::*;

#[test]
fn defaults_equal_the_core_defaults() {
    let params = ErgrParams::default();
    assert_eq!(params.voice_params(), VoiceParams::default());
    assert_eq!(params.voice_params().grains.level, 0.0, "Grains sind standardmäßig aus");
    assert_eq!(*params.sample_choice.lock().unwrap(), DEFAULT_SAMPLE_CHOICE);
}

#[test]
fn every_field_lands_in_the_matching_core_slot() {
    // Lauter verschiedene Werte, damit vertauschte Felder auffallen.
    let v = ParamValues {
        material: 0.11,
        brightness: 0.12,
        decay_s: 1.3,
        release_s: 0.14,
        tune_semitones: -1.5,
        level: 0.16,
        impulse: 0.17,
        noise: 0.18,
        noise_decay_ms: 19.0,
        noise_sustain: 0.21,
        grain_level: 0.22,
        grain_position: 0.23,
        grain_size_ms: 24.0,
        grain_density: 25.0,
        grain_jitter: 0.26,
        grain_rate_semitones: -2.7,
        grain_key_follow: 0.28,
        grain_root_note: 29,
        memory_amount: 0.31,
        memory_order: 0.32,
        memory_freeze: true,
        memory_time_s: 0.34,
        exc_on: false,
        osc_on: true,
        grn_on: false,
        mem_on: false,
        res_on: true,
        osc_wave: Wave::Pulse,
        osc_level: 0.33,
        osc_tune_semitones: -5.5,
        patch: 0x0002_0104,
    };
    let p = voice_params(&v);
    assert_eq!((p.material, p.brightness, p.decay_s, p.release_s, p.tune_semitones, p.level), (0.11, 0.12, 1.3, 0.14, -1.5, 0.16));
    assert_eq!((p.excite.impulse, p.excite.noise, p.excite.noise_decay_ms, p.excite.noise_sustain), (0.17, 0.18, 19.0, 0.21));
    let g = p.grains;
    assert_eq!((g.level, g.position, g.size_ms, g.density, g.jitter), (0.22, 0.23, 24.0, 25.0, 0.26));
    assert_eq!((g.rate_semitones, g.key_follow, g.root_note), (-2.7, 0.28, 29));
    assert_eq!((p.memory.amount, p.memory.order, p.memory.freeze, p.memory.time_s), (0.31, 0.32, true, 0.34));
    assert_eq!((p.modules.exc, p.modules.osc, p.modules.grn, p.modules.mem, p.modules.res), (false, true, false, false, true));
    assert_eq!((p.osc.wave, p.osc.level, p.osc.tune_semitones), (Wave::Pulse, 0.33, -5.5));
    assert_eq!(p.patch.bits(), 0x0002_0104);
}

#[test]
fn the_root_note_is_clamped_to_the_midi_range() {
    let mut v = ErgrParams::default().values();
    v.grain_root_note = -5;
    assert_eq!(voice_params(&v).grains.root_note, 0);
    v.grain_root_note = 500;
    assert_eq!(voice_params(&v).grains.root_note, 127);
}

#[test]
fn parameter_ranges_equal_the_core_ranges() {
    let p = ErgrParams::default();
    let close = |a: f32, b: f32, what: &str| assert!((a - b).abs() < 1e-3 * b.abs().max(1.0), "{what}: {a} gegen {b}");
    for (param, lo, hi, what) in [
        (&p.material, 0.0, 1.0, "material"),
        (&p.brightness, 0.0, 1.0, "brightness"),
        (&p.decay, DECAY_MIN_S, DECAY_MAX_S, "decay"),
        (&p.release, RELEASE_MIN_S, RELEASE_MAX_S, "release"),
        (&p.tune, -TUNE_MAX_SEMITONES, TUNE_MAX_SEMITONES, "tune"),
        (&p.level, 0.0, 1.0, "level"),
        (&p.impulse, 0.0, 1.0, "impulse"),
        (&p.noise, 0.0, 1.0, "noise"),
        (&p.noise_decay, NOISE_DECAY_MIN_MS, NOISE_DECAY_MAX_MS, "noise_decay"),
        (&p.noise_sustain, 0.0, 1.0, "noise_sustain"),
        (&p.grain_level, 0.0, 1.0, "grain_level"),
        (&p.grain_position, 0.0, 1.0, "grain_position"),
        (&p.grain_size, GRAIN_SIZE_MIN_MS, GRAIN_SIZE_MAX_MS, "grain_size"),
        (&p.grain_density, GRAIN_DENSITY_MIN, GRAIN_DENSITY_MAX, "grain_density"),
        (&p.grain_jitter, 0.0, 1.0, "grain_jitter"),
        (&p.grain_rate, -GRAIN_RATE_MAX_SEMITONES, GRAIN_RATE_MAX_SEMITONES, "grain_rate"),
        (&p.grain_key_follow, 0.0, 1.0, "grain_key_follow"),
        (&p.memory, 0.0, 1.0, "memory"),
        (&p.order, 0.0, 1.0, "order"),
        (&p.memory_time, MEMORY_TIME_MIN_S, MEMORY_TIME_MAX_S, "memory_time"),
        (&p.osc_level, 0.0, 1.0, "osc_level"),
        (&p.osc_tune, -OSC_TUNE_MAX_SEMITONES, OSC_TUNE_MAX_SEMITONES, "osc_tune"),
    ] {
        close(param.preview_plain(0.0), lo, what);
        close(param.preview_plain(1.0), hi, what);
    }
    assert_eq!((p.grain_root.preview_plain(0.0), p.grain_root.preview_plain(1.0)), (0, 127));
}

#[test]
fn parameter_ids_are_stable_unique_and_complete() {
    let ids: Vec<String> = ErgrParams::default().param_map().into_iter().map(|(id, _, _)| id).collect();
    let expected = [
        "material", "brightness", "decay", "release", "tune", "level", "impulse", "noise", "noise_decay", "noise_sustain",
        "grain_level", "grain_position", "grain_size", "grain_density", "grain_jitter", "grain_rate", "grain_key_follow", "grain_root",
        "memory", "order", "freeze", "memory_time", "exc_on", "osc_on", "grn_on", "mem_on", "res_on", "osc_wave", "osc_level", "osc_tune",
    ];
    assert_eq!(ids, expected);
    let mut sorted = ids.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), 30);
}

#[test]
fn the_sample_choice_survives_a_save_and_load_round_trip() {
    let params = ErgrParams::default();
    *params.sample_choice.lock().unwrap() = "file:kick drum.wav".to_string();
    let saved = params.serialize_fields();
    assert!(saved.contains_key("sample_choice"));
    let restored = ErgrParams::default();
    restored.deserialize_fields(&saved);
    assert_eq!(*restored.sample_choice.lock().unwrap(), "file:kick drum.wav");
    // Ein alter Zustand ohne den Schlüssel lässt die Standardauswahl stehen.
    let fresh = ErgrParams::default();
    fresh.deserialize_fields(&Default::default());
    assert_eq!(*fresh.sample_choice.lock().unwrap(), DEFAULT_SAMPLE_CHOICE);
}

#[test]
fn the_memory_defaults_are_off_and_freeze_is_a_switch_that_starts_off() {
    let p = ErgrParams::default();
    assert_eq!((p.memory.value(), p.order.value(), p.freeze.value()), (0.0, 0.5, false));
    assert_eq!(p.voice_params().memory, MemoryParams::default());
    let mut v = p.values();
    v.memory_freeze = true;
    assert!(voice_params(&v).memory.freeze);
}

#[test]
fn the_module_defaults_keep_old_projects_sounding_the_same() {
    let p = ErgrParams::default();
    assert_eq!((p.exc_on.value(), p.osc_on.value(), p.grn_on.value(), p.mem_on.value(), p.res_on.value()), (true, false, true, true, true));
    assert_eq!(p.voice_params().patch, Patch::DEFAULT);
}

#[test]
fn the_patch_survives_a_save_and_load_round_trip_and_a_missing_key_means_the_default() {
    use std::sync::atomic::Ordering;
    let params = ErgrParams::default();
    let changed = Patch::DEFAULT.with(Src::Osc, Dst::Out, true).bits();
    params.patch.store(changed, Ordering::Relaxed);
    let saved = params.serialize_fields();
    assert!(saved.contains_key("patch"));
    let restored = ErgrParams::default();
    restored.deserialize_fields(&saved);
    assert_eq!(restored.patch.load(Ordering::Relaxed), changed);
    let fresh = ErgrParams::default();
    fresh.deserialize_fields(&Default::default());
    assert_eq!(fresh.patch.load(Ordering::Relaxed), Patch::DEFAULT.bits());
}

#[test]
fn unknown_patch_bits_from_a_foreign_state_are_dropped_on_the_way_to_the_core() {
    let mut v = ErgrParams::default().values();
    v.patch = u32::MAX;
    assert_eq!(voice_params(&v).patch, Patch::from_bits(u32::MAX));
    assert_eq!(voice_params(&v).patch.bits(), 0x001F_1F1F);
}

#[test]
fn every_slider_shows_a_short_number_whatever_its_position() {
    // Vorher: "0.092950076 s", "110.3765 ms", "1.7355675 /s" neben "0.14" (Rückmeldung vom 6. November 2026).
    let p = ErgrParams::default();
    for x in [0.0f32, 0.123_456_7, 0.37, 0.5, 0.987_654, 1.0] {
        let all = [
            ("material", p.material.normalized_value_to_string(x, false)),
            ("brightness", p.brightness.normalized_value_to_string(x, false)),
            ("decay", p.decay.normalized_value_to_string(x, false)),
            ("release", p.release.normalized_value_to_string(x, false)),
            ("tune", p.tune.normalized_value_to_string(x, false)),
            ("level", p.level.normalized_value_to_string(x, false)),
            ("impulse", p.impulse.normalized_value_to_string(x, false)),
            ("noise", p.noise.normalized_value_to_string(x, false)),
            ("noise_decay", p.noise_decay.normalized_value_to_string(x, false)),
            ("noise_sustain", p.noise_sustain.normalized_value_to_string(x, false)),
            ("grain_level", p.grain_level.normalized_value_to_string(x, false)),
            ("grain_position", p.grain_position.normalized_value_to_string(x, false)),
            ("grain_size", p.grain_size.normalized_value_to_string(x, false)),
            ("grain_density", p.grain_density.normalized_value_to_string(x, false)),
            ("grain_jitter", p.grain_jitter.normalized_value_to_string(x, false)),
            ("grain_rate", p.grain_rate.normalized_value_to_string(x, false)),
            ("grain_key_follow", p.grain_key_follow.normalized_value_to_string(x, false)),
            ("memory", p.memory.normalized_value_to_string(x, false)),
            ("order", p.order.normalized_value_to_string(x, false)),
            ("memory_time", p.memory_time.normalized_value_to_string(x, false)),
            ("osc_level", p.osc_level.normalized_value_to_string(x, false)),
            ("osc_tune", p.osc_tune.normalized_value_to_string(x, false)),
        ];
        for (name, text) in all {
            let decimals = text.split_once('.').map_or(0, |(_, frac)| frac.len());
            assert!(decimals <= 3 && text.len() <= 8, "{name} bei {x}: \"{text}\"");
        }
    }
}

#[test]
fn the_probe_is_a_saved_state_not_a_parameter() {
    use ergr_dsp_core::patch::Probe;
    use std::sync::atomic::Ordering;
    let params = ErgrParams::default();
    assert_eq!(params.probe.load(Ordering::Relaxed), Probe::Out.index(), "Standard: der Ausgang");
    assert_eq!(params.param_map().len(), 30, "der Messpunkt ist kein Parameter");
    params.probe.store(Probe::Res.index(), Ordering::Relaxed);
    let saved = params.serialize_fields();
    assert!(saved.contains_key("probe"));
    let restored = ErgrParams::default();
    restored.deserialize_fields(&saved);
    assert_eq!(restored.probe.load(Ordering::Relaxed), Probe::Res.index());
    // Ein alter Zustand ohne den Schlüssel lässt den Ausgang stehen.
    let fresh = ErgrParams::default();
    fresh.deserialize_fields(&Default::default());
    assert_eq!(fresh.probe.load(Ordering::Relaxed), Probe::Out.index());
}

