//! Modalbank: Summe von Zweipol-Bandpässen (TPT-Zustandsvariablenfilter).
//! docs/design.md, Abschnitt 4.2.

use crate::modes::ratio_for_material;
use crate::params::sanitize_sample_rate;
use core::f32::consts::PI;

/// Obergrenze der Moden pro Resonator (feste Speichergrenze, keine Allokation).
pub const MAX_MODES: usize = 32;

/// Moden oberhalb dieses Anteils der Samplerate werden abgeschaltet.
pub const MAX_FREQ_RATIO: f32 = 0.45;

/// ln(1000): Faktor für 60 dB Abklingen.
const LN_1000: f32 = 6.907_755;

/// Ein Resonanzmode. Ein Einheitsimpuls (ein Sample mit Wert 1) regt eine Schwingung mit der
/// Spitzenamplitude `weight` an, die in `t60` Sekunden um 60 dB abklingt.
///
/// Die Impulsantwort des TPT-Filters beginnt mit `weight / 2` und erreicht beim zweiten Sample
/// bereits `weight`; deshalb die Verstärkung `weight / (2 * a2)`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mode {
    a1: f32,
    a2: f32,
    a3: f32,
    gain: f32,
    ic1: f32,
    ic2: f32,
}

impl Mode {
    /// Berechnet die Koeffizienten. Der Filterzustand bleibt erhalten, damit Änderungen
    /// während des Klingens keine Sprünge erzeugen.
    ///
    /// Voraussetzung: `0 < freq_hz < sample_rate / 2`, `t60 > 0`. Die Funktion klemmt zur Sicherheit.
    pub fn configure(&mut self, sample_rate: f32, freq_hz: f32, t60: f32, weight: f32) {
        let sample_rate = sanitize_sample_rate(sample_rate);
        let f = freq_hz.clamp(1.0, sample_rate * 0.499);
        let t60 = t60.max(1e-4);
        let g = libm::tanf(PI * f / sample_rate);
        // Polradius des TPT-Filters: r^2 = (1 + g^2 - g*k) / (1 + g^2 + g*k). Soll r^(t60*fs) = 1e-3
        // gelten, folgt k = (1 + g^2) / g * tanh(ln(1000) / (t60 * fs)). Für kleine g entspricht das
        // ln(1000) / (pi * f * t60); nahe Nyquist wäre diese einfachere Formel um ein Vielfaches
        // zu lang (bei 0,44*fs etwa 8-mal). Die Klemme k <= 2 hält den Filter stabil (k < (1+g^2)/g).
        let k = ((1.0 + g * g) / g * libm::tanhf(LN_1000 / (t60 * sample_rate))).clamp(1e-6, 2.0);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        // Der Zustand `ic1` ist geschwindigkeitsartig und wächst mit g. Beim Umstimmen mitskalieren,
        // sonst ändert sich die Ausgangsamplitude ungefähr mit 1/f (zwei Oktaven tiefer: 4x lauter).
        // Die Ausgabe bleibt dabei stetig (bis auf den kleinen Unterschied von a1).
        if self.a2 > 0.0 {
            self.ic1 *= a2 / self.a2;
        }
        self.a1 = a1;
        self.a2 = a2;
        self.a3 = g * a2;
        self.gain = weight / (2.0 * a2);
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        self.gain * v1
    }

    pub fn reset(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }

    /// Setzt sehr kleine Zustände auf 0, damit keine Denormalzahlen entstehen.
    pub fn flush_denormals(&mut self) {
        if self.ic1.abs() < 1e-18 {
            self.ic1 = 0.0;
        }
        if self.ic2.abs() < 1e-18 {
            self.ic2 = 0.0;
        }
    }
}

/// Parameter der Modalbank.
#[derive(Clone, Copy, Debug)]
pub struct ResonatorShape {
    pub f0_hz: f32,
    /// 0..=1: harmonisch → Rohr → Stab → Platte.
    pub material: f32,
    /// 0..=1: dunkel (hohe Moden leise und kurz) → hell.
    pub brightness: f32,
    /// Abklingzeit (60 dB) der Grundmode in Sekunden.
    pub decay_s: f32,
}

#[derive(Clone, Debug)]
pub struct Resonator {
    sample_rate: f32,
    modes: [Mode; MAX_MODES],
    active: usize,
    /// Größte Resonanzstärke `Gewicht · T60` aller Moden in Sekunden (siehe `peak_resonance`).
    peak_resonance: f32,
}

impl Resonator {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sanitize_sample_rate(sample_rate),
            modes: [Mode::default(); MAX_MODES],
            active: 0,
            peak_resonance: 0.0,
        }
    }

    pub fn active_modes(&self) -> usize {
        self.active
    }

    /// Größte Resonanzstärke `Gewicht · T60` aller Moden in Sekunden. Die Verstärkung eines Modus bei seiner
    /// Mittenfrequenz ist etwa `Gewicht · T60 · fs / (2 · ln 1000)`; daraus folgt, wie stark eine Rückführung
    /// sein darf, bevor sie selbst schwingt (docs/design.md, 18.3).
    pub fn peak_resonance(&self) -> f32 {
        self.peak_resonance
    }

    /// Berechnet alle Moden neu. Zustände bleiben erhalten.
    pub fn configure(&mut self, shape: &ResonatorShape) {
        // Nicht endliche Eingaben würden die Filterzustände vergiften: lieber Stille.
        let finite = shape.f0_hz.is_finite()
            && shape.material.is_finite()
            && shape.brightness.is_finite()
            && shape.decay_s.is_finite();
        if !finite {
            self.reset();
            self.active = 0;
            self.peak_resonance = 0.0;
            return;
        }
        let f0 = shape.f0_hz.clamp(1.0, self.sample_rate * MAX_FREQ_RATIO);
        let brightness = shape.brightness.clamp(0.0, 1.0);
        let weight_slope = 1.6 - 1.3 * brightness;
        let damp_exp = 1.5 - 1.4 * brightness;
        let limit = self.sample_rate * MAX_FREQ_RATIO;

        let mut count = 0;
        let mut weight_sum = 0.0;
        let mut ratios = [0.0f32; MAX_MODES];
        for (i, slot) in ratios.iter_mut().enumerate() {
            let r = ratio_for_material(shape.material, i);
            if f0 * r >= limit {
                break;
            }
            *slot = r;
            weight_sum += libm::powf(r, -weight_slope);
            count = i + 1;
        }
        let mut peak_resonance = 0.0f32;
        for i in 0..count {
            let r = ratios[i];
            let weight = libm::powf(r, -weight_slope) / weight_sum;
            let t60 = (shape.decay_s * libm::powf(r, -damp_exp)).max(0.002);
            self.modes[i].configure(self.sample_rate, f0 * r, t60, weight);
            peak_resonance = peak_resonance.max(weight * t60);
        }
        self.peak_resonance = peak_resonance;
        // Abgeschaltete Moden stumm und ohne Restzustand lassen.
        for mode in &mut self.modes[count..self.active.max(count)] {
            mode.reset();
        }
        self.active = count;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let mut sum = 0.0;
        for mode in &mut self.modes[..self.active] {
            sum += mode.process(x);
        }
        sum
    }

    pub fn reset(&mut self) {
        for mode in &mut self.modes {
            mode.reset();
        }
    }

    pub fn flush_denormals(&mut self) {
        for mode in &mut self.modes[..self.active] {
            mode.flush_denormals();
        }
    }
}
