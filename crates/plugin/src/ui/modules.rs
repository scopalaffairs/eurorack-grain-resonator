//! Der Inhalt der sechs Platten: Exciter, Oscillator, Grains (mit der Quelle), Memory, Resonator und Out. Die Regler
//! sitzen auf den Mittelpunkten des Entwurfs (`index.html`, Funktion `front`); jede Funktion berechnet ihren
//! `ModuleState` aus Schalter und Patch und reicht ihn an `plate`.

use crate::core::ClearFlag;
use crate::params::{ErgrParams, OscWave};
use crate::samples::SampleChoice;
use crate::ui::gestures::{apply, UiHost};
use crate::ui::layout::Region;
use crate::ui::palette::{INK, INK_OFF, INK_SOFT, TRACE};
use crate::ui::param_edit::Edit;
use crate::ui::plate::{module_state, plate, spaced_text, ModuleState, ModuleSwitch};
use crate::ui::widgets::*;
use egui::{pos2, vec2, Align2, ComboBox, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, Ui, UiBuilder};
use ergr_dsp_core::patch::{Dst, Patch, Src};
use nice_plug::prelude::Param;

/// Die Quelle der Grains, wie die Oberfläche sie zeigt.
pub struct SourceView<'a> {
    pub choices: &'a [SampleChoice],
    /// Die gespeicherte Auswahl als Text (`synth:noise`, `file:<Name>`).
    pub current: String,
    /// Ladezustand oder Fehler des Sampleladens.
    pub status: String,
}

pub enum SourceAction {
    Pick(String),
    OpenFolder,
    Refresh,
}

fn knob_at<P: Param>(ui: &mut Ui, center: (f32, f32), size: KnobSize, label: &str, param: &P, host: &UiHost, enabled: bool)
where
    P::Plain: Into<f64>,
{
    knob(ui, knob_rect_at(pos2(center.0, center.1), size), label, size, param, host, enabled);
}

pub fn exciter(ui: &mut Ui, p: &ErgrParams, host: &UiHost, patch: Patch) {
    let state = module_state(p.exc_on.value(), patch, Src::Exc);
    plate(ui, Region::Exciter, "01", "EXCITER", Some(ModuleSwitch { param: &p.exc_on, host, state }), |ui, on| {
        knob_at(ui, (86.0, 217.0), KnobSize::Small, "Impulse", &p.impulse, host, on);
        knob_at(ui, (196.0, 217.0), KnobSize::Small, "Noise", &p.noise, host, on);
        knob_at(ui, (86.0, 338.0), KnobSize::Small, "Noise Decay", &p.noise_decay, host, on);
        knob_at(ui, (196.0, 338.0), KnobSize::Small, "Sustain", &p.noise_sustain, host, on);
    });
}

const WAVES: [OscWave; 4] = [OscWave::Sine, OscWave::Triangle, OscWave::Saw, OscWave::Pulse];

pub fn wave_key_rect(index: usize) -> Rect {
    Rect::from_min_size(pos2(43.0 + 49.0 * index as f32, 460.0), vec2(43.0, 27.0))
}

pub fn oscillator(ui: &mut Ui, p: &ErgrParams, host: &UiHost, patch: Patch) {
    let state = module_state(p.osc_on.value(), patch, Src::Osc);
    plate(ui, Region::Oscillator, "02", "OSCILLATOR", Some(ModuleSwitch { param: &p.osc_on, host, state }), |ui, on| {
        host.open.touch(nice_plug::prelude::Param::as_ptr(&p.osc_wave));
        for (i, wave) in WAVES.into_iter().enumerate() {
            let response = wave_key_when(ui, wave_key_rect(i), wave, p.osc_wave.value() == wave, on);
            if on && response.clicked() {
                apply(host, &p.osc_wave, &[Edit::Begin, Edit::Set(p.osc_wave.preview_normalized(wave)), Edit::End]);
            }
        }
        knob_at(ui, (86.0, 553.0), KnobSize::Small, "Level", &p.osc_level, host, on);
        knob_at(ui, (196.0, 553.0), KnobSize::Small, "Tune", &p.osc_tune, host, on);
    });
}

/// Das Feld der Grain-Quelle.
pub fn source_rect() -> Rect {
    Rect::from_min_size(pos2(281.0, 187.0), vec2(300.0, 31.0))
}

fn link(ui: &mut Ui, pos: Pos2, anchor: Align2, text: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(12.0), INK_SOFT);
    let rect = anchor.anchor_size(pos, galley.size());
    let response = ui.interact(rect, Id::new(("ergr-link", text)), Sense::click());
    ui.painter().galley(rect.min, galley, INK_SOFT);
    ui.painter().hline(rect.x_range(), rect.bottom() - 1.0, Stroke::new(1.0, INK_SOFT));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn source_field(ui: &mut Ui, source: &SourceView) -> Option<SourceAction> {
    let mut action = None;
    let full = SampleChoice::parse(&source.current).map(|c| c.label()).unwrap_or_else(|| format!("(unbekannt) {}", source.current));
    let shown = fit_text(ui.painter(), &full, FontId::proportional(14.0), source_rect().width() - 40.0);
    ui.scope_builder(UiBuilder::new().max_rect(source_rect()), |ui| {
        dark_field_style(ui, source_rect().height());
        let combo = ComboBox::from_id_salt("sample").width(source_rect().width()).selected_text(shown).show_ui(ui, |ui| {
            for choice in source.choices {
                let encoded = choice.encode();
                if ui.selectable_label(encoded == source.current, choice.label()).clicked() {
                    action = Some(SourceAction::Pick(encoded));
                }
            }
        });
        let tip = if source.status.is_empty() { full } else { format!("{full}\n{}", source.status) };
        combo.response.on_hover_text(tip);
    });
    action
}

pub fn grains(ui: &mut Ui, p: &ErgrParams, host: &UiHost, patch: Patch, source: &SourceView) -> Option<SourceAction> {
    let state = module_state(p.grn_on.value(), patch, Src::Grn);
    let mut action = None;
    plate(ui, Region::Grains, "03", "GRAINS", Some(ModuleSwitch { param: &p.grn_on, host, state }), |ui, on| {
        spaced_text(ui.painter(), pos2(281.0, 178.0), Align2::LEFT_CENTER, "QUELLE", 11.0, INK_SOFT, 1.0);
        // Die Quelle bleibt auch bei ausgeschalteten Grains erreichbar.
        action = source_field(ui, source);
        if link(ui, pos2(284.0, 237.0), Align2::LEFT_CENTER, "Ordner öffnen").clicked() {
            action = Some(SourceAction::OpenFolder);
        }
        if link(ui, pos2(578.0, 237.0), Align2::RIGHT_CENTER, "Neu einlesen").clicked() {
            action = Some(SourceAction::Refresh);
        }
        let k = KnobSize::Small;
        knob_at(ui, (327.0, 300.0), k, "Position", &p.grain_position, host, on);
        knob_at(ui, (431.0, 300.0), k, "Size", &p.grain_size, host, on);
        knob_at(ui, (535.0, 300.0), k, "Density", &p.grain_density, host, on);
        knob_at(ui, (327.0, 431.0), k, "Jitter", &p.grain_jitter, host, on);
        knob_at(ui, (431.0, 431.0), k, "Rate", &p.grain_rate, host, on);
        knob_at(ui, (535.0, 431.0), k, "Level", &p.grain_level, host, on);
        knob_at(ui, (369.0, 554.0), k, "Key Follow", &p.grain_key_follow, host, on);
        knob_at(ui, (495.0, 554.0), k, "Root Note", &p.grain_root, host, on);
    });
    action
}

pub fn freeze_rect() -> Rect {
    Rect::from_min_size(pos2(625.0, 526.0), vec2(94.0, 35.0))
}

pub fn clear_rect() -> Rect {
    Rect::from_min_size(pos2(730.0, 526.0), vec2(94.0, 35.0))
}

pub fn memory(ui: &mut Ui, p: &ErgrParams, host: &UiHost, patch: Patch, clear: &ClearFlag) {
    let state = module_state(p.mem_on.value(), patch, Src::Mem);
    plate(ui, Region::Memory, "04", "MEMORY", Some(ModuleSwitch { param: &p.mem_on, host, state }), |ui, on| {
        knob_at(ui, (725.0, 257.0), KnobSize::Memory, "Amount", &p.memory, host, on);
        knob_at(ui, (670.0, 434.0), KnobSize::Normal, "Time", &p.memory_time, host, on);
        knob_at(ui, (781.0, 434.0), KnobSize::Normal, "Order", &p.order, host, on);
        let frozen = p.freeze.value();
        host.open.touch(nice_plug::prelude::Param::as_ptr(&p.freeze));
        if key_when(ui, freeze_rect(), "FREEZE", frozen, on).clicked() {
            apply(host, &p.freeze, &[Edit::Begin, Edit::Set(if frozen { 0.0 } else { 1.0 }), Edit::End]);
        }
        if key_when(ui, clear_rect(), "LEEREN", false, on).clicked() {
            clear.request();
        }
        // Freeze hält die Aufnahme an, nicht die Wiedergabe: der Text sagt es, die Leuchte ergänzt es.
        let painter = ui.painter();
        lamp_with(painter, pos2(637.0, 586.0), !frozen, TRACE);
        let text = if frozen { "EINGEFROREN" } else { "AUFNAHME FREI" };
        spaced_text(painter, pos2(653.0, 586.0), Align2::LEFT_CENTER, text, 11.0, if on { INK } else { INK_OFF }, 0.8);
    });
}

fn join(names: impl Iterator<Item = &'static str>) -> String {
    let joined = names.collect::<Vec<_>>().join(" · ");
    if joined.is_empty() { "NICHT VERBUNDEN".to_string() } else { joined }
}

pub fn resonator(ui: &mut Ui, p: &ErgrParams, host: &UiHost, patch: Patch) {
    let state = module_state(p.res_on.value(), patch, Src::Res);
    plate(ui, Region::Resonator, "05", "RESONATOR", Some(ModuleSwitch { param: &p.res_on, host, state }), |ui, on| {
        knob_at(ui, (950.0, 268.0), KnobSize::Large, "Material", &p.material, host, on);
        knob_at(ui, (1122.0, 268.0), KnobSize::Medium, "Brightness", &p.brightness, host, on);
        knob_at(ui, (920.0, 456.0), KnobSize::Normal, "Decay", &p.decay, host, on);
        knob_at(ui, (1035.0, 456.0), KnobSize::Normal, "Release", &p.release, host, on);
        knob_at(ui, (1150.0, 456.0), KnobSize::Normal, "Tune", &p.tune, host, on);
        let box_rect = Rect::from_min_size(pos2(870.0, 555.0), vec2(330.0, 39.0));
        let painter = ui.painter();
        painter.rect_filled(box_rect, 2.0, Color32::from_rgb(0x21, 0x39, 0x42));
        painter.rect_stroke(box_rect, 2.0, Stroke::new(1.0, Color32::from_rgb(0x5f, 0x7a, 0x82)), egui::StrokeKind::Inside);
        let short = |s: Src| match s {
            Src::Exc => "EXC",
            Src::Osc => "OSC",
            Src::Grn => "GRN",
            Src::Mem => "MEM",
            Src::Res => "RES",
        };
        let short_dst = |d: Dst| match d {
            Dst::Res => "RES",
            Dst::Mem => "MEM",
            Dst::Out => "OUT",
        };
        let ins = join(Src::ALL.into_iter().filter(|s| patch.has(*s, Dst::Res)).map(short));
        let outs = join(Dst::ALL.into_iter().filter(|d| patch.has(Src::Res, *d)).map(short_dst));
        for (row, label, line) in [(571.0, "IN", ins), (586.0, "OUT", outs)] {
            spaced_text(painter, pos2(883.0, row), Align2::LEFT_CENTER, label, 10.0, INK_SOFT, 0.8);
            painter.text(pos2(918.0, row), Align2::LEFT_CENTER, line, FontId::proportional(11.0), INK);
        }
    });
}

/// Der Ausgangsfader.
pub fn level_fader_rect() -> Rect {
    Rect::from_min_size(pos2(1228.0, 178.0), fader_size())
}

pub fn out(ui: &mut Ui, p: &ErgrParams, host: &UiHost) {
    plate(ui, Region::Out, "06", "OUT", None, |ui, _| {
        fader(ui, level_fader_rect(), &p.level, host);
        spaced_text(ui.painter(), pos2(level_fader_rect().left() + 74.0, 592.0), Align2::CENTER_CENTER, "POST MIX", 11.0, INK_SOFT, 1.0);
    });
}

/// Der Zustand eines Moduls für die Anzeige außerhalb der Platte (kleine Matrix).
pub fn state_of(p: &ErgrParams, patch: Patch, src: Src) -> ModuleState {
    let on = match src {
        Src::Exc => p.exc_on.value(),
        Src::Osc => p.osc_on.value(),
        Src::Grn => p.grn_on.value(),
        Src::Mem => p.mem_on.value(),
        Src::Res => p.res_on.value(),
    };
    module_state(on, patch, src)
}
