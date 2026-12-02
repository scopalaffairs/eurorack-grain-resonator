//! Werkspresets (docs/design.md, Abschnitt 19.3): jede Datei in `presets/` parst, rendert endlich, liegt in einem
//! vernünftigen Pegelbereich und lässt die Stimme nach der letzten Note einschlafen.
use ergr_render::scene::{parse_sound, render_sound};
use std::path::PathBuf;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../presets")
}

#[test]
fn every_preset_parses_renders_finite_and_sits_in_a_sane_level_range() {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("txt") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let sound = parse_sound(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let (audio, silent) = render_sound(&sound, 64).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let peak = audio.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        println!("{}: Spitze {peak:.3}", path.file_stem().unwrap().to_string_lossy());
        assert!(audio.iter().all(|v| v.is_finite()), "{}", path.display());
        // Wächter gegen "zu laut" (Rückmeldung vom 6. November 2026): unter dem Limiter-Knie und hörbar.
        assert!(peak > 0.05 && peak <= 0.8, "{}: Spitze {peak}", path.display());
        assert!(silent, "{}: die Stimme schläft nach der letzten Note nicht ein", path.display());
        names.push(path.file_stem().unwrap().to_string_lossy().into_owned());
    }
    names.sort();
    assert_eq!(names, ["bell", "grain_cloud", "init", "memory_drone", "osc_bowed", "osc_dry", "pluck", "self_ring"]);
}
