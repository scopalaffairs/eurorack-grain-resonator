//! DSP-Kern des Eurorack Grain Resonators.
//!
//! Kein `std`, keine Allokation, keine Datei-/Plugin-/UI-Typen (docs/design.md, Abschnitt 3).
#![no_std]
#![forbid(unsafe_code)]

// Der Gedächtnisring wird einmal beim Anlegen der Engine auf dem Heap angelegt, nie im Audiopfad
// (docs/design.md, Abschnitt 3.1 und 17.1).
extern crate alloc;

pub mod engine;
pub mod exciter;
pub mod grain;
pub mod limiter;
pub mod memory;
pub mod modes;
pub mod oscillator;
pub mod params;
pub mod patch;
pub mod resonator;
pub mod rng;
pub mod smooth;
pub mod voice;
