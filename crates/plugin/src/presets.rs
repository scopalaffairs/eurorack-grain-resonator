//! Werkspresets (docs/design.md, Abschnitt 19.3): vorgepatchte Klänge als Textdateien in `presets/`,
//! einkompiliert. Host-unabhängig; das Fenster setzt die Werte (`editor.rs`).

use crate::params::{voice_params, ParamValues, DEFAULT_SAMPLE_CHOICE};
use crate::samples::{samples_dir, valid_file_name, SampleChoice};
use ergr_render::scene::{parse_sound, SampleSource, SceneError, Sound};
use std::path::{Path, PathBuf};

pub struct Preset {
    /// Anzeigename in der Auswahlbox.
    pub name: &'static str,
    /// Dateiname ohne Endung in `presets/`.
    pub file: &'static str,
    pub text: &'static str,
}

macro_rules! preset {
    ($name:literal, $file:literal) => {
        Preset { name: $name, file: $file, text: include_str!(concat!("../../../presets/", $file, ".txt")) }
    };
}

/// Reihenfolge der Auswahlbox. `init` steht zuerst.
pub const FACTORY: &[Preset] = &[
    preset!("Init", "init"),
    preset!("Osc Dry", "osc_dry"),
    preset!("Osc Bowed", "osc_bowed"),
    preset!("Pluck", "pluck"),
    preset!("Bell", "bell"),
    preset!("Grain Cloud", "grain_cloud"),
    preset!("Memory Drone", "memory_drone"),
    preset!("Self Ring", "self_ring"),
];

pub fn sound(preset: &Preset) -> Result<Sound, SceneError> {
    parse_sound(preset.text)
}

/// Auswahlstring der Grain-Quelle für einen Klang; ohne Quelle gilt die Standardauswahl. Dateien sind in
/// Werkspresets nicht erlaubt (ein Preset darf nicht vom Ordner des Nutzers abhängen), das prüft ein Test; in
/// eigenen Presets steht der Dateiname im Sample-Ordner.
pub fn choice(sound: &Sound) -> String {
    match &sound.sample {
        Some(SampleSource::Synth(kind)) => SampleChoice::Synth(*kind).encode(),
        Some(SampleSource::File(path)) => match path.file_name().and_then(|n| n.to_str()) {
            Some(name) if valid_file_name(name) => SampleChoice::File(name.to_string()).encode(),
            _ => DEFAULT_SAMPLE_CHOICE.to_string(),
        },
        None => DEFAULT_SAMPLE_CHOICE.to_string(),
    }
}

/// So viele eigene Presets listet die Auswahlbox höchstens.
pub const MAX_USER_PRESETS: usize = 500;
const MAX_NAME_CHARS: usize = 48;

/// `~/Documents/Eurorack Grain Resonator/Presets`, neben dem Sample-Ordner; `None`, wenn `HOME` fehlt.
pub fn presets_dir() -> Option<PathBuf> {
    Some(samples_dir()?.parent()?.join("Presets"))
}

/// Prüft und bereinigt einen Presetnamen (docs/design.md, 20.1) und gibt den bereinigten Namen zurück.
pub fn valid_preset_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Name fehlt".to_string());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(format!("Name ist länger als {MAX_NAME_CHARS} Zeichen"));
    }
    if let Some(bad) = name.chars().find(|c| !(c.is_alphanumeric() || " -_.()".contains(*c))) {
        return Err(format!("Zeichen {bad:?} ist im Namen nicht erlaubt (Buchstaben, Ziffern, Leerzeichen und - _ . ( ))"));
    }
    if name.starts_with('.') || name.ends_with('.') {
        return Err("Name darf nicht mit einem Punkt beginnen oder enden".to_string());
    }
    let lower = name.to_lowercase();
    if FACTORY.iter().any(|p| p.name.to_lowercase() == lower || p.file.to_lowercase() == lower) {
        return Err(format!("\"{name}\" ist der Name eines Werkspresets"));
    }
    Ok(name.to_string())
}

fn file_for(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.txt"))
}

/// Namen der eigenen Presets: alle `*.txt` direkt im Ordner mit gültigem Namen, ohne Beachtung der Schreibweise
/// sortiert, höchstens `MAX_USER_PRESETS`. Ein fehlender Ordner ergibt eine leere Liste.
pub fn list_user(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_file())
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("txt")))
        .filter_map(|e| e.path().file_stem().and_then(|n| n.to_str()).map(str::to_string))
        .filter(|n| valid_preset_name(n).is_ok_and(|v| v == *n))
        .collect();
    names.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)));
    names.truncate(MAX_USER_PRESETS);
    names
}

pub fn user_exists(dir: &Path, name: &str) -> bool {
    file_for(dir, name).is_file()
}

/// Schreibt `text` als eigenes Preset. Zuerst in `<Name>.txt.tmp`, dann `rename`: Unter dem Namen liegt nie eine
/// halb geschriebene Datei. Legt den Ordner an, falls er fehlt.
pub fn save_user(dir: &Path, name: &str, text: &str) -> Result<(), String> {
    let name = valid_preset_name(name)?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let target = file_for(dir, &name);
    let tmp = dir.join(format!("{name}.txt.tmp"));
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", target.display())
    })
}

/// Liest ein eigenes Preset. Der Fehlertext nennt den Namen und bei einem Parserfehler die Zeile.
pub fn load_user(dir: &Path, name: &str) -> Result<Sound, String> {
    let name = valid_preset_name(name)?;
    let path = file_for(dir, &name);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{name}: {e}"))?;
    parse_sound(&text).map_err(|e| format!("{name}: {e}"))
}

/// Der aktuelle Klang: Rohwerte aller Parameter und die Auswahlstring der Grain-Quelle (`synth:...` oder
/// `file:<Name>`), als Klang zum Speichern.
pub fn current_sound(values: &ParamValues, choice: &str) -> Sound {
    let sample = match SampleChoice::parse(choice) {
        Some(SampleChoice::Synth(kind)) => Some(SampleSource::Synth(kind)),
        Some(SampleChoice::File(name)) => Some(SampleSource::File(PathBuf::from(name))),
        None => None,
    };
    Sound { sample, voice: voice_params(values) }
}
