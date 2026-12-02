//! Einpol-Glättung für Parameter (docs/design.md, Abschnitt 5).

#[derive(Clone, Copy, Debug)]
pub struct Smoother {
    value: f32,
    target: f32,
    coeff: f32,
}

impl Smoother {
    /// Ohne `set_time` springt der Wert sofort (Koeffizient 1).
    pub fn new(value: f32) -> Self {
        Self {
            value,
            target: value,
            coeff: 1.0,
        }
    }

    pub fn set_time(&mut self, sample_rate: f32, seconds: f32) {
        self.coeff = if !(seconds > 0.0) || !(sample_rate > 0.0) || !sample_rate.is_finite() {
            1.0
        } else {
            1.0 - libm::expf(-1.0 / (sample_rate * seconds))
        };
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Setzt Wert und Ziel, ohne zu gleiten.
    pub fn jump(&mut self, value: f32) {
        self.value = value;
        self.target = value;
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn next(&mut self) -> f32 {
        let stepped = self.value + (self.target - self.value) * self.coeff;
        // Bleibt der Schritt unter der f32-Auflösung stehen, rastet der Wert aufs Ziel ein.
        self.value = if stepped == self.value {
            self.target
        } else {
            stepped
        };
        self.value
    }
}
