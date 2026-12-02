//! Werkspresets im Plugin (docs/design.md, Abschnitt 19.3).
use ergr_dsp_core::params::VoiceParams;
use ergr_plugin::params::{values_from_voice, voice_params};
use ergr_plugin::presets::{choice, sound, FACTORY};
use ergr_render::scene::SampleSource;
use std::path::PathBuf;

#[test]
fn the_factory_list_matches_the_files_and_every_entry_parses() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../presets");
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("txt"))
        .map(|e| e.path().file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    files.sort();
    let mut listed: Vec<&str> = FACTORY.iter().map(|p| p.file).collect();
    listed.sort();
    assert_eq!(files, listed);
    for p in FACTORY {
        sound(p).unwrap_or_else(|e| panic!("{}: {e}", p.file));
    }
}

#[test]
fn the_names_are_unique_and_init_comes_first_and_is_the_default() {
    let mut names: Vec<&str> = FACTORY.iter().map(|p| p.name).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), FACTORY.len());
    assert_eq!(FACTORY[0].file, "init");
    assert_eq!(sound(&FACTORY[0]).unwrap().voice, VoiceParams::default());
}

#[test]
fn the_raw_values_round_trip_through_the_plugin_mapping() {
    for p in FACTORY {
        let s = sound(p).unwrap();
        assert_eq!(voice_params(&values_from_voice(&s.voice)), s.voice, "{}", p.file);
    }
}

#[test]
fn only_synth_samples_are_allowed_in_factory_presets_and_the_choice_string_is_valid() {
    for p in FACTORY {
        let s = sound(p).unwrap();
        assert!(!matches!(s.sample, Some(SampleSource::File(_))), "{}", p.file);
        assert!(ergr_plugin::samples::SampleChoice::parse(&choice(&s)).is_some(), "{}", p.file);
    }
    let cloud = FACTORY.iter().find(|p| p.file == "grain_cloud").unwrap();
    assert_eq!(choice(&sound(cloud).unwrap()), "synth:noise");
}
