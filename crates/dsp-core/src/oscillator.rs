//! Oszillator mit vier Wellenformen und Hülle (docs/design.md, Abschnitt 18.3).
//! Säge und Puls laufen mit PolyBLEP, damit Aliasing das Spektrum nicht verfälscht.

use crate::params::{sanitize_sample_rate, OscParams, Wave};

const ATTACK_S: f32 = 0.002;
/// Größter Phasenschritt pro Sample (0,45 der Samplerate); darüber ist die Korrektur sinnlos.
const MAX_STEP: f32 = 0.45;
/// ln(1000): Ausklingzeit T60 = Zeitkonstante · ln(1000).
const LN_1000: f32 = 6.907_755;
/// Unter diesem Hüllenwert nach Note-off ist der Oszillator still.
const IDLE_LEVEL: f32 = 1e-5;

#[derive(Clone, Debug)]
pub struct Oscillator {
    sample_rate: f32,
    params: OscParams,
    phase: f32,
    step: f32,
    env: f32,
    gate: bool,
    velocity: f32,
    attack_coeff: f32,
    release_coeff: f32,
}

impl Oscillator {
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = sanitize_sample_rate(sample_rate);
        let mut o = Self {
            sample_rate,
            params: OscParams::DEFAULT,
            phase: 0.0,
            step: 0.0,
            env: 0.0,
            gate: false,
            velocity: 0.0,
            attack_coeff: 1.0 - libm::expf(-1.0 / (sample_rate * ATTACK_S)),
            release_coeff: 0.0,
        };
        o.set_release(0.3);
        o
    }

    pub fn set_params(&mut self, params: &OscParams) {
        self.params = params.sanitized();
    }

    /// Ausklingzeit nach Note-off (T60) in Sekunden.
    pub fn set_release(&mut self, seconds: f32) {
        let tau = seconds.max(0.001) / LN_1000; // `max` ignoriert NaN
        self.release_coeff = 1.0 - libm::expf(-1.0 / (self.sample_rate * tau));
    }

    /// Nicht endliche Werte werden ignoriert, negative und zu hohe geklemmt.
    pub fn set_frequency(&mut self, hz: f32) {
        if hz.is_finite() {
            self.step = (hz / self.sample_rate).clamp(0.0, MAX_STEP);
        }
    }

    pub fn note_on(&mut self, velocity: f32) {
        self.velocity = if velocity.is_finite() { velocity.clamp(0.0, 1.0) } else { 0.5 };
        self.phase = 0.0;
        self.gate = true;
    }

    pub fn note_off(&mut self) {
        self.gate = false;
    }

    pub fn reset(&mut self) {
        self.env = 0.0;
        self.gate = false;
        self.phase = 0.0;
    }

    pub fn is_idle(&self) -> bool {
        !self.gate && self.env == 0.0
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        let (target, coeff) = if self.gate { (1.0, self.attack_coeff) } else { (0.0, self.release_coeff) };
        self.env += (target - self.env) * coeff;
        if !self.gate && self.env < IDLE_LEVEL {
            self.env = 0.0;
            return 0.0;
        }
        let (t, dt) = (self.phase, self.step);
        let raw = match self.params.wave {
            Wave::Sine => libm::sinf(core::f32::consts::TAU * t),
            // shortcut: Dreieck ohne PolyBLAMP, bei Aliasing im Spektrum (5b) nachrüsten.
            Wave::Triangle => {
                // Um eine Viertelperiode verschoben, damit er wie der Sinus bei 0 beginnt.
                let u = if t + 0.75 >= 1.0 { t - 0.25 } else { t + 0.75 };
                4.0 * (u - 0.5).abs() - 1.0
            }
            // shortcut: Zweipunkt-PolyBLEP, die Aliasspitze direkt unter Nyquist liegt nur 8 bis 24 dB unter der
            // naiven Säge; bei Bedarf (5b zeigt es im Spektrum) Vierpunkt-PolyBLEP oder Oversampling.
            Wave::Saw => 2.0 * t - 1.0 - poly_blep(t, dt),
            Wave::Pulse => {
                let half = if t + 0.5 >= 1.0 { t - 0.5 } else { t + 0.5 };
                (if t < 0.5 { 1.0 } else { -1.0 }) + poly_blep(t, dt) - poly_blep(half, dt)
            }
        };
        self.phase += dt;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        raw * self.env * self.params.level * self.velocity
    }
}

/// Zweipunkt-PolyBLEP: Korrektur der Sprungstelle bei `t = 0` (Phase in 0..1, Schritt `dt`).
#[inline]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        return 0.0;
    }
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}
