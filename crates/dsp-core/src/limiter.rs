//! Ausgangsschutz für die Stimme. Rein statisch (ohne Zustand), unter `KNEE` transparent.
//!
//! Schützt vor Summation bei schnellem Neuanschlagen. Beweist keine Stabilität interner
//! Rückwege (siehe docs/design.md, Abschnitt 4.1): der Resonator selbst ist linear und stabil
//! und wird davon unabhängig getestet.

pub const KNEE: f32 = 0.8;

/// Identisch bis `KNEE`, danach stetig differenzierbar mit Asymptote bei ±1.
/// `NaN` wird zu 0, ±∞ zu ±1; so erreicht nie ein nicht endlicher Wert den Ausgang.
#[inline]
pub fn soft_limit(x: f32) -> f32 {
    if x.is_nan() {
        return 0.0;
    }
    let a = x.abs();
    if a.is_infinite() {
        return if x < 0.0 { -1.0 } else { 1.0 };
    }
    if a <= KNEE {
        return x;
    }
    let range = 1.0 - KNEE;
    let over = a - KNEE;
    let limited = KNEE + range * over / (over + range);
    if x < 0.0 { -limited } else { limited }
}
