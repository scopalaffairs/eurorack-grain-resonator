//! Anregung des Resonators: Einzelimpuls plus Rauschen mit abklingender Hülle.
//! docs/design.md, Abschnitt 4.

use crate::params::{sanitize_sample_rate, ExciteParams};
use crate::rng::Pcg32;

/// Zeitkonstante, mit der das Rauschen nach Note-off ausgeblendet wird.
const RELEASE_S: f32 = 0.02;

#[derive(Clone, Debug)]
pub struct Exciter {
    sample_rate: f32,
    seed: u64,
    rng: Pcg32,
    params: ExciteParams,
    decay_coeff: f32,
    release_coeff: f32,
    env: f32,
    gate: bool,
    velocity: f32,
    pending_impulse: f32,
    noise_scale: f32,
}

impl Exciter {
    pub fn new(sample_rate: f32, seed: u64) -> Self {
        let sample_rate = sanitize_sample_rate(sample_rate);
        let mut e = Self {
            sample_rate,
            seed,
            rng: Pcg32::new(seed, 0x4558_4349), // Stream "EXCI"
            params: ExciteParams::default(),
            decay_coeff: 0.0,
            release_coeff: 1.0 - libm::expf(-1.0 / (sample_rate * RELEASE_S)),
            env: 0.0,
            gate: false,
            velocity: 0.0,
            pending_impulse: 0.0,
            noise_scale: 1.0,
        };
        e.set_params(&ExciteParams::default());
        e
    }

    pub fn set_params(&mut self, params: &ExciteParams) {
        self.params = params.sanitized();
        self.decay_coeff =
            1.0 - libm::expf(-1.0 / (self.sample_rate * self.params.noise_decay_ms * 0.001));
    }

    /// Skaliert nur das Rauschen (der Impuls bleibt unverändert).
    ///
    /// Dauerrauschen in einen Resonator mit Abklingzeit T60 ergibt pro Mode einen Effektivwert von
    /// etwa `sigma * w * sqrt(fs * T60 / 27,6)`. Die Stimme gleicht das mit
    /// `sqrt(27,6 / (fs * T60))` aus, damit `noise = 1` unabhängig von `decay` ähnlich laut bleibt.
    pub fn set_noise_scale(&mut self, scale: f32) {
        self.noise_scale = if scale.is_finite() { scale.clamp(0.0, 1.0) } else { 1.0 };
    }

    /// Anschlag. `velocity` in 0..=1.
    pub fn trigger(&mut self, velocity: f32) {
        self.velocity = velocity.clamp(0.0, 1.0);
        self.pending_impulse = self.params.impulse * self.velocity;
        self.env = 1.0;
        self.gate = true;
    }

    pub fn release(&mut self) {
        self.gate = false;
    }

    /// Setzt den Zufallsstrom auf den Anfang zurück (gleicher Seed, gleiche Folge).
    pub fn reseed(&mut self) {
        self.rng = Pcg32::new(self.seed, 0x4558_4349);
    }

    pub fn reset(&mut self) {
        self.env = 0.0;
        self.gate = false;
        self.pending_impulse = 0.0;
    }

    /// Hülle ausgeklungen und kein Impuls ausstehend.
    pub fn is_idle(&self) -> bool {
        !self.gate && self.pending_impulse == 0.0 && self.env < 1e-5
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        let impulse = core::mem::take(&mut self.pending_impulse);
        let (target, coeff) = if self.gate {
            (self.params.noise_sustain, self.decay_coeff)
        } else {
            (0.0, self.release_coeff)
        };
        self.env += (target - self.env) * coeff;
        if self.env < 1e-9 {
            self.env = 0.0;
        }
        let noise = self.rng.next_bipolar()
            * self.env
            * self.params.noise
            * self.velocity
            * self.noise_scale;
        impulse + noise
    }
}
