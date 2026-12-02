//! Parameter der Stimme mit festen Bereichen. Ungültige Werte (NaN, Inf, außerhalb) werden
//! bereinigt, bevor sie den Klang erreichen. docs/design.md, Abschnitt 6.

use crate::patch::{Modules, Patch};

pub const DECAY_MIN_S: f32 = 0.05;
pub const DECAY_MAX_S: f32 = 10.0;
pub const RELEASE_MIN_S: f32 = 0.01;
pub const RELEASE_MAX_S: f32 = 5.0;
pub const TUNE_MAX_SEMITONES: f32 = 24.0;
pub const OSC_TUNE_MAX_SEMITONES: f32 = 24.0;
pub const NOISE_DECAY_MIN_MS: f32 = 0.1;
pub const NOISE_DECAY_MAX_MS: f32 = 2_000.0;

pub const GRAIN_SIZE_MIN_MS: f32 = 5.0;
pub const GRAIN_SIZE_MAX_MS: f32 = 500.0;
pub const GRAIN_DENSITY_MIN: f32 = 1.0;
pub const GRAIN_DENSITY_MAX: f32 = 100.0;
pub const GRAIN_RATE_MAX_SEMITONES: f32 = 24.0;

/// Rückblick des Gedächtnisses in Sekunden. Der Ring ist `memory::MEMORY_SECONDS` lang; 0 heißt kleinster erlaubter Abstand.
pub const MEMORY_TIME_MIN_S: f32 = 0.0;
pub const MEMORY_TIME_MAX_S: f32 = 2.0;

/// Kleinste unterstützte Samplerate. Darunter (und bei NaN/∞) gilt `DEFAULT_SAMPLE_RATE`.
pub const MIN_SAMPLE_RATE: f32 = 1_000.0;
pub const DEFAULT_SAMPLE_RATE: f32 = 48_000.0;

/// Die Samplerate kommt vom Host. Ein ungültiger Wert darf im Audiothread nicht zu einem Panic
/// (`f32::clamp` mit min > max oder NaN) oder zu NaN-Zuständen führen.
pub fn sanitize_sample_rate(sample_rate: f32) -> f32 {
    if sample_rate.is_finite() && sample_rate >= MIN_SAMPLE_RATE {
        sample_rate
    } else {
        DEFAULT_SAMPLE_RATE
    }
}

fn clamp_or(value: f32, lo: f32, hi: f32, default: f32) -> f32 {
    if value.is_finite() {
        value.clamp(lo, hi)
    } else {
        default
    }
}

/// Anregung: ein Impuls und/oder Rauschen mit abklingender Hüllkurve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExciteParams {
    /// 0..=1: Pegel des Einzelimpulses beim Anschlag.
    pub impulse: f32,
    /// 0..=1: Pegel des Rauschens.
    pub noise: f32,
    /// Zeitkonstante, mit der die Rauschhülle auf `noise_sustain` fällt.
    pub noise_decay_ms: f32,
    /// 0..=1: Pegel, auf dem das Rauschen bei gehaltener Note bleibt (0 = Rauschstoß).
    pub noise_sustain: f32,
}

impl Default for ExciteParams {
    fn default() -> Self {
        Self {
            impulse: 1.0,
            noise: 0.0,
            noise_decay_ms: 5.0,
            noise_sustain: 0.0,
        }
    }
}

impl ExciteParams {
    pub fn sanitized(&self) -> Self {
        let d = Self::default();
        Self {
            impulse: clamp_or(self.impulse, 0.0, 1.0, d.impulse),
            noise: clamp_or(self.noise, 0.0, 1.0, d.noise),
            noise_decay_ms: clamp_or(
                self.noise_decay_ms,
                NOISE_DECAY_MIN_MS,
                NOISE_DECAY_MAX_MS,
                d.noise_decay_ms,
            ),
            noise_sustain: clamp_or(self.noise_sustain, 0.0, 1.0, d.noise_sustain),
        }
    }
}

/// Granulare Anregung aus einem Sample (docs/design.md, Abschnitt 15.4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrainParams {
    /// 0..=1, Standard 0 (aus): ohne Grains bleibt der Klang wie in Etappe 2.
    pub level: f32,
    /// 0..=1: Startposition im Sample.
    pub position: f32,
    pub size_ms: f32,
    /// Grains pro Sekunde.
    pub density: f32,
    /// 0..=1: Streuung von Abstand und Startposition.
    pub jitter: f32,
    /// Freie Abspielrate in Halbtönen.
    pub rate_semitones: f32,
    /// 0..=1: Anteil, mit dem die Rate der MIDI-Note relativ zu `root_note` folgt.
    pub key_follow: f32,
    pub root_note: u8,
}

impl GrainParams {
    pub const DEFAULT: Self = Self {
        level: 0.0,
        position: 0.0,
        size_ms: 60.0,
        density: 20.0,
        jitter: 0.2,
        rate_semitones: 0.0,
        key_follow: 0.0,
        root_note: 60,
    };

    pub fn sanitized(&self) -> Self {
        let d = Self::DEFAULT;
        Self {
            level: clamp_or(self.level, 0.0, 1.0, d.level),
            position: clamp_or(self.position, 0.0, 1.0, d.position),
            size_ms: clamp_or(self.size_ms, GRAIN_SIZE_MIN_MS, GRAIN_SIZE_MAX_MS, d.size_ms),
            density: clamp_or(self.density, GRAIN_DENSITY_MIN, GRAIN_DENSITY_MAX, d.density),
            jitter: clamp_or(self.jitter, 0.0, 1.0, d.jitter),
            rate_semitones: clamp_or(
                self.rate_semitones,
                -GRAIN_RATE_MAX_SEMITONES,
                GRAIN_RATE_MAX_SEMITONES,
                d.rate_semitones,
            ),
            key_follow: clamp_or(self.key_follow, 0.0, 1.0, d.key_follow),
            root_note: self.root_note.min(127),
        }
    }
}

impl Default for GrainParams {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Klanggedächtnis (docs/design.md, Abschnitt 17.1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MemoryParams {
    /// 0..=1, Standard 0 (aus): Stärke der Rückführung. Geschrieben wird auch bei 0.
    pub amount: f32,
    /// 0..=1: Anteil, mit dem die Gedächtnis-Grains auf die gespielte Note umgestimmt werden.
    pub order: f32,
    /// Hält den Schreibzeiger an: es wird nichts mehr aufgenommen oder überschrieben.
    pub freeze: bool,
    /// Rückblick in Sekunden: wie weit hinter dem Schreibzeiger die Gedächtnis-Grains lesen (`Jitter` streut ihn
    /// in Prozent). Eigener Regler, nicht die Grain-Position (docs/design.md, 22.1).
    pub time_s: f32,
}

impl MemoryParams {
    pub const DEFAULT: Self = Self { amount: 0.0, order: 0.5, freeze: false, time_s: 0.1 };

    pub fn sanitized(&self) -> Self {
        let d = Self::DEFAULT;
        Self {
            amount: clamp_or(self.amount, 0.0, 1.0, d.amount),
            order: clamp_or(self.order, 0.0, 1.0, d.order),
            freeze: self.freeze,
            time_s: clamp_or(self.time_s, MEMORY_TIME_MIN_S, MEMORY_TIME_MAX_S, d.time_s),
        }
    }
}

impl Default for MemoryParams {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Wellenform des Oszillators (docs/design.md, Abschnitt 18.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Triangle,
    Saw,
    Pulse,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OscParams {
    pub wave: Wave,
    /// 0..=1.
    pub level: f32,
    /// Versatz zur Note in Halbtönen, zusätzlich zu `VoiceParams::tune_semitones`.
    pub tune_semitones: f32,
}

impl OscParams {
    pub const DEFAULT: Self = Self { wave: Wave::Saw, level: 0.5, tune_semitones: 0.0 };

    pub fn sanitized(&self) -> Self {
        let d = Self::DEFAULT;
        Self {
            wave: self.wave,
            level: clamp_or(self.level, 0.0, 1.0, d.level),
            tune_semitones: clamp_or(self.tune_semitones, -OSC_TUNE_MAX_SEMITONES, OSC_TUNE_MAX_SEMITONES, d.tune_semitones),
        }
    }
}

impl Default for OscParams {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceParams {
    pub material: f32,
    pub brightness: f32,
    pub decay_s: f32,
    /// Abklingzeit nach Note-off (wirkt nur, wenn kürzer als `decay_s`).
    pub release_s: f32,
    pub tune_semitones: f32,
    /// Linearer Ausgangspegel 0..=1.
    pub level: f32,
    pub excite: ExciteParams,
    pub grains: GrainParams,
    pub memory: MemoryParams,
    pub osc: OscParams,
    pub modules: Modules,
    pub patch: Patch,
}

impl Default for VoiceParams {
    fn default() -> Self {
        Self {
            material: 0.3,
            brightness: 0.6,
            decay_s: 1.5,
            release_s: 0.3,
            tune_semitones: 0.0,
            level: 0.5,
            excite: ExciteParams::default(),
            grains: GrainParams::DEFAULT,
            memory: MemoryParams::DEFAULT,
            osc: OscParams::DEFAULT,
            modules: Modules::DEFAULT,
            patch: Patch::DEFAULT,
        }
    }
}

impl VoiceParams {
    pub fn sanitized(&self) -> Self {
        let d = Self::default();
        Self {
            material: clamp_or(self.material, 0.0, 1.0, d.material),
            brightness: clamp_or(self.brightness, 0.0, 1.0, d.brightness),
            decay_s: clamp_or(self.decay_s, DECAY_MIN_S, DECAY_MAX_S, d.decay_s),
            release_s: clamp_or(self.release_s, RELEASE_MIN_S, RELEASE_MAX_S, d.release_s),
            tune_semitones: clamp_or(
                self.tune_semitones,
                -TUNE_MAX_SEMITONES,
                TUNE_MAX_SEMITONES,
                d.tune_semitones,
            ),
            level: clamp_or(self.level, 0.0, 1.0, d.level),
            excite: self.excite.sanitized(),
            grains: self.grains.sanitized(),
            memory: self.memory.sanitized(),
            osc: self.osc.sanitized(),
            modules: self.modules,
            patch: Patch::from_bits(self.patch.bits()),
        }
    }
}
