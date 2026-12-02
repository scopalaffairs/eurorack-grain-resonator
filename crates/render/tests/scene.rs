use ergr_dsp_core::engine::EventKind;
use ergr_render::scene::{parse_scene, render_scene, SampleSource, Scene};
use ergr_sample::synth::SynthKind;

const FULL: &str = "
# Beispielszene
sample = synth:noise           # Kommentar am Zeilenende
seconds = 4
rate = 44100
seed = 0
material = 0.5
brightness = 0.25
decay_s = 2.5
release_s = 0.5
tune_semitones = -3
level = 0.4
excite.impulse = 0.3
excite.noise = 0.2
excite.noise_decay_ms = 12
excite.noise_sustain = 0.1
grain.level = 0.9
grain.position = 0.25
grain.size_ms = 80
grain.density = 33
grain.jitter = 0.6
grain.rate_semitones = 7
grain.key_follow = 0.5
grain.root_note = 48
note = 0.0 1.5 60 0.9
note = 2.0 1.0 64 0.5
";

fn fail(text: &str) -> (usize, String) {
    let e = parse_scene(text).unwrap_err();
    (e.line, e.message)
}

#[test]
fn parses_every_key_with_comments_and_blank_lines() {
    let s = parse_scene(FULL).unwrap();
    assert_eq!(s.sample, Some(SampleSource::Synth(SynthKind::Noise)));
    assert_eq!((s.seconds, s.rate, s.seed), (4.0, 44_100.0, 0));
    let v = s.voice;
    assert_eq!((v.material, v.brightness, v.decay_s, v.release_s, v.tune_semitones, v.level), (0.5, 0.25, 2.5, 0.5, -3.0, 0.4));
    assert_eq!((v.excite.impulse, v.excite.noise, v.excite.noise_decay_ms, v.excite.noise_sustain), (0.3, 0.2, 12.0, 0.1));
    let g = v.grains;
    assert_eq!((g.level, g.position, g.size_ms, g.density, g.jitter), (0.9, 0.25, 80.0, 33.0, 0.6));
    assert_eq!((g.rate_semitones, g.key_follow, g.root_note), (7.0, 0.5, 48));
    assert_eq!(s.events.len(), 4);
    assert_eq!(s.events[0].kind, EventKind::NoteOn { note: 60, velocity: 0.9 });
    assert_eq!(s.events[1].seconds, 1.5);
    assert_eq!(s.events[1].kind, EventKind::NoteOff { note: 60 });
}

#[test]
fn defaults_and_the_derived_length_apply_when_keys_are_missing() {
    let s = parse_scene("note = 0.5 2 60 1").unwrap();
    assert_eq!((s.rate, s.seed, s.sample), (48_000.0, 1, None));
    assert_eq!(s.seconds, 4.5, "Ende der letzten Note plus 2 s");
    assert_eq!(s.voice, ergr_dsp_core::params::VoiceParams::default());
}

#[test]
fn file_samples_and_all_synth_names_are_recognised() {
    let s = parse_scene("sample = /tmp/some dir/x.wav\nnote = 0 1 60 1").unwrap();
    assert_eq!(s.sample, Some(SampleSource::File("/tmp/some dir/x.wav".into())));
    for (name, kind) in [("noise", SynthKind::Noise), ("click", SynthKind::Click), ("sine", SynthKind::Sine)] {
        let s = parse_scene(&format!("sample = synth:{name}\nnote = 0 1 60 1")).unwrap();
        assert_eq!(s.sample, Some(SampleSource::Synth(kind)));
    }
}

#[test]
fn seed_accepts_zero_and_the_full_u64_range() {
    assert_eq!(parse_scene("seed = 0\nnote = 0 1 60 1").unwrap().seed, 0);
    assert_eq!(parse_scene("seed = 18446744073709551615\nnote = 0 1 60 1").unwrap().seed, u64::MAX);
    for bad in ["-1", "1.5", "abc", "18446744073709551616"] {
        let (line, msg) = fail(&format!("note = 0 1 60 1\nseed = {bad}"));
        assert_eq!(line, 2, "{bad}");
        assert!(msg.contains("seed"), "{msg}");
    }
}

#[test]
fn errors_name_the_line_and_the_reason() {
    let (line, msg) = fail("note = 0 1 60 1\nmaterial = 0.5\nbogus = 1");
    assert_eq!(line, 3);
    assert!(msg.contains("unbekannter Schlüssel") && msg.contains("bogus"), "{msg}");
    let (line, msg) = fail("# erste Zeile\nmaterial 0.5");
    assert_eq!(line, 2);
    assert!(msg.contains("schlüssel = wert"), "{msg}");
    let (line, msg) = fail("\n\nmaterial =");
    assert_eq!(line, 3);
    assert!(msg.contains("Wert fehlt"), "{msg}");
    let (line, msg) = fail("material = 0.1\nmaterial = 0.2");
    assert_eq!(line, 2);
    assert!(msg.contains("doppelter Schlüssel"), "{msg}");
    let (_, msg) = fail("sample = synth:violin\nnote = 0 1 60 1");
    assert!(msg.contains("violin") && msg.contains("noise"), "{msg}");
}

#[test]
fn numbers_must_be_finite_and_inside_the_parameter_ranges() {
    for (line_text, key) in [
        ("material = 1.5", "material"),
        ("decay_s = 0.001", "decay_s"),
        ("decay_s = 11", "decay_s"),
        ("tune_semitones = 25", "tune_semitones"),
        ("grain.size_ms = 4", "grain.size_ms"),
        ("grain.density = 0", "grain.density"),
        ("grain.density = 101", "grain.density"),
        ("grain.root_note = 128", "grain.root_note"),
        ("grain.rate_semitones = -25", "grain.rate_semitones"),
        ("rate = 100", "rate"),
        ("rate = 1000000", "rate"),
        ("level = abc", "level"),
        ("level = NaN", "level"),
        ("level = inf", "level"),
    ] {
        let (line, msg) = fail(&format!("note = 0 1 60 1\n{line_text}"));
        assert_eq!(line, 2, "{line_text}");
        assert!(msg.contains(key), "{line_text}: {msg}");
    }
}

#[test]
fn note_lines_are_validated() {
    for (text, hint) in [
        ("note = 0 1 60", "vier Zahlen"),
        ("note = 0 1 60 1 5", "vier Zahlen"),
        ("note = 0 0 60 1", "Länge"),
        ("note = -1 1 60 1", "Start"),
        ("note = 0 1 128 1", "Notennummer"),
        ("note = 0 1 60.5 1", "ganze Zahl"),
        ("note = 0 1 60 2", "Velocity"),
    ] {
        let (line, msg) = fail(text);
        assert_eq!(line, 1, "{text}");
        assert!(msg.contains(hint), "{text}: {msg}");
    }
}

#[test]
fn a_scene_needs_a_note_and_a_sample_when_grains_are_on() {
    let (line, msg) = fail("material = 0.5");
    assert_eq!(line, 0);
    assert!(msg.contains("keine Note"), "{msg}");
    let (line, msg) = fail("grain.level = 1\nnote = 0 1 60 1");
    assert_eq!(line, 0);
    assert!(msg.contains("sample"), "{msg}");
    assert!(parse_scene("grain.level = 0\nnote = 0 1 60 1").is_ok(), "ohne Grains braucht es kein Sample");
}

#[test]
fn events_are_sorted_by_time_and_error_display_includes_the_line() {
    let s = parse_scene("note = 2 1 64 1\nnote = 0 1 60 1").unwrap();
    assert!(s.events.windows(2).all(|w| w[0].seconds <= w[1].seconds));
    let e = parse_scene("x = 1").unwrap_err();
    assert!(e.to_string().starts_with("Zeile 1: "), "{e}");
}

fn scene_with(grain_level: f32) -> Scene {
    parse_scene(&format!(
        "sample = synth:noise\nrate = 44100\nseconds = 1\nexcite.impulse = 0\ngrain.level = {grain_level}\ngrain.density = 40\nnote = 0 0.6 57 1"
    ))
    .unwrap()
}

#[test]
fn rendering_a_scene_is_reproducible_and_independent_of_the_block_size() {
    let s = scene_with(1.0);
    let a = render_scene(&s, 64).unwrap();
    assert_eq!(a.len(), 44_100);
    assert_eq!(a, render_scene(&s, 64).unwrap());
    assert_eq!(a, render_scene(&s, 1_000).unwrap());
    assert!(a.iter().all(|v| v.is_finite()) && a.iter().any(|v| v.abs() > 0.01));
    // Ohne Grains und ohne Impuls bleibt die Szene still, mit Grains klingt sie.
    assert!(render_scene(&scene_with(0.0), 64).unwrap().iter().all(|v| *v == 0.0));
}

#[test]
fn a_missing_sample_file_is_reported_with_its_path() {
    let s = parse_scene("sample = /nonexistent/nowhere.wav\ngrain.level = 1\nnote = 0 1 60 1").unwrap();
    let msg = render_scene(&s, 64).unwrap_err();
    assert!(msg.contains("nowhere.wav"), "{msg}");
}

#[test]
fn parses_the_memory_keys_and_the_clear_events() {
    let s = parse_scene("memory.amount = 0.7\nmemory.order = 0.25\nmemory.freeze = on\nmemory.time = 0.4\nnote = 0 1 60 1\nclear = 1.5\nclear = 0.5").unwrap();
    let m = s.voice.memory;
    assert_eq!((m.amount, m.order, m.freeze, m.time_s), (0.7, 0.25, true, 0.4));
    let clears: Vec<f32> = s.events.iter().filter(|e| e.kind == EventKind::ClearMemory).map(|e| e.seconds).collect();
    assert_eq!(clears, [0.5, 1.5], "mehrere clear-Zeilen sind erlaubt und zeitlich sortiert");
    assert_eq!(parse_scene("note = 0 1 60 1").unwrap().voice.memory, ergr_dsp_core::params::MemoryParams::default());
}

#[test]
fn memory_freeze_accepts_on_off_zero_and_one_only() {
    for (text, expected) in [("on", true), ("off", false), ("1", true), ("0", false)] {
        let s = parse_scene(&format!("note = 0 1 60 1\nmemory.freeze = {text}")).unwrap();
        assert_eq!(s.voice.memory.freeze, expected, "{text}");
    }
    for bad in ["maybe", "2", "true", "-1"] {
        let (line, msg) = fail(&format!("note = 0 1 60 1\nmemory.freeze = {bad}"));
        assert_eq!(line, 2, "{bad}");
        assert!(msg.contains("memory.freeze"), "{msg}");
    }
}

#[test]
fn memory_values_and_clear_lines_are_validated() {
    for (line_text, key) in [
        ("memory.amount = 1.5", "memory.amount"),
        ("memory.amount = -0.1", "memory.amount"),
        ("memory.order = 2", "memory.order"),
        ("memory.order = abc", "memory.order"),
        ("memory.time = 2.5", "memory.time"),
        ("memory.time = -0.1", "memory.time"),
        ("clear = -1", "clear"),
        ("clear = abc", "clear"),
        ("clear = 601", "clear"),
        ("memory.amount = 0.5\nmemory.amount = 0.6", "doppelter Schlüssel"),
    ] {
        let (line, msg) = fail(&format!("note = 0 1 60 1\n{line_text}"));
        assert!(line >= 2, "{line_text}");
        assert!(msg.contains(key), "{line_text}: {msg}");
    }
}

#[test]
fn a_scene_with_memory_is_reproducible_independent_of_the_block_size_and_sounds_different() {
    let text = |amount: f32| {
        format!("rate = 44100\nseconds = 3\nmemory.amount = {amount}\nmemory.order = 0.5\nnote = 0 0.5 57 1\nnote = 1.5 0.5 64 1\nclear = 2.5")
    };
    let with = parse_scene(&text(1.0)).unwrap();
    let a = render_scene(&with, 64).unwrap();
    assert_eq!(a, render_scene(&with, 64).unwrap());
    assert_eq!(a, render_scene(&with, 1_000).unwrap());
    assert!(a.iter().all(|v| v.is_finite()) && a.iter().any(|v| v.abs() > 0.01));
    let without = render_scene(&parse_scene(&text(0.0)).unwrap(), 64).unwrap();
    assert!(a != without, "mit Gedächtnis klingt die Szene anders");
}

#[test]
fn parses_modules_oscillator_and_patch() {
    use ergr_dsp_core::params::Wave;
    use ergr_dsp_core::patch::{Dst, Modules, Patch, Src};
    let s = parse_scene(
        "module.exc = off\nmodule.osc = on\nmodule.grn = 0\nmodule.mem = 1\nmodule.res = off\n\
         osc.wave = pulse\nosc.level = 0.4\nosc.tune = -7\npatch = osc>res, res>out, res>res\nnote = 0 1 60 1\n",
    )
    .unwrap();
    assert_eq!(s.voice.modules, Modules { exc: false, osc: true, grn: false, mem: true, res: false });
    assert_eq!((s.voice.osc.wave, s.voice.osc.level, s.voice.osc.tune_semitones), (Wave::Pulse, 0.4, -7.0));
    let want = Patch::EMPTY.with(Src::Osc, Dst::Res, true).with(Src::Res, Dst::Out, true).with(Src::Res, Dst::Res, true);
    assert_eq!(s.voice.patch, want);
}

#[test]
fn without_a_patch_line_the_default_patch_applies_and_none_empties_it() {
    use ergr_dsp_core::patch::Patch;
    assert_eq!(parse_scene("note = 0 1 60 1\n").unwrap().voice.patch, Patch::DEFAULT);
    assert_eq!(parse_scene("patch = none\nnote = 0 1 60 1\n").unwrap().voice.patch, Patch::EMPTY);
}

#[test]
fn bad_routing_lines_name_the_line_and_the_problem() {
    for (text, part) in [
        ("patch = foo>out\nnote = 0 1 60 1\n", "unbekannte Quelle"),
        ("patch = osc>foo\nnote = 0 1 60 1\n", "unbekanntes Ziel"),
        ("patch = osc out\nnote = 0 1 60 1\n", "quelle>ziel"),
        ("module.osc = maybe\nnote = 0 1 60 1\n", "weder on noch off"),
        ("osc.wave = tri\nnote = 0 1 60 1\n", "sine"),
        ("osc.level = 2\nnote = 0 1 60 1\n", "außerhalb"),
    ] {
        let (line, message) = fail(text);
        assert_eq!(line, 1, "{text}");
        assert!(message.contains(part), "{text}: {message}");
    }
}

#[test]
fn a_sound_has_no_notes_and_missing_keys_mean_the_defaults() {
    use ergr_dsp_core::params::VoiceParams;
    use ergr_render::scene::parse_sound;
    assert_eq!(parse_sound("").unwrap().voice, VoiceParams::default());
    assert_eq!(parse_sound("# nur Kommentar\n").unwrap().sample, None);
    let s = parse_sound("sample = synth:noise\nmaterial = 0.7\npatch = osc>out\nmodule.osc = on\n").unwrap();
    assert_eq!(s.sample, Some(SampleSource::Synth(SynthKind::Noise)));
    assert_eq!(s.voice.material, 0.7);
}

#[test]
fn scene_keys_are_an_error_in_a_sound() {
    use ergr_render::scene::parse_sound;
    for key in ["note = 0 1 60 1", "clear = 1", "seconds = 4", "rate = 48000", "seed = 3"] {
        let e = parse_sound(&format!("{key}\n")).unwrap_err();
        assert_eq!(e.line, 1, "{key}");
        assert!(e.message.contains("Szene"), "{key}: {}", e.message);
    }
}

#[test]
fn a_sound_with_grains_but_without_a_sample_is_an_error() {
    use ergr_render::scene::parse_sound;
    assert!(parse_sound("grain.level = 0.5\n").is_err());
}

#[test]
fn format_then_parse_returns_the_same_sound_for_every_factory_preset() {
    use ergr_render::scene::{format_sound, parse_sound};
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../presets");
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        let sound = parse_sound(&text).unwrap();
        let again = parse_sound(&format_sound(&sound).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(again, sound, "{}", path.display());
    }
}

#[test]
fn format_then_parse_is_exact_for_extreme_values() {
    use ergr_dsp_core::params::*;
    use ergr_dsp_core::patch::{Modules, Patch};
    use ergr_render::scene::{format_sound, parse_sound, Sound};
    for wave in [Wave::Sine, Wave::Triangle, Wave::Saw, Wave::Pulse] {
        let voice = VoiceParams {
            material: 0.123_456_79,
            brightness: 1.0,
            decay_s: DECAY_MAX_S,
            release_s: RELEASE_MIN_S,
            tune_semitones: -TUNE_MAX_SEMITONES,
            level: 0.333_333_34,
            excite: ExciteParams { impulse: 0.0, noise: 1.0, noise_decay_ms: NOISE_DECAY_MAX_MS, noise_sustain: 0.7 },
            grains: GrainParams {
                level: 1.0,
                position: 1.0,
                size_ms: GRAIN_SIZE_MIN_MS,
                density: GRAIN_DENSITY_MAX,
                jitter: 0.0,
                rate_semitones: GRAIN_RATE_MAX_SEMITONES,
                key_follow: 1.0,
                root_note: 127,
            },
            memory: MemoryParams { amount: 1.0, order: 0.0, freeze: true, time_s: MEMORY_TIME_MAX_S },
            osc: OscParams { wave, level: 0.01, tune_semitones: OSC_TUNE_MAX_SEMITONES },
            modules: Modules { exc: false, osc: true, grn: false, mem: true, res: false },
            patch: Patch::from_bits(u32::MAX),
        };
        for sample in [Some(SampleSource::Synth(SynthKind::Sine)), Some(SampleSource::File("kick drum.wav".into()))] {
            let sound = Sound { sample, voice };
            assert_eq!(parse_sound(&format_sound(&sound).unwrap()).unwrap(), sound, "{wave:?}");
        }
    }
    let empty = Sound { sample: None, voice: VoiceParams { patch: Patch::EMPTY, ..VoiceParams::default() } };
    assert_eq!(parse_sound(&format_sound(&empty).unwrap()).unwrap(), empty);
}

#[test]
fn a_sample_file_name_the_parser_would_misread_is_refused() {
    use ergr_dsp_core::params::VoiceParams;
    use ergr_render::scene::{format_sound, Sound};
    for name in ["a#b.wav", "a\nb.wav", " a.wav", "a.wav ", "tab\there.wav"] {
        let sound = Sound { sample: Some(SampleSource::File(name.into())), voice: VoiceParams::default() };
        assert!(format_sound(&sound).is_err(), "{name:?}");
    }
}
