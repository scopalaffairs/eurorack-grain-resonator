//! Frequenzverhältnisse der Resonatormoden ("Material"). docs/design.md, Abschnitt 4.2.
//!
//! Alle Tabellen liefern für Mode 1 exakt das Verhältnis 1.0, damit `f0` die Grundfrequenz ist,
//! und sind streng monoton steigend.

use core::f32::consts::PI;

/// Anzahl der Materialtabellen: harmonisch, ungeradzahlig (Rohr), freier Stab, inharmonische Platte.
pub const TABLES: usize = 4;

/// Verhältnis `f_n / f_0` der Mode `index` (0-basiert, Mode-Nummer n = index + 1) in Tabelle `table`.
pub fn ratio(table: usize, index: usize) -> f32 {
    let n = (index + 1) as f32;
    match table {
        0 => n,
        1 => 2.0 * n - 1.0,
        2 => {
            // Frei-freier Stab: (beta_n / beta_1)^2 mit beta_1 = 4.7300407, beta_n = (n + 0.5) * pi für n >= 2.
            let beta = |m: f32| if m < 1.5 { 4.730_040_7 } else { (m + 0.5) * PI };
            let r = beta(n) / beta(1.0);
            r * r
        }
        _ => {
            // Inharmonische Platte: n^1.6 plus feste, deterministische Störung, normiert auf Mode 1.
            // Die additive Störung (|0.4|) bleibt kleiner als der kleinste Modenabstand (> 2.0),
            // daher bleibt die Reihenfolge der Moden erhalten.
            let raw = |m: f32| libm::powf(m, 1.6) + 0.4 * libm::sinf(2.399 * m);
            raw(n) / raw(1.0)
        }
    }
}

/// Verhältnis für `material` in [0, 1]: lineare Überblendung benachbarter Tabellen.
pub fn ratio_for_material(material: f32, index: usize) -> f32 {
    let pos = material.clamp(0.0, 1.0) * (TABLES - 1) as f32;
    let lo = (pos as usize).min(TABLES - 2);
    let frac = pos - lo as f32;
    (1.0 - frac) * ratio(lo, index) + frac * ratio(lo + 1, index)
}
