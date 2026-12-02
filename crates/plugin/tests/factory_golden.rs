//! Basislinie vor dem Interface-Umbau: Werkspresets und ein eigenes Preset ergeben über den echten Anwendungspfad
//! (`apply_sound` und ein Host, der Werte wirklich anwendet) dieselben Klangparameter, Routingbits und dieselbe Quelle
//! (docs/superpowers/specs/2026-11-07-grain-resonator-interface-design.md, Abnahme 3).
//! Neu erzeugen mit `ERGR_UPDATE_GOLDEN=1 cargo test -p ergr_plugin --test factory_golden`.
mod common;

use common::host::{Call, RecordingHost};
use ergr_plugin::params::ErgrParams;
use ergr_plugin::presets::{current_sound, load_user, save_user, sound, FACTORY};
use ergr_render::scene::{format_sound, Sound};
use nice_plug::prelude::*;
use std::path::PathBuf;
use std::sync::{Arc, PoisonError};

#[test]
fn the_recording_host_records_a_gesture_and_applies_it() {
    let p = ErgrParams::default();
    let (ctx, host) = RecordingHost::context();
    let setter = ctx.param_setter();
    setter.begin_set_parameter(&p.material);
    setter.set_parameter(&p.material, 0.25);
    setter.end_set_parameter(&p.material);
    let m = p.material.as_ptr();
    let n = p.material.preview_normalized(0.25);
    assert_eq!(host.calls(), vec![Call::Begin(m), Call::Set(m, n), Call::End(m)]);
    assert!((p.material.value() - 0.25).abs() < 1e-6, "der Testhost muss den Wert wirklich anwenden");
}

/// Ein frischer Editor auf frischen Parametern, ein Host, der anwendet; dann den Klang laden.
fn applied(sound: &Sound) -> String {
    let params = Arc::new(ErgrParams::default());
    let mut editor = common::editor::test_editor(params.clone());
    let (ctx, _host) = RecordingHost::context();
    editor.attach(ctx.clone());
    editor.apply_sound(&ctx.param_setter(), sound);
    let choice = params.sample_choice.lock().unwrap_or_else(PoisonError::into_inner).clone();
    format!("{:?} | {choice}", params.values())
}

fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name)
}

fn check_golden(name: &str, actual: &str) {
    let path = golden_path(name);
    if std::env::var_os("ERGR_UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (mit ERGR_UPDATE_GOLDEN=1 neu erzeugen)", path.display()));
    assert_eq!(actual, expected, "{name} weicht von der Basislinie ab");
}

#[test]
fn every_factory_preset_applies_the_same_values_routing_and_source() {
    let lines: String = FACTORY
        .iter()
        .map(|preset| format!("{} | {}\n", preset.name, applied(&sound(preset).unwrap())))
        .collect();
    assert_eq!(lines.lines().count(), FACTORY.len());
    check_golden("factory-presets.txt", &lines);
}

#[test]
fn a_user_preset_applies_the_same_and_its_text_is_unchanged() {
    let text = format_sound(&current_sound(&ErgrParams::default().values(), "synth:noise")).unwrap();
    let dir = common::temp_dir("golden-user-preset");
    save_user(&dir, "Golden", &text).unwrap();
    let loaded = load_user(&dir, "Golden").unwrap();
    check_golden("user-preset.txt", &format!("{text}\n---\n{}\n", applied(&loaded)));
}
