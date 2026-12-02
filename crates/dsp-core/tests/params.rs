use ergr_dsp_core::params::*;
use ergr_dsp_core::patch::{Modules, Patch};

#[test]
fn defaults_lie_inside_their_own_ranges() {
    let p = VoiceParams::default();
    assert_eq!(p, p.sanitized());
}

#[test]
fn out_of_range_values_are_clamped() {
    let p = VoiceParams {
        material: 4.0,
        brightness: -1.0,
        decay_s: 99.0,
        release_s: 0.0,
        tune_semitones: -100.0,
        level: 7.0,
        excite: ExciteParams { impulse: 3.0, noise: -2.0, noise_decay_ms: 1e9, noise_sustain: 9.0 },
        grains: GrainParams::DEFAULT,
        memory: MemoryParams::DEFAULT,
        ..VoiceParams::default()
    }
    .sanitized();
    assert_eq!(p.material, 1.0);
    assert_eq!(p.brightness, 0.0);
    assert_eq!(p.decay_s, DECAY_MAX_S);
    assert_eq!(p.release_s, RELEASE_MIN_S);
    assert_eq!(p.tune_semitones, -TUNE_MAX_SEMITONES);
    assert_eq!(p.level, 1.0);
    assert_eq!(p.excite.impulse, 1.0);
    assert_eq!(p.excite.noise, 0.0);
    assert_eq!(p.excite.noise_decay_ms, NOISE_DECAY_MAX_MS);
    assert_eq!(p.excite.noise_sustain, 1.0);
}

#[test]
fn non_finite_values_fall_back_to_defaults() {
    let d = VoiceParams::default();
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let p = VoiceParams {
            material: bad,
            brightness: bad,
            decay_s: bad,
            release_s: bad,
            tune_semitones: bad,
            level: bad,
            excite: ExciteParams { impulse: bad, noise: bad, noise_decay_ms: bad, noise_sustain: bad },
            grains: GrainParams::DEFAULT,
            memory: MemoryParams::DEFAULT,
            ..VoiceParams::default()
        }
        .sanitized();
        assert_eq!(p, d, "{bad}");
    }
}

#[test]
fn grain_defaults_are_off_and_inside_their_ranges() {
    let g = GrainParams::default();
    assert_eq!(g.level, 0.0, "Grains sind standardmäßig aus");
    assert_eq!(g, g.sanitized());
    assert_eq!(VoiceParams::default().grains, g);
}

#[test]
fn grain_values_outside_the_ranges_are_clamped() {
    let g = GrainParams {
        level: 5.0,
        position: -1.0,
        size_ms: 1.0,
        density: 1_000.0,
        jitter: 7.0,
        rate_semitones: -99.0,
        key_follow: 2.0,
        root_note: 200,
    }
    .sanitized();
    assert_eq!(g.level, 1.0);
    assert_eq!(g.position, 0.0);
    assert_eq!(g.size_ms, GRAIN_SIZE_MIN_MS);
    assert_eq!(g.density, GRAIN_DENSITY_MAX);
    assert_eq!(g.jitter, 1.0);
    assert_eq!(g.rate_semitones, -GRAIN_RATE_MAX_SEMITONES);
    assert_eq!(g.key_follow, 1.0);
    assert_eq!(g.root_note, 127);
    let g = GrainParams { size_ms: 1e9, density: 0.0, ..GrainParams::DEFAULT }.sanitized();
    assert_eq!((g.size_ms, g.density), (GRAIN_SIZE_MAX_MS, GRAIN_DENSITY_MIN));
}

#[test]
fn non_finite_grain_values_fall_back_to_defaults_and_reach_the_voice_params() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let g = GrainParams {
            level: bad,
            position: bad,
            size_ms: bad,
            density: bad,
            jitter: bad,
            rate_semitones: bad,
            key_follow: bad,
            root_note: 60,
        };
        assert_eq!(g.sanitized(), GrainParams::DEFAULT, "{bad}");
        let v = VoiceParams { grains: g, ..VoiceParams::default() }.sanitized();
        assert_eq!(v.grains, GrainParams::DEFAULT, "{bad}");
    }
}

#[test]
fn memory_defaults_are_off_and_inside_their_ranges() {
    let m = MemoryParams::default();
    assert_eq!(m.amount, 0.0, "das Gedächtnis ist standardmäßig aus");
    assert_eq!(m.order, 0.5);
    assert!(!m.freeze);
    assert_eq!(m.time_s, 0.1, "Rückblick: kurz, damit auch kurze Noten das Gedächtnis hören");
    assert_eq!(m, m.sanitized());
    assert_eq!(VoiceParams::default().memory, m);
}

#[test]
fn memory_values_are_clamped_and_non_finite_values_fall_back() {
    let m = MemoryParams { amount: 3.0, order: -2.0, freeze: true, time_s: 9.0 }.sanitized();
    assert_eq!((m.amount, m.order, m.freeze, m.time_s), (1.0, 0.0, true, MEMORY_TIME_MAX_S));
    assert_eq!(MemoryParams { time_s: -1.0, ..MemoryParams::DEFAULT }.sanitized().time_s, MEMORY_TIME_MIN_S);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let m = MemoryParams { amount: bad, order: bad, freeze: false, time_s: bad }.sanitized();
        assert_eq!(m, MemoryParams::default(), "{bad}");
    }
}

#[test]
fn the_new_defaults_keep_the_old_signal_path() {
    let d = VoiceParams::default();
    assert_eq!(d.patch, Patch::DEFAULT);
    assert_eq!(d.modules, Modules::DEFAULT);
    assert_eq!(d.osc, OscParams { wave: Wave::Saw, level: 0.5, tune_semitones: 0.0 });
}

#[test]
fn oscillator_parameters_are_clamped_and_non_finite_values_fall_back() {
    let p = OscParams { wave: Wave::Pulse, level: 7.0, tune_semitones: -99.0 }.sanitized();
    assert_eq!((p.wave, p.level, p.tune_semitones), (Wave::Pulse, 1.0, -OSC_TUNE_MAX_SEMITONES));
    let q = OscParams { wave: Wave::Sine, level: f32::NAN, tune_semitones: f32::INFINITY }.sanitized();
    assert_eq!((q.level, q.tune_semitones), (0.5, 0.0));
}

#[test]
fn the_look_back_range_ends_where_the_ring_ends() {
    assert_eq!(MEMORY_TIME_MAX_S, ergr_dsp_core::memory::MEMORY_SECONDS);
}
