//! Eigene Presets: Ordner, Namen, Speichern, Auflisten, Laden (docs/design.md, Abschnitt 20).
use ergr_dsp_core::params::VoiceParams;
use ergr_plugin::params::values_from_voice;
use ergr_plugin::presets::{choice, current_sound, list_user, load_user, presets_dir, save_user, user_exists, valid_preset_name, FACTORY};
use ergr_render::scene::format_sound;
use std::path::PathBuf;

/// Wegwerfordner je Test; `Drop` räumt auf, auch wenn ein Assert fehlschlägt.
struct Temp(PathBuf);

impl Temp {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("ergr-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Temp(root)
    }

    fn presets(&self) -> PathBuf {
        self.0.join("Presets")
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn good_names_pass_and_are_trimmed() {
    assert_eq!(valid_preset_name("  Mein Klang 2  ").unwrap(), "Mein Klang 2");
    for ok in ["a", "Glöckchen-3", "x_y.z", "Klang (neu)", &"a".repeat(48)] {
        assert!(valid_preset_name(ok).is_ok(), "{ok}");
    }
}

#[test]
fn bad_names_are_refused_with_a_reason() {
    for bad in ["", "   ", ".versteckt", "ende.", "a/b", "a\\b", "a:b", "a\nb", "a#b", "a=b", &"a".repeat(49)] {
        let e = valid_preset_name(bad).unwrap_err();
        assert!(!e.is_empty(), "{bad:?}");
    }
}

#[test]
fn factory_names_are_reserved_in_any_spelling() {
    for p in FACTORY {
        for spelling in [p.name.to_string(), p.name.to_uppercase(), p.file.to_string(), p.file.to_uppercase()] {
            assert!(valid_preset_name(&spelling).is_err(), "{spelling}");
        }
    }
}

#[test]
fn save_list_overwrite_and_a_missing_folder() {
    let t = Temp::new("a");
    let dir = t.presets();
    assert!(list_user(&dir).is_empty(), "fehlender Ordner = leere Liste");
    save_user(&dir, "Zwei", "material = 0.5\n").unwrap();
    save_user(&dir, "eins", "material = 0.1\n").unwrap();
    std::fs::write(dir.join("fremd.wav"), b"x").unwrap();
    std::fs::write(dir.join(".versteckt.txt"), b"x").unwrap();
    std::fs::write(dir.join("Init.txt"), b"x").unwrap();
    std::fs::create_dir(dir.join("Unterordner.txt")).unwrap();
    assert_eq!(list_user(&dir), ["eins", "Zwei"], "ohne Beachtung der Schreibweise sortiert, nur gültige Dateien");
    assert!(user_exists(&dir, "Zwei") && !user_exists(&dir, "Drei"));
    save_user(&dir, "Zwei", "material = 0.9\n").unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("Zwei.txt")).unwrap(), "material = 0.9\n");
    assert!(!dir.join("Zwei.txt.tmp").exists(), "keine halb geschriebene Datei bleibt");
    assert!(save_user(&dir, "../böse", "x").is_err());
    assert!(save_user(&dir, "Init", "x").is_err(), "Werkspresets lassen sich nie überschreiben");
}

#[test]
fn a_saved_sound_loads_back_identically_including_a_sample_file() {
    let t = Temp::new("b");
    let dir = t.presets();
    let mut v = VoiceParams::default();
    v.material = 0.77;
    v.osc.level = 0.123;
    let sound = current_sound(&values_from_voice(&v), "file:kick drum.wav");
    save_user(&dir, "Mit Sample", &format_sound(&sound).unwrap()).unwrap();
    let loaded = load_user(&dir, "Mit Sample").unwrap();
    assert_eq!(loaded, sound);
    assert_eq!(choice(&loaded), "file:kick drum.wav");
    assert_eq!(loaded.voice, v);
}

#[test]
fn a_broken_file_names_the_preset_and_the_line() {
    let t = Temp::new("c");
    let dir = t.presets();
    save_user(&dir, "Kaputt", "material = 7\n").unwrap();
    let e = load_user(&dir, "Kaputt").unwrap_err();
    assert!(e.contains("Kaputt") && e.contains("Zeile 1"), "{e}");
    assert!(load_user(&dir, "Gibtsnicht").is_err());
    assert!(load_user(&dir, "../x").is_err());
}

#[test]
fn the_preset_folder_sits_next_to_the_sample_folder() {
    if let Some(dir) = presets_dir() {
        assert!(dir.ends_with("Eurorack Grain Resonator/Presets"), "{}", dir.display());
    }
}
