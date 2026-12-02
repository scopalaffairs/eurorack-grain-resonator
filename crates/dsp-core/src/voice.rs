//! Monophone Stimme: Quellen → Patch-Matrix → Resonator, Gedächtnis und Ausgang, mit Parameterglättung
//! und Note-Zustand. docs/design.md, Abschnitte 5, 7 und 18.3 (Matrix und Oszillator, Etappe 5a).

use crate::exciter::Exciter;
use crate::grain::{GrainPool, SampleView};
use crate::limiter::soft_limit;
use crate::memory::{Leveler, MemoryBuffer, MemoryGrains, MEMORY_GAIN};
use crate::oscillator::Oscillator;
use crate::params::sanitize_sample_rate;
use crate::params::VoiceParams;
use crate::patch::{Dst, Patch, Probe, Src};
use crate::resonator::{Resonator, ResonatorShape};
use crate::smooth::Smoother;

/// Die Modalbank wird alle `CONTROL_PERIOD` Samples neu berechnet (Control-Rate).
pub const CONTROL_PERIOD: u32 = 32;

/// Unter dieser Amplitude gilt der Ausgang als still.
const SILENCE_THRESHOLD: f32 = 1e-6;
/// So lange (in Sekunden) muss der Ausgang still sein, bevor die Stimme abgeschaltet wird.
const SILENCE_HOLD_S: f32 = 0.1;

/// Zeitkonstante, mit der ein Modul beim Ein- oder Ausschalten ein- oder ausblendet.
const MODULE_FADE_S: f32 = 0.001;
/// Unter diesem Fade-Wert gilt ein ausgeschaltetes Modul als verstummt; es rechnet nicht mehr.
const FADE_FLOOR: f32 = 1e-4;
/// Eigenrückführung des Resonators (docs/design.md, 18.3). Ein Modus verstärkt bei seiner Mittenfrequenz um etwa
/// `Gewicht · T60 · fs / (2 · ln 1000)`, bei Sekunden Abklingzeit also um Tausende. Eine feste Rückführungs-
/// verstärkung schwingt deshalb sofort in die Sättigung und endet nie (gemessen). Die Verstärkung ist darum auf die
/// größte Resonanzstärke des Resonators normiert (`Resonator::peak_resonance`): `RES_FEEDBACK_AMOUNT` ist der
/// Bruchteil der Verstärkung, bei der die Rückführung selbst schwingt (1,0). Dieselbe Normierung gilt für die
/// Einspeisung des Oszillators in den Resonator. Darunter verlängert sie die
/// Ausklingzeit etwa um den Faktor `1 / (1 - amount)`.
const RES_FEEDBACK_AMOUNT: f32 = 0.5;
/// Deckel der Rückführung (weiche Begrenzung), bleibt als Sicherung bei sehr lautem Eingang.
const RES_FEEDBACK_CEILING: f32 = 0.6;
const LN_1000: f32 = 6.907_755;

const EXC: usize = Src::Exc as usize;
const OSC: usize = Src::Osc as usize;
const GRN: usize = Src::Grn as usize;
const MEM: usize = Src::Mem as usize;
const RES: usize = Src::Res as usize;

fn mix(acc: &mut Option<f32>, v: f32) {
    *acc = Some(match *acc {
        Some(a) => a + v,
        None => v,
    });
}

/// Summe der Quellen, die zu `dst` verbunden sind, in Quellenreihenfolge und ab dem ersten Beitrag
/// (nicht ab 0,0): So bleibt der Standardpatch bitgleich zu den früheren Etappen.
fn route(patch: Patch, dst: Dst, src: &[Option<f32>; 5]) -> Option<f32> {
    let mut acc = None;
    for s in Src::ALL {
        if patch.has(s, dst) {
            if let Some(v) = src[s as usize] {
                mix(&mut acc, v);
            }
        }
    }
    acc
}

#[derive(Clone, Debug)]
pub struct MonoVoice {
    sample_rate: f32,
    exciter: Exciter,
    grains: GrainPool,
    memory: MemoryBuffer,
    memory_grains: MemoryGrains,
    leveler: Leveler,
    resonator: Resonator,
    params: VoiceParams,
    note: u8,
    velocity: f32,
    noise_scale: f32,
    gate: bool,
    active: bool,
    quiet_samples: u32,
    control_counter: u32,
    osc: Oscillator,
    patch: Patch,
    /// Modul-Schalter in der Reihenfolge von `Src::ALL`.
    on: [bool; 5],
    /// Ein- und Ausblenden je Modul.
    fades: [Smoother; 5],
    /// Eigenrückführung des Resonators vom vorigen Sample, schon begrenzt und verstärkt.
    res_feedback: f32,
    /// Rückführungsverstärkung, mit der Abklingzeit nachgeführt (Control-Rate).
    res_fb_gain: f32,
    /// Verstärkung für den Anteil des Oszillators, der in den Resonator geht (Einheitsverstärkung bei Resonanz).
    res_in_gain: f32,
    res_running: bool,
    tune: Smoother,
    material: Smoother,
    brightness: Smoother,
    decay: Smoother,
    level: Smoother,
}

impl MonoVoice {
    pub fn new(sample_rate: f32, seed: u64) -> Self {
        let sample_rate = sanitize_sample_rate(sample_rate);
        let params = VoiceParams::default();
        let mut voice = Self {
            sample_rate,
            exciter: Exciter::new(sample_rate, seed),
            grains: GrainPool::new(sample_rate, seed),
            memory: MemoryBuffer::new(sample_rate),
            memory_grains: MemoryGrains::new(sample_rate, seed),
            leveler: Leveler::new(sample_rate),
            resonator: Resonator::new(sample_rate),
            params,
            note: 60,
            velocity: 0.0,
            noise_scale: 1.0,
            gate: false,
            active: false,
            quiet_samples: 0,
            control_counter: 0,
            osc: Oscillator::new(sample_rate),
            patch: Patch::DEFAULT,
            on: params.modules.as_array(),
            fades: [Smoother::new(1.0); 5],
            res_feedback: 0.0,
            res_fb_gain: 0.0,
            res_in_gain: 0.0,
            res_running: false,
            tune: Smoother::new(0.0),
            material: Smoother::new(0.0),
            brightness: Smoother::new(0.0),
            decay: Smoother::new(0.0),
            level: Smoother::new(0.0),
        };
        for s in [
            &mut voice.tune,
            &mut voice.material,
            &mut voice.brightness,
            &mut voice.level,
        ] {
            s.set_time(sample_rate, 0.020);
        }
        voice.decay.set_time(sample_rate, 0.010);
        for fade in &mut voice.fades {
            fade.set_time(sample_rate, MODULE_FADE_S);
        }
        voice.set_params(&params);
        voice.snap_smoothers();
        voice
    }

    fn snap_smoothers(&mut self) {
        self.tune.jump(self.params.tune_semitones);
        self.material.jump(self.params.material);
        self.brightness.jump(self.params.brightness);
        self.level.jump(self.params.level);
        self.decay.jump(self.decay_target());
        for (fade, on) in self.fades.iter_mut().zip(self.on) {
            fade.jump(if on { 1.0 } else { 0.0 });
        }
    }

    fn decay_target(&self) -> f32 {
        if self.gate {
            self.params.decay_s
        } else {
            self.params.decay_s.min(self.params.release_s)
        }
    }

    pub fn set_params(&mut self, params: &VoiceParams) {
        self.params = params.sanitized();
        self.tune.set_target(self.params.tune_semitones);
        self.material.set_target(self.params.material);
        self.brightness.set_target(self.params.brightness);
        self.level.set_target(self.params.level);
        self.decay.set_target(self.decay_target());
        self.exciter.set_params(&self.params.excite);
        // 27,6 = 4 * ln(1000); Herleitung in `Exciter::set_noise_scale`.
        let noise_scale = libm::sqrtf(27.631_021 / (self.sample_rate * self.params.decay_s));
        self.exciter.set_noise_scale(noise_scale);
        self.noise_scale = noise_scale;
        self.grains.set_params(&self.params.grains);
        if self.params.grains.level <= 0.0 {
            // Bei Level 0 läuft der Pool nicht mehr weiter (siehe `render`); laufende Grains blieben
            // sonst für immer aktiv und die Stimme würde nie still. Sie sind ohnehin unhörbar.
            self.grains.clear();
        }
        self.memory_grains.set_params(&self.params.grains, &self.params.memory);
        if self.params.memory.amount <= 0.0 {
            // Wie bei den Sample-Grains: ohne Rückführung läuft der Pool nicht weiter (siehe `render`).
            self.memory_grains.clear();
        }
        self.osc.set_params(&self.params.osc);
        self.osc.set_release(self.params.release_s);
        self.patch = self.params.patch;
        self.on = self.params.modules.as_array();
        for (fade, on) in self.fades.iter_mut().zip(self.on) {
            fade.set_target(if on { 1.0 } else { 0.0 });
        }
    }

    pub fn note_on(&mut self, note: u8, velocity: f32) {
        // Nicht endliche Anschlagstärke ist ein Fehler des Aufrufers; mittlere Stärke ist harmlos.
        let velocity = if velocity.is_finite() { velocity } else { 0.5 };
        self.note = note.min(127);
        self.gate = true;
        if !self.active {
            // Aus der Stille beginnt die Note mit den aktuellen Parametern. In Stille laufen die
            // Glätter nicht; ohne Snap glitte die erste Note von veralteten Werten (bis ca. 100 ms).
            self.snap_smoothers();
        }
        self.active = true;
        self.quiet_samples = 0;
        self.decay.set_target(self.decay_target());
        self.control_counter = 0; // Resonator sofort auf die neue Note stimmen
        if self.on[EXC] {
            self.exciter.trigger(velocity); // ein ausgeschalteter Anreger feuert später keinen verspäteten Impuls
        }
        self.osc.note_on(velocity);
        self.velocity = velocity.clamp(0.0, 1.0);
        self.grains.retrigger();
        self.memory_grains.retrigger();
    }

    /// Lässt die Stimme nur ausklingen, wenn `note` die aktuelle Note ist.
    pub fn note_off(&mut self, note: u8) {
        if self.gate && note.min(127) == self.note {
            self.gate = false;
            self.exciter.release();
            self.osc.note_off();
            self.decay.set_target(self.decay_target());
        }
    }

    /// Zustand wie bei einer neuen Stimme mit den aktuellen Parametern: stumm, Zufallsstrom am
    /// Anfang, Glätter auf den Zielwerten. Gleiche Ereignisse ergeben danach dieselbe Ausgabe.
    pub fn reset(&mut self) {
        self.all_sound_off();
        self.exciter.reseed();
        self.grains.reseed();
        self.memory.clear();
        self.memory_grains.clear();
        self.memory_grains.reseed();
        self.leveler.reset();
        self.snap_smoothers();
        self.control_counter = 0;
    }

    pub fn all_sound_off(&mut self) {
        self.gate = false;
        self.active = false;
        self.exciter.reset();
        self.grains.clear();
        self.memory_grains.clear();
        self.leveler.reset();
        self.resonator.reset();
        self.osc.reset();
        self.res_feedback = 0.0;
        self.res_running = false;
        self.quiet_samples = 0;
    }

    /// Leert nur das Gedächtnis (Ring, Noten, Schreibpfad); Resonator und Sample-Grains laufen weiter.
    /// Laufende Gedächtnis-Grains lesen danach Stille und enden von selbst.
    pub fn clear_memory(&mut self) {
        self.memory.clear();
    }

    /// Größe des Gedächtnisrings auf dem Heap in Bytes.
    pub fn memory_heap_bytes(&self) -> usize {
        self.memory.heap_bytes()
    }

    /// Anzahl der seit dem Anlegen oder dem letzten Leeren aufgenommenen Samples.
    pub fn memory_written(&self) -> u64 {
        self.memory.written()
    }

    pub fn is_silent(&self) -> bool {
        !self.active
    }

    pub fn active_modes(&self) -> usize {
        self.resonator.active_modes()
    }

    fn update_resonator(&mut self) {
        let semis = self.note as f32 - 69.0 + self.tune.value();
        let f0 = 440.0 * libm::exp2f(semis / 12.0);
        self.resonator.configure(&ResonatorShape {
            f0_hz: f0,
            material: self.material.value(),
            brightness: self.brightness.value(),
            decay_s: self.decay.value(),
        });
        self.resonator.flush_denormals();
        let peak = self.resonator.peak_resonance().max(1e-4);
        // Die Verstärkung eines Modus bei Resonanz ist etwa `peak · fs / (2 ln 1000)`; die Kehrwert-Verstärkung `unit`
        // macht daraus Einheitsverstärkung.
        let unit = 2.0 * LN_1000 / (peak * self.sample_rate);
        self.res_fb_gain = RES_FEEDBACK_AMOUNT * unit;
        self.res_in_gain = unit;
    }

    fn update_oscillator(&mut self) {
        let semis = self.note as f32 - 69.0 + self.tune.value() + self.params.osc.tune_semitones;
        self.osc.set_frequency(440.0 * libm::exp2f(semis / 12.0));
    }

    /// Schreibt Mono-Audio nach `out` (überschreibt). `sample` speist die Grains (siehe `GrainParams`).
    /// Auswertungsreihenfolge und Verzögerungen: docs/design.md, Abschnitt 18.3.
    pub fn render(&mut self, sample: &SampleView<'_>, out: &mut [f32]) {
        self.render_inner(sample, out, None);
    }

    /// Wie `render`, und `tap` bekommt zusätzlich den Messpunkt `probe` (docs/design.md, Abschnitt 23.2). Der Klang
    /// ändert sich dadurch nicht. `tap` ist mindestens so lang wie `out`.
    pub fn render_tapped(&mut self, sample: &SampleView<'_>, out: &mut [f32], probe: Probe, tap: &mut [f32]) {
        assert!(tap.len() >= out.len(), "der Messpunktpuffer ist kürzer als der Block");
        let n = out.len();
        self.render_inner(sample, out, Some((probe, &mut tap[..n])));
    }

    fn render_inner(&mut self, sample: &SampleView<'_>, out: &mut [f32], mut tap: Option<(Probe, &mut [f32])>) {
        if !self.active {
            out.fill(0.0);
            if let Some((_, t)) = tap {
                t.fill(0.0);
            }
            return;
        }
        let hold = (self.sample_rate * SILENCE_HOLD_S) as u32;
        let mem_amount = self.params.memory.amount;
        let writing = !self.params.memory.freeze;
        let patch = self.patch;
        for i in 0..out.len() {
            let fade: [f32; 5] = core::array::from_fn(|k| self.fades[k].next());
            let live: [bool; 5] = core::array::from_fn(|k| self.on[k] || fade[k] > FADE_FLOOR);

            if self.control_counter == 0 {
                if live[RES] {
                    self.update_resonator();
                }
                if live[OSC] {
                    self.update_oscillator();
                }
            }
            self.control_counter = (self.control_counter + 1) % CONTROL_PERIOD;

            self.tune.next();
            self.material.next();
            self.brightness.next();
            self.decay.next();
            let level = self.level.next();

            // Quellen vor dem Resonator. `None`: das Modul liefert nichts (aus oder ohne Pegel).
            let mut src: [Option<f32>; 5] = [None; 5];
            if live[EXC] {
                src[EXC] = Some(self.exciter.next() * fade[EXC]);
            }
            if live[OSC] {
                src[OSC] = Some(self.osc.next() * fade[OSC]);
            }
            if live[GRN] && self.params.grains.level > 0.0 {
                // Skalierung wie beim Rauschen (Abschnitt 4.2), zusätzlich mit der Anschlagstärke.
                src[GRN] =
                    Some(self.grains.next(sample, self.note, self.gate) * self.noise_scale * self.velocity * fade[GRN]);
            }
            // `src[MEM]` ist auf den Eingang des Resonators und die Rückführung skaliert (wie Rauschen, 17.4); der
            // Ausgang bekommt `mem_out`, den Ringpegel (docs/design.md, 22.2). Sonst läge Memory → Ausgang um etwa 50 dB
            // unter dem Resonator.
            let mut mem_out = None;
            if live[MEM] && mem_amount > 0.0 {
                // Lesen vor Schreiben: mindestens ein Sample Verzögerung in der Rückführung (17.2).
                let replay = self.memory_grains.next(&self.memory, self.note, self.gate, writing);
                src[MEM] =
                    Some(replay * mem_amount * MEMORY_GAIN * self.noise_scale * self.leveler.gain() * fade[MEM]);
                mem_out = Some(replay * mem_amount * fade[MEM]);
            }

            // Resonator. Die Eigenrückführung (RES → RES) kommt vom vorigen Sample und steht in der Summe zuletzt.
            // Der Oszillator ist ein Dauerton: Ohne Normierung verstärkte ihn der Resonator in der Stimmung um Tausende
            // (docs/design.md, 18.8 und 19.2). Nur dieser Weg; die Summen für Gedächtnis und Ausgang sehen `src`.
            let osc_raw = src[OSC];
            src[OSC] = osc_raw.map(|v| v * self.res_in_gain);
            let mut x = route(patch, Dst::Res, &src);
            src[OSC] = osc_raw;
            if patch.has(Src::Res, Dst::Res) {
                mix(&mut x, self.res_feedback);
            }
            if live[RES] {
                self.res_running = true;
                let r = self.resonator.process(x.unwrap_or(0.0)) * fade[RES];
                src[RES] = Some(r);
                self.res_feedback = if patch.has(Src::Res, Dst::Res) {
                    self.res_fb_gain * RES_FEEDBACK_CEILING * soft_limit(r / RES_FEEDBACK_CEILING)
                } else {
                    0.0
                };
            } else if self.res_running {
                // Ausgeblendet: sauber zurücksetzen, damit das Wiedereinschalten still beginnt.
                self.res_running = false;
                self.resonator.reset();
                self.res_feedback = 0.0;
            }

            // Gedächtnis schreiben. Vor `level`: der Pegelregler soll die Rückführung nicht verändern.
            if live[MEM] {
                let m_in = route(patch, Dst::Mem, &src).unwrap_or(0.0);
                self.leveler.update(m_in);
                if writing {
                    self.memory.write(m_in, self.note);
                }
            }

            src[MEM] = mem_out;
            let y = route(patch, Dst::Out, &src).unwrap_or(0.0) * level;
            out[i] = soft_limit(y);
            if let Some((probe, t)) = tap.as_mut() {
                // `src[OSC]` wurde nach dem Resonator zurückgesetzt (`osc_raw`), `src[MEM]` ist `mem_out`.
                t[i] = match probe {
                    Probe::Exc => src[EXC],
                    Probe::Osc => src[OSC],
                    Probe::Grn => src[GRN],
                    Probe::Mem => src[MEM],
                    Probe::Res => src[RES],
                    Probe::Out => Some(out[i]),
                }
                .unwrap_or(0.0);
            }

            if !self.gate
                && (!live[EXC] || self.exciter.is_idle())
                && (!live[OSC] || self.osc.is_idle())
                && (!live[GRN] || self.grains.is_idle())
                && (!live[MEM] || self.memory_grains.is_idle())
                && y.abs() < SILENCE_THRESHOLD
            {
                self.quiet_samples += 1;
                if self.quiet_samples >= hold {
                    self.active = false;
                    self.resonator.reset();
                    self.exciter.reset();
                    self.grains.clear();
                    self.memory_grains.clear();
                    self.leveler.reset();
                    self.osc.reset();
                    self.res_feedback = 0.0;
                    self.res_running = false;
                    // Der Rest des Blocks ist still und wird nicht mehr verarbeitet: genau wie ein späterer
                    // Aufruf mit `!active` (sonst hinge der Zustand, etwa die Schreibposition im Gedächtnis,
                    // von der Blockgröße des Hosts ab).
                    out[i..].fill(0.0);
                    if let Some((_, t)) = tap.as_mut() {
                        t[i..].fill(0.0); // wie `out`, damit der Messpunkt `Out` genau die Ausgabe ist
                    }
                    return;
                }
            } else {
                self.quiet_samples = 0;
            }
        }
    }
}
