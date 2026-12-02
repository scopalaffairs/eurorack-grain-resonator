//! Auswahl und Laden der Grain-Quelle (docs/design.md, Abschnitt 16.1 und 16.4). Host-unabhängig.

use ergr_sample::synth::{synth_sample, SynthKind};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// So viele WAV-Dateien listet das Dropdown höchstens.
pub const MAX_LISTED: usize = 500;

/// Auswahl der Grain-Quelle. Gespeichert wird `encode()`, nicht das Audio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SampleChoice {
    Synth(SynthKind),
    /// Dateiname (ohne Pfad) im Sample-Ordner.
    File(String),
}

/// Dateinamen aus dem Zustand sind Eingaben von außen: keine Pfadtrenner, nicht `.` oder `..`.
pub fn valid_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', '\0'])
}

impl SampleChoice {
    pub fn parse(text: &str) -> Option<SampleChoice> {
        if let Some(name) = text.strip_prefix("synth:") {
            return SynthKind::from_name(name).map(SampleChoice::Synth);
        }
        let name = text.strip_prefix("file:")?;
        valid_file_name(name).then(|| SampleChoice::File(name.to_string()))
    }

    pub fn encode(&self) -> String {
        match self {
            SampleChoice::Synth(kind) => format!("synth:{}", kind.name()),
            SampleChoice::File(name) => format!("file:{name}"),
        }
    }

    pub fn label(&self) -> String {
        match self {
            SampleChoice::Synth(kind) => format!("Synthese: {}", kind.name()),
            SampleChoice::File(name) => name.clone(),
        }
    }
}

/// `~/Documents/Eurorack Grain Resonator/Samples`; `None`, wenn `HOME` fehlt.
pub fn samples_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Documents").join("Eurorack Grain Resonator").join("Samples"))
}

/// Dateinamen der `.wav`-Dateien direkt im Ordner (keine Unterordner), ohne Beachtung der
/// Groß-/Kleinschreibung sortiert, höchstens `MAX_LISTED`. Ein fehlender Ordner ergibt eine leere Liste.
pub fn list_wav_files(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_file())
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("wav")))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| valid_file_name(n))
        .collect();
    names.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)));
    names.truncate(MAX_LISTED);
    names
}

/// Alle wählbaren Quellen: zuerst die Synthesesamples, dann die Dateien des Ordners.
pub fn all_choices(dir: Option<&Path>) -> Vec<SampleChoice> {
    let mut choices: Vec<SampleChoice> = SynthKind::ALL.iter().map(|k| SampleChoice::Synth(*k)).collect();
    if let Some(dir) = dir {
        choices.extend(list_wav_files(dir).into_iter().map(SampleChoice::File));
    }
    choices
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoadedAudio {
    pub data: Vec<f32>,
    /// Für die Statuszeile, z. B. `kick.wav, 1.2 s`.
    pub description: String,
}

/// Lädt die Auswahl (Text aus dem Zustand) in der Samplerate `rate`.
pub fn load_choice(text: &str, dir: Option<&Path>, rate: f32) -> Result<LoadedAudio, String> {
    if !(rate.is_finite() && (1_000.0..=768_000.0).contains(&rate)) {
        return Err(format!("Samplerate {rate} Hz wird nicht unterstützt"));
    }
    let choice = SampleChoice::parse(text).ok_or_else(|| format!("unbekannte Auswahl \"{text}\""))?;
    let data = match &choice {
        SampleChoice::Synth(kind) => synth_sample(*kind, rate),
        SampleChoice::File(name) => {
            let dir = dir.ok_or_else(|| "kein Sample-Ordner verfügbar (HOME fehlt)".to_string())?;
            ergr_sample::load(&dir.join(name), rate)
                .map_err(|e| format!("{name}: {e}"))?
                .data
        }
    };
    let description = format!("{}, {:.1} s", choice.label(), data.len() as f32 / rate);
    Ok(LoadedAudio { data, description })
}

/// Hash der gespeicherten Auswahl, um im Audiothread ohne Allokation zu erkennen, dass sich der Text
/// geändert hat (z. B. nach dem Laden eines Projekts). `DefaultHasher::new()` ist deterministisch.
pub fn choice_hash(text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

/// Legt den Sample-Ordner samt Elternordnern an, falls er fehlt.
pub fn ensure_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)
}
