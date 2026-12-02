//! Szenendatei für `ergr-render grains` (docs/design.md, Abschnitte 15.5 und 17.6): Zeilen `schlüssel = wert`.
//! `note` und `clear` dürfen mehrfach vorkommen. Routing (Etappe 5a): `module.exc|osc|grn|mem|res = on|off`,
//! `osc.wave|level|tune` und `patch = quelle>ziel, ...` (oder `none`; ohne die Zeile gilt der Standardpatch).

use ergr_sample::synth::{synth_sample, SynthKind};
use crate::SecEvent;
use ergr_dsp_core::engine::EventKind;
use ergr_dsp_core::grain::SampleView;
use ergr_dsp_core::params::*;
use ergr_dsp_core::patch::{Dst, Patch, Src};
use std::fmt;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum SampleSource {
    Synth(SynthKind),
    File(PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub sample: Option<SampleSource>,
    pub seconds: f32,
    pub rate: f32,
    pub seed: u64,
    pub voice: VoiceParams,
    pub events: Vec<SecEvent>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneError {
    /// 1-basierte Zeilennummer; 0 bei Fehlern, die keine Zeile betreffen.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for SceneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line > 0 {
            write!(f, "Zeile {}: {}", self.line, self.message)
        } else {
            write!(f, "{}", self.message)
        }
    }
}

impl std::error::Error for SceneError {}

fn err<T>(line: usize, message: impl Into<String>) -> Result<T, SceneError> {
    Err(SceneError { line, message: message.into() })
}

fn number(line: usize, key: &str, value: &str, lo: f32, hi: f32) -> Result<f32, SceneError> {
    let v: f32 = value
        .parse()
        .map_err(|_| SceneError { line, message: format!("{key}: \"{value}\" ist keine Zahl") })?;
    if !v.is_finite() {
        return err(line, format!("{key}: \"{value}\" ist nicht endlich"));
    }
    if v < lo || v > hi {
        return err(line, format!("{key}: {v} liegt außerhalb von {lo} bis {hi}"));
    }
    Ok(v)
}

fn on_off(line: usize, key: &str, value: &str) -> Result<bool, SceneError> {
    match value {
        "on" | "1" => Ok(true),
        "off" | "0" => Ok(false),
        _ => err(line, format!("{key}: \"{value}\" ist weder on noch off (auch 1 und 0 gelten)")),
    }
}

fn parse_patch(line: usize, value: &str) -> Result<Patch, SceneError> {
    if value == "none" {
        return Ok(Patch::EMPTY);
    }
    let mut patch = Patch::EMPTY;
    for cell in value.split(',') {
        let cell = cell.trim();
        let Some((s, d)) = cell.split_once('>') else {
            return err(line, format!("patch: \"{cell}\" erwartet quelle>ziel"));
        };
        let src = match s.trim() {
            "exc" => Src::Exc,
            "osc" => Src::Osc,
            "grn" => Src::Grn,
            "mem" => Src::Mem,
            "res" => Src::Res,
            other => return err(line, format!("patch: unbekannte Quelle \"{other}\" (exc, osc, grn, mem, res)")),
        };
        let dst = match d.trim() {
            "res" => Dst::Res,
            "mem" => Dst::Mem,
            "out" => Dst::Out,
            other => return err(line, format!("patch: unbekanntes Ziel \"{other}\" (res, mem, out)")),
        };
        patch = patch.with(src, dst, true);
    }
    Ok(patch)
}

/// Liest eine Szene. Kommentar ab `#`; unbekannte oder doppelte Schlüssel, fehlende Werte, ungültige
/// Zahlen und Werte außerhalb der Parameterbereiche ergeben einen Fehler mit Zeilennummer.
pub fn parse_scene(text: &str) -> Result<Scene, SceneError> {
    parse_text(text, false)
}

/// Ein vorgepatchter Klang: Quelle der Grains und alle Parameter, ohne Noten (docs/design.md, Abschnitt 19.3).
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub sample: Option<SampleSource>,
    pub voice: VoiceParams,
}

/// Liest einen Klang: dieselben Schlüssel wie eine Szene, aber ohne `note`, `clear`, `seconds`, `rate` und
/// `seed` (die gehören in eine Szene). Fehlende Schlüssel gelten als Standard.
pub fn parse_sound(text: &str) -> Result<Sound, SceneError> {
    let scene = parse_text(text, true)?;
    Ok(Sound { sample: scene.sample, voice: scene.voice })
}

fn put(out: &mut String, key: &str, value: impl fmt::Display) {
    out.push_str(&format!("{key} = {value}\n"));
}

fn on(flag: bool) -> &'static str {
    if flag { "on" } else { "off" }
}

/// Schreibt einen Klang als Preset-Datei, das Gegenstück zu `parse_sound` (docs/design.md, Abschnitt 20.2):
/// alle Schlüssel in fester Reihenfolge, Zahlen in der kürzesten Darstellung, die bitgleich zurückgelesen wird.
/// Werte außerhalb der Parameterbereiche, die `parse_sound` ablehnt, sind Sache des Aufrufers. Ein Dateiname der
/// Grain-Quelle, den der Parser falsch läse (`#` beginnt einen Kommentar, Steuerzeichen, Leerzeichen am Rand,
/// Vorsatz `synth:`), ergibt einen Fehler.
pub fn format_sound(sound: &Sound) -> Result<String, String> {
    let v = &sound.voice;
    let mut out = String::from("# Eurorack Grain Resonator: gespeichertes Preset\n");
    match &sound.sample {
        None => {}
        Some(SampleSource::Synth(kind)) => put(&mut out, "sample", format!("synth:{}", kind.name())),
        Some(SampleSource::File(path)) => {
            let name = path.to_str().unwrap_or("");
            let bad = name.is_empty()
                || name.contains('#')
                || name.starts_with("synth:")
                || name.chars().any(char::is_control)
                || name != name.trim();
            if bad {
                return Err(format!("Dateiname {:?} lässt sich nicht in einem Preset speichern", path));
            }
            put(&mut out, "sample", name);
        }
    }
    put(&mut out, "material", v.material);
    put(&mut out, "brightness", v.brightness);
    put(&mut out, "decay_s", v.decay_s);
    put(&mut out, "release_s", v.release_s);
    put(&mut out, "tune_semitones", v.tune_semitones);
    put(&mut out, "level", v.level);
    put(&mut out, "excite.impulse", v.excite.impulse);
    put(&mut out, "excite.noise", v.excite.noise);
    put(&mut out, "excite.noise_decay_ms", v.excite.noise_decay_ms);
    put(&mut out, "excite.noise_sustain", v.excite.noise_sustain);
    put(&mut out, "grain.level", v.grains.level);
    put(&mut out, "grain.position", v.grains.position);
    put(&mut out, "grain.size_ms", v.grains.size_ms);
    put(&mut out, "grain.density", v.grains.density);
    put(&mut out, "grain.jitter", v.grains.jitter);
    put(&mut out, "grain.rate_semitones", v.grains.rate_semitones);
    put(&mut out, "grain.key_follow", v.grains.key_follow);
    put(&mut out, "grain.root_note", v.grains.root_note);
    put(&mut out, "memory.amount", v.memory.amount);
    put(&mut out, "memory.order", v.memory.order);
    put(&mut out, "memory.freeze", on(v.memory.freeze));
    put(&mut out, "memory.time", v.memory.time_s);
    put(&mut out, "module.exc", on(v.modules.exc));
    put(&mut out, "module.osc", on(v.modules.osc));
    put(&mut out, "module.grn", on(v.modules.grn));
    put(&mut out, "module.mem", on(v.modules.mem));
    put(&mut out, "module.res", on(v.modules.res));
    let wave = match v.osc.wave {
        Wave::Sine => "sine",
        Wave::Triangle => "triangle",
        Wave::Saw => "saw",
        Wave::Pulse => "pulse",
    };
    put(&mut out, "osc.wave", wave);
    put(&mut out, "osc.level", v.osc.level);
    put(&mut out, "osc.tune", v.osc.tune_semitones);
    let mut cells = Vec::new();
    for dst in Dst::ALL {
        for src in Src::ALL {
            if v.patch.has(src, dst) {
                let s = ["exc", "osc", "grn", "mem", "res"][src as usize];
                let d = ["res", "mem", "out"][dst as usize];
                cells.push(format!("{s}>{d}"));
            }
        }
    }
    put(&mut out, "patch", if cells.is_empty() { "none".to_string() } else { cells.join(", ") });
    Ok(out)
}

fn parse_text(text: &str, sound_only: bool) -> Result<Scene, SceneError> {
    let mut sample = None;
    let mut seconds: Option<f32> = None;
    let mut rate = 48_000.0f32;
    let mut seed = 1u64;
    let mut voice = VoiceParams::default();
    let mut events: Vec<SecEvent> = Vec::new();
    let mut seen: Vec<String> = Vec::new();

    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let content = raw.split('#').next().unwrap_or("").trim();
        if content.is_empty() {
            continue;
        }
        let Some((key, value)) = content.split_once('=') else {
            return err(line, format!("\"{content}\": erwartet schlüssel = wert"));
        };
        let (key, value) = (key.trim(), value.trim());
        if value.is_empty() {
            return err(line, format!("{key}: Wert fehlt"));
        }
        if sound_only && matches!(key, "note" | "clear" | "seconds" | "rate" | "seed") {
            return err(line, format!("{key}: gehört in eine Szene, nicht in einen Klang"));
        }
        if key != "note" && key != "clear" {
            if seen.iter().any(|k| k == key) {
                return err(line, format!("{key}: doppelter Schlüssel"));
            }
            seen.push(key.to_string());
        }
        let g = &mut voice.grains;
        let e = &mut voice.excite;
        match key {
            "sample" => {
                sample = Some(match value.strip_prefix("synth:") {
                    Some(name) => SampleSource::Synth(SynthKind::from_name(name).ok_or_else(|| SceneError {
                        line,
                        message: format!("sample: unbekanntes Synthesesample \"{name}\" (noise, click, sine)"),
                    })?),
                    None => SampleSource::File(PathBuf::from(value)),
                })
            }
            "seconds" => seconds = Some(number(line, key, value, 0.1, 600.0)?),
            "rate" => rate = number(line, key, value, 8_000.0, 384_000.0)?,
            "seed" => {
                seed = value.parse().map_err(|_| SceneError {
                    line,
                    message: format!("seed: \"{value}\" ist keine ganze Zahl von 0 bis 18446744073709551615"),
                })?
            }
            "material" => voice.material = number(line, key, value, 0.0, 1.0)?,
            "brightness" => voice.brightness = number(line, key, value, 0.0, 1.0)?,
            "decay_s" => voice.decay_s = number(line, key, value, DECAY_MIN_S, DECAY_MAX_S)?,
            "release_s" => voice.release_s = number(line, key, value, RELEASE_MIN_S, RELEASE_MAX_S)?,
            "tune_semitones" => voice.tune_semitones = number(line, key, value, -TUNE_MAX_SEMITONES, TUNE_MAX_SEMITONES)?,
            "level" => voice.level = number(line, key, value, 0.0, 1.0)?,
            "excite.impulse" => e.impulse = number(line, key, value, 0.0, 1.0)?,
            "excite.noise" => e.noise = number(line, key, value, 0.0, 1.0)?,
            "excite.noise_decay_ms" => e.noise_decay_ms = number(line, key, value, NOISE_DECAY_MIN_MS, NOISE_DECAY_MAX_MS)?,
            "excite.noise_sustain" => e.noise_sustain = number(line, key, value, 0.0, 1.0)?,
            "grain.level" => g.level = number(line, key, value, 0.0, 1.0)?,
            "grain.position" => g.position = number(line, key, value, 0.0, 1.0)?,
            "grain.size_ms" => g.size_ms = number(line, key, value, GRAIN_SIZE_MIN_MS, GRAIN_SIZE_MAX_MS)?,
            "grain.density" => g.density = number(line, key, value, GRAIN_DENSITY_MIN, GRAIN_DENSITY_MAX)?,
            "grain.jitter" => g.jitter = number(line, key, value, 0.0, 1.0)?,
            "grain.rate_semitones" => {
                g.rate_semitones = number(line, key, value, -GRAIN_RATE_MAX_SEMITONES, GRAIN_RATE_MAX_SEMITONES)?
            }
            "grain.key_follow" => g.key_follow = number(line, key, value, 0.0, 1.0)?,
            "grain.root_note" => g.root_note = number(line, key, value, 0.0, 127.0)? as u8,
            "memory.amount" => voice.memory.amount = number(line, key, value, 0.0, 1.0)?,
            "memory.order" => voice.memory.order = number(line, key, value, 0.0, 1.0)?,
            "memory.freeze" => voice.memory.freeze = on_off(line, key, value)?,
            "memory.time" => voice.memory.time_s = number(line, key, value, MEMORY_TIME_MIN_S, MEMORY_TIME_MAX_S)?,
            "module.exc" => voice.modules.exc = on_off(line, key, value)?,
            "module.osc" => voice.modules.osc = on_off(line, key, value)?,
            "module.grn" => voice.modules.grn = on_off(line, key, value)?,
            "module.mem" => voice.modules.mem = on_off(line, key, value)?,
            "module.res" => voice.modules.res = on_off(line, key, value)?,
            "osc.wave" => {
                voice.osc.wave = match value {
                    "sine" => Wave::Sine,
                    "triangle" => Wave::Triangle,
                    "saw" => Wave::Saw,
                    "pulse" => Wave::Pulse,
                    _ => return err(line, format!("osc.wave: \"{value}\" ist unbekannt (sine, triangle, saw, pulse)")),
                }
            }
            "osc.level" => voice.osc.level = number(line, key, value, 0.0, 1.0)?,
            "osc.tune" => {
                voice.osc.tune_semitones = number(line, key, value, -OSC_TUNE_MAX_SEMITONES, OSC_TUNE_MAX_SEMITONES)?
            }
            "patch" => voice.patch = parse_patch(line, value)?,
            "clear" => {
                let at = number(line, key, value, 0.0, 600.0)?;
                events.push(SecEvent { seconds: at, kind: EventKind::ClearMemory });
            }
            "note" => {
                let parts: Vec<&str> = value.split_whitespace().collect();
                if parts.len() != 4 {
                    return err(line, "note: erwartet Start Länge Note Velocity (vier Zahlen)");
                }
                let start = number(line, "note Start", parts[0], 0.0, 600.0)?;
                let length = number(line, "note Länge", parts[1], 0.001, 600.0)?;
                let note = number(line, "note Notennummer", parts[2], 0.0, 127.0)?;
                if note.fract() != 0.0 {
                    return err(line, format!("note Notennummer: {note} ist keine ganze Zahl"));
                }
                let velocity = number(line, "note Velocity", parts[3], 0.0, 1.0)?;
                let note = note as u8;
                events.push(SecEvent { seconds: start, kind: EventKind::NoteOn { note, velocity } });
                events.push(SecEvent { seconds: start + length, kind: EventKind::NoteOff { note } });
            }
            other => return err(line, format!("unbekannter Schlüssel \"{other}\"")),
        }
    }

    if !sound_only && events.is_empty() {
        return err(0, "die Szene enthält keine Note (Zeile: note = Start Länge Note Velocity)");
    }
    if voice.grains.level > 0.0 && sample.is_none() {
        return err(0, "grain.level ist größer als 0, aber es fehlt die Zeile sample = synth:noise | Pfad zu einer WAV-Datei");
    }
    let end = events.iter().map(|e| e.seconds).fold(0.0f32, f32::max);
    // Zeitlich sortiert, bei gleicher Zeit bleibt die Reihenfolge der Datei (stabile Sortierung).
    events.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
    Ok(Scene { sample, seconds: seconds.unwrap_or(end + 2.0), rate, seed, voice, events })
}

/// Das Sample einer Quelle in der gegebenen Samplerate (mono); `None`, wenn es keine Quelle gibt.
fn load_source(source: &Option<SampleSource>, rate: f32) -> Result<Option<Vec<f32>>, String> {
    match source {
        None => Ok(None),
        Some(SampleSource::Synth(kind)) => Ok(Some(synth_sample(*kind, rate))),
        Some(SampleSource::File(path)) => ergr_sample::load(path, rate)
            .map(|s| Some(s.data))
            .map_err(|e| format!("{}: {e}", path.display())),
    }
}

/// Das Sample einer Szene in der Szenen-Samplerate (mono); `None`, wenn die Szene keines nennt.
pub fn load_sample(scene: &Scene) -> Result<Option<Vec<f32>>, String> {
    load_source(&scene.sample, scene.rate)
}

/// Feste Tonfolge für Klänge (docs/design.md, 19.3): (Note, Beginn in Sekunden), je 1,8 s lang: C3, G3, Es3, C3.
pub const PHRASE: [(u8, f32); 4] = [(48, 0.0), (55, 2.0), (51, 4.0), (48, 6.0)];
const PHRASE_NOTE_S: f32 = 1.8;
const PHRASE_TAIL_S: f32 = 5.0;
const SOUND_RATE: f32 = 48_000.0;

/// Spielt einen Klang mit `PHRASE` (Anschlagstärke 0,9, Samplerate 48 kHz, Seed 1) und gibt das Audio zurück,
/// dazu, ob die Stimme am Ende eingeschlafen ist.
pub fn render_sound(sound: &Sound, block: usize) -> Result<(Vec<f32>, bool), String> {
    let data = load_source(&sound.sample, SOUND_RATE)?;
    let view = match &data {
        Some(d) => SampleView { data: d, sample_rate: SOUND_RATE, generation: 1 },
        None => SampleView::EMPTY,
    };
    let mut events = Vec::new();
    for (note, start) in PHRASE {
        events.push(SecEvent { seconds: start, kind: EventKind::NoteOn { note, velocity: 0.9 } });
        events.push(SecEvent { seconds: start + PHRASE_NOTE_S, kind: EventKind::NoteOff { note } });
    }
    let seconds = PHRASE[PHRASE.len() - 1].1 + PHRASE_NOTE_S + PHRASE_TAIL_S;
    let mut engine = ergr_dsp_core::engine::Engine::new(SOUND_RATE, 1);
    engine.set_params(&sound.voice);
    let audio = crate::render_engine(&mut engine, &events, &view, seconds, SOUND_RATE, block);
    Ok((audio, engine.is_silent()))
}

/// Rendert eine Szene. Gleiche Szene und gleiche Blockgröße ergeben bitgleiche Ausgabe; die Blockgröße
/// selbst ändert das Ergebnis nicht.
pub fn render_scene(scene: &Scene, block: usize) -> Result<Vec<f32>, String> {
    let data = load_sample(scene)?;
    let view = match &data {
        Some(d) => SampleView { data: d, sample_rate: scene.rate, generation: 1 },
        None => SampleView::EMPTY,
    };
    Ok(crate::render_with_sample(&scene.voice, &scene.events, &view, scene.seconds, scene.rate, block, scene.seed))
}
