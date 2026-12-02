//! Der Automat der Patchbay und die Kabel, ohne egui. Es gibt kein eigenes Kabelmodell: Kabel sind eine Darstellung
//! von `Patch::has(src, dst)`, die Auswahl einer Quelle ist das einzige, was die Ansicht sich merkt.

use ergr_dsp_core::patch::{Dst, Patch, Src};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchbayEvent {
    Source(Src),
    Destination(Dst),
    Cable(Src, Dst),
    FreePlate,
    Escape,
}

/// Die gewählte Quelle. Der Patch gehört nicht dazu: er wird mit jedem Ereignis hineingereicht und kann sich zwischen
/// zwei Ereignissen ändern (Preset geladen), ohne dass die Auswahl ungültig wird.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PatchbayState {
    pub selected: Option<Src>,
}

impl PatchbayState {
    /// Eine Quelle wählen (eine zweite ersetzt die erste), dann ein Ziel schaltet dieselbe Zelle wie die Matrix und leert
    /// die Auswahl; ein Ziel ohne Quelle tut nichts. Ein Kabel trennt genau seine Verbindung. Escape und die freie
    /// Platte brechen die Auswahl ab.
    pub fn handle(&mut self, event: PatchbayEvent, patch: Patch) -> Patch {
        match event {
            PatchbayEvent::Source(src) => {
                self.selected = Some(src);
                patch
            }
            PatchbayEvent::Destination(dst) => match self.selected.take() {
                Some(src) => patch.toggled(src, dst),
                None => patch,
            },
            PatchbayEvent::Cable(src, dst) => patch.with(src, dst, false),
            PatchbayEvent::FreePlate | PatchbayEvent::Escape => {
                self.selected = None;
                patch
            }
        }
    }
}

/// Die aktiven Verbindungen, je eine pro gesetztem Bit (auch Selbstverbindungen und mehrere Quellen an einem Ziel).
pub fn cables(patch: Patch) -> Vec<(Src, Dst)> {
    Src::ALL.into_iter().flat_map(|s| Dst::ALL.into_iter().map(move |d| (s, d))).filter(|(s, d)| patch.has(*s, *d)).collect()
}

pub fn src_label(src: Src) -> &'static str {
    match src {
        Src::Exc => "Exciter",
        Src::Osc => "Oscillator",
        Src::Grn => "Grains",
        Src::Mem => "Memory",
        Src::Res => "Resonator",
    }
}

pub fn dst_label(dst: Dst) -> &'static str {
    match dst {
        Dst::Res => "Resonator",
        Dst::Mem => "Memory Aufnahme",
        Dst::Out => "Output",
    }
}

/// Quelle und Ziel als Text (Tooltip, zugänglicher Name). Ein Pfeil im Text fehlt im egui-Standardfont und erschien als
/// leeres Kästchen (Rückmeldung vom 6. November 2026), deshalb „nach“.
pub fn cable_label(src: Src, dst: Dst) -> String {
    format!("{} nach {}", src_label(src), dst_label(dst))
}
