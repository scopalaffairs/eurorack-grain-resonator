//! Native Oberfläche nach dem Petrol-Entwurf (docs/superpowers/specs/2026-11-07-grain-resonator-interface-design.md).
//! Die Eingabelogik liegt ohne egui und ohne Host in eigenen Einheiten, damit sie testbar bleibt.

pub mod gestures;
pub mod header;
pub mod layout;
pub mod modules;
pub mod palette;
pub mod param_edit;
pub mod patchbay;
pub mod plate;
pub mod routing;
pub mod widgets;
