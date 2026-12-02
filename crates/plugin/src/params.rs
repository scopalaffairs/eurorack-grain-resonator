//! Parameter des Plugins (docs/design.md, Abschnitt 16.3) und ihre Abbildung auf `VoiceParams`.

use ergr_dsp_core::params::*;
use ergr_dsp_core::patch::Probe;
use ergr_dsp_core::patch::{Modules, Patch};
use nice_plug::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// Standardauswahl, wenn der Zustand keine enthält.
pub const DEFAULT_SAMPLE_CHOICE: &str = "synth:noise";

/// Rohwerte aller Klangparameter in den Einheiten des Kerns. Die Abbildung auf `VoiceParams` ist damit
/// ohne Host testbar (nice-plug-Parameter lassen sich von außen nicht setzen).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamValues {
    pub material: f32,
    pub brightness: f32,
    pub decay_s: f32,
    pub release_s: f32,
    pub tune_semitones: f32,
    pub level: f32,
    pub impulse: f32,
    pub noise: f32,
    pub noise_decay_ms: f32,
    pub noise_sustain: f32,
    pub grain_level: f32,
    pub grain_position: f32,
    pub grain_size_ms: f32,
    pub grain_density: f32,
    pub grain_jitter: f32,
    pub grain_rate_semitones: f32,
    pub grain_key_follow: f32,
    pub grain_root_note: i32,
    pub memory_amount: f32,
    pub memory_order: f32,
    pub memory_freeze: bool,
    /// Rückblick des Gedächtnisses in Sekunden.
    pub memory_time_s: f32,
    pub exc_on: bool,
    pub osc_on: bool,
    pub grn_on: bool,
    pub mem_on: bool,
    pub res_on: bool,
    pub osc_wave: Wave,
    pub osc_level: f32,
    pub osc_tune_semitones: f32,
    /// Bits der Matrix (`ergr_dsp_core::patch::Patch`).
    pub patch: u32,
}

/// Bildet die Rohwerte auf die Parameter des Kerns ab. Bereinigt wird später im Kern.
pub fn voice_params(v: &ParamValues) -> VoiceParams {
    VoiceParams {
        material: v.material,
        brightness: v.brightness,
        decay_s: v.decay_s,
        release_s: v.release_s,
        tune_semitones: v.tune_semitones,
        level: v.level,
        excite: ExciteParams {
            impulse: v.impulse,
            noise: v.noise,
            noise_decay_ms: v.noise_decay_ms,
            noise_sustain: v.noise_sustain,
        },
        grains: GrainParams {
            level: v.grain_level,
            position: v.grain_position,
            size_ms: v.grain_size_ms,
            density: v.grain_density,
            jitter: v.grain_jitter,
            rate_semitones: v.grain_rate_semitones,
            key_follow: v.grain_key_follow,
            root_note: v.grain_root_note.clamp(0, 127) as u8,
        },
        memory: MemoryParams { amount: v.memory_amount, order: v.memory_order, freeze: v.memory_freeze, time_s: v.memory_time_s },
        osc: OscParams { wave: v.osc_wave, level: v.osc_level, tune_semitones: v.osc_tune_semitones },
        modules: Modules { exc: v.exc_on, osc: v.osc_on, grn: v.grn_on, mem: v.mem_on, res: v.res_on },
        patch: Patch::from_bits(v.patch),
    }
}

/// Wellenform als Host-Parameter (Aufzählung); `Wave` im Kern kennt kein nice-plug.
#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum OscWave {
    Sine,
    Triangle,
    Saw,
    Pulse,
}

impl From<OscWave> for Wave {
    fn from(w: OscWave) -> Self {
        match w {
            OscWave::Sine => Wave::Sine,
            OscWave::Triangle => Wave::Triangle,
            OscWave::Saw => Wave::Saw,
            OscWave::Pulse => Wave::Pulse,
        }
    }
}

/// Umkehrung von `voice_params`: die Rohwerte aller Klangparameter zu einem Satz Kernparametern (für Presets).
pub fn values_from_voice(v: &VoiceParams) -> ParamValues {
    ParamValues {
        material: v.material,
        brightness: v.brightness,
        decay_s: v.decay_s,
        release_s: v.release_s,
        tune_semitones: v.tune_semitones,
        level: v.level,
        impulse: v.excite.impulse,
        noise: v.excite.noise,
        noise_decay_ms: v.excite.noise_decay_ms,
        noise_sustain: v.excite.noise_sustain,
        grain_level: v.grains.level,
        grain_position: v.grains.position,
        grain_size_ms: v.grains.size_ms,
        grain_density: v.grains.density,
        grain_jitter: v.grains.jitter,
        grain_rate_semitones: v.grains.rate_semitones,
        grain_key_follow: v.grains.key_follow,
        grain_root_note: v.grains.root_note as i32,
        memory_amount: v.memory.amount,
        memory_order: v.memory.order,
        memory_freeze: v.memory.freeze,
        memory_time_s: v.memory.time_s,
        exc_on: v.modules.exc,
        osc_on: v.modules.osc,
        grn_on: v.modules.grn,
        mem_on: v.modules.mem,
        res_on: v.modules.res,
        osc_wave: v.osc.wave,
        osc_level: v.osc.level,
        osc_tune_semitones: v.osc.tune_semitones,
        patch: v.patch.bits(),
    }
}

impl From<Wave> for OscWave {
    fn from(w: Wave) -> Self {
        match w {
            Wave::Sine => OscWave::Sine,
            Wave::Triangle => OscWave::Triangle,
            Wave::Saw => OscWave::Saw,
            Wave::Pulse => OscWave::Pulse,
        }
    }
}

/// Anzeige mit etwa drei gültigen Stellen, damit Regler mit großem Bereich nicht `0.092950076` zeigen.
fn adaptive(v: f32) -> String {
    let a = v.abs();
    if a < 1.0 {
        format!("{v:.3}")
    } else if a < 10.0 {
        format!("{v:.2}")
    } else if a < 100.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.0}")
    }
}

fn shown() -> Arc<dyn Fn(f32) -> String + Send + Sync> {
    Arc::new(adaptive)
}

fn skewed(min: f32, max: f32) -> FloatRange {
    FloatRange::Skewed { min, max, factor: FloatRange::skew_factor(-2.0) }
}

#[derive(Params)]
pub struct ErgrParams {
    #[id = "material"]
    pub material: FloatParam,
    #[id = "brightness"]
    pub brightness: FloatParam,
    #[id = "decay"]
    pub decay: FloatParam,
    #[id = "release"]
    pub release: FloatParam,
    #[id = "tune"]
    pub tune: FloatParam,
    #[id = "level"]
    pub level: FloatParam,
    #[id = "impulse"]
    pub impulse: FloatParam,
    #[id = "noise"]
    pub noise: FloatParam,
    #[id = "noise_decay"]
    pub noise_decay: FloatParam,
    #[id = "noise_sustain"]
    pub noise_sustain: FloatParam,
    #[id = "grain_level"]
    pub grain_level: FloatParam,
    #[id = "grain_position"]
    pub grain_position: FloatParam,
    #[id = "grain_size"]
    pub grain_size: FloatParam,
    #[id = "grain_density"]
    pub grain_density: FloatParam,
    #[id = "grain_jitter"]
    pub grain_jitter: FloatParam,
    #[id = "grain_rate"]
    pub grain_rate: FloatParam,
    #[id = "grain_key_follow"]
    pub grain_key_follow: FloatParam,
    #[id = "grain_root"]
    pub grain_root: IntParam,
    #[id = "memory"]
    pub memory: FloatParam,
    #[id = "order"]
    pub order: FloatParam,
    #[id = "freeze"]
    pub freeze: BoolParam,
    #[id = "memory_time"]
    pub memory_time: FloatParam,
    #[id = "exc_on"]
    pub exc_on: BoolParam,
    #[id = "osc_on"]
    pub osc_on: BoolParam,
    #[id = "grn_on"]
    pub grn_on: BoolParam,
    #[id = "mem_on"]
    pub mem_on: BoolParam,
    #[id = "res_on"]
    pub res_on: BoolParam,
    #[id = "osc_wave"]
    pub osc_wave: EnumParam<OscWave>,
    #[id = "osc_level"]
    pub osc_level: FloatParam,
    #[id = "osc_tune"]
    pub osc_tune: FloatParam,

    /// Die Matrix (Bit `Ziel · 8 + Quelle`, siehe `ergr_dsp_core::patch`). Zustand, kein Parameter:
    /// mit dem Projekt gespeichert, nicht automatisierbar (docs/design.md, 18.1).
    #[persist = "patch"]
    pub patch: AtomicU32,

    /// Messpunkt des Oszilloskops (`ergr_dsp_core::patch::Probe::index`). Zustand, kein Parameter (docs/design.md, 23.1).
    #[persist = "probe"]
    pub probe: AtomicU32,

    /// Auswahl der Grain-Quelle als Text (`synth:noise` oder `file:<Name>`), nicht die Audiodaten.
    #[persist = "sample_choice"]
    pub sample_choice: Mutex<String>,
}

impl Default for ErgrParams {
    fn default() -> Self {
        let unit = || FloatRange::Linear { min: 0.0, max: 1.0 };
        let semis = || FloatRange::Linear { min: -TUNE_MAX_SEMITONES, max: TUNE_MAX_SEMITONES };
        let d = VoiceParams::default();
        Self {
            material: FloatParam::new("Material", d.material, unit()).with_step_size(0.01),
            brightness: FloatParam::new("Brightness", d.brightness, unit()).with_step_size(0.01),
            decay: FloatParam::new("Decay", d.decay_s, skewed(DECAY_MIN_S, DECAY_MAX_S))
                .with_unit(" s")
                .with_value_to_string(shown()),
            release: FloatParam::new("Release", d.release_s, skewed(RELEASE_MIN_S, RELEASE_MAX_S))
                .with_unit(" s")
                .with_value_to_string(shown()),
            tune: FloatParam::new("Tune", d.tune_semitones, semis()).with_step_size(0.01).with_unit(" st"),
            level: FloatParam::new("Level", d.level, unit()).with_step_size(0.01),
            impulse: FloatParam::new("Impulse", d.excite.impulse, unit()).with_step_size(0.01),
            noise: FloatParam::new("Noise", d.excite.noise, unit()).with_step_size(0.01),
            noise_decay: FloatParam::new("Noise Decay", d.excite.noise_decay_ms, skewed(NOISE_DECAY_MIN_MS, NOISE_DECAY_MAX_MS))
                .with_unit(" ms")
                .with_value_to_string(shown()),
            noise_sustain: FloatParam::new("Noise Sustain", d.excite.noise_sustain, unit()).with_step_size(0.01),
            grain_level: FloatParam::new("Grain Level", d.grains.level, unit()).with_step_size(0.01),
            grain_position: FloatParam::new("Grain Position", d.grains.position, unit()).with_step_size(0.001),
            grain_size: FloatParam::new("Grain Size", d.grains.size_ms, skewed(GRAIN_SIZE_MIN_MS, GRAIN_SIZE_MAX_MS))
                .with_unit(" ms")
                .with_value_to_string(shown()),
            grain_density: FloatParam::new("Grain Density", d.grains.density, skewed(GRAIN_DENSITY_MIN, GRAIN_DENSITY_MAX))
                .with_unit(" /s")
                .with_value_to_string(shown()),
            grain_jitter: FloatParam::new("Grain Jitter", d.grains.jitter, unit()).with_step_size(0.01),
            grain_rate: FloatParam::new(
                "Grain Rate",
                d.grains.rate_semitones,
                FloatRange::Linear { min: -GRAIN_RATE_MAX_SEMITONES, max: GRAIN_RATE_MAX_SEMITONES },
            )
            .with_step_size(0.01)
            .with_unit(" st"),
            grain_key_follow: FloatParam::new("Key Follow", d.grains.key_follow, unit()).with_step_size(0.01),
            grain_root: IntParam::new("Root Note", d.grains.root_note as i32, IntRange::Linear { min: 0, max: 127 }),
            memory: FloatParam::new("Memory", d.memory.amount, unit()).with_step_size(0.01),
            order: FloatParam::new("Order", d.memory.order, unit()).with_step_size(0.01),
            freeze: BoolParam::new("Freeze", d.memory.freeze),
            memory_time: FloatParam::new("Memory Time", d.memory.time_s, skewed(MEMORY_TIME_MIN_S, MEMORY_TIME_MAX_S))
                .with_unit(" s")
                .with_value_to_string(shown()),
            exc_on: BoolParam::new("Exciter On", d.modules.exc),
            osc_on: BoolParam::new("Oscillator On", d.modules.osc),
            grn_on: BoolParam::new("Grains On", d.modules.grn),
            mem_on: BoolParam::new("Memory On", d.modules.mem),
            res_on: BoolParam::new("Resonator On", d.modules.res),
            osc_wave: EnumParam::new("Osc Wave", OscWave::Saw),
            osc_level: FloatParam::new("Osc Level", d.osc.level, unit()).with_step_size(0.01),
            osc_tune: FloatParam::new(
                "Osc Tune",
                d.osc.tune_semitones,
                FloatRange::Linear { min: -OSC_TUNE_MAX_SEMITONES, max: OSC_TUNE_MAX_SEMITONES },
            )
            .with_step_size(0.01)
            .with_unit(" st"),
            patch: AtomicU32::new(Patch::DEFAULT.bits()),
            probe: AtomicU32::new(Probe::Out.index()),
            sample_choice: Mutex::new(DEFAULT_SAMPLE_CHOICE.to_string()),
        }
    }
}

impl ErgrParams {
    /// Aktuelle Werte aller Klangparameter.
    pub fn values(&self) -> ParamValues {
        ParamValues {
            material: self.material.value(),
            brightness: self.brightness.value(),
            decay_s: self.decay.value(),
            release_s: self.release.value(),
            tune_semitones: self.tune.value(),
            level: self.level.value(),
            impulse: self.impulse.value(),
            noise: self.noise.value(),
            noise_decay_ms: self.noise_decay.value(),
            noise_sustain: self.noise_sustain.value(),
            grain_level: self.grain_level.value(),
            grain_position: self.grain_position.value(),
            grain_size_ms: self.grain_size.value(),
            grain_density: self.grain_density.value(),
            grain_jitter: self.grain_jitter.value(),
            grain_rate_semitones: self.grain_rate.value(),
            grain_key_follow: self.grain_key_follow.value(),
            grain_root_note: self.grain_root.value(),
            memory_amount: self.memory.value(),
            memory_order: self.order.value(),
            memory_freeze: self.freeze.value(),
            memory_time_s: self.memory_time.value(),
            exc_on: self.exc_on.value(),
            osc_on: self.osc_on.value(),
            grn_on: self.grn_on.value(),
            mem_on: self.mem_on.value(),
            res_on: self.res_on.value(),
            osc_wave: self.osc_wave.value().into(),
            osc_level: self.osc_level.value(),
            osc_tune_semitones: self.osc_tune.value(),
            patch: self.patch.load(Ordering::Relaxed),
        }
    }

    pub fn voice_params(&self) -> VoiceParams {
        voice_params(&self.values())
    }
}
