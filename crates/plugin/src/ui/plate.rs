//! Die Modulplatte: gemalter Verlauf, Nummer, Titel, AN/AUS-Taste mit Leuchte und der Zustand des Moduls. Schalter und
//! Routing sind getrennte Zustände: ein eingeschaltetes Modul ohne Ausgang sagt „NICHT VERBUNDEN“ und bleibt bedienbar,
//! ein ausgeschaltetes bleibt sichtbar und lesbar, nur seine Klangregler sind gesperrt.

use crate::ui::gestures::{apply, UiHost};
use crate::ui::layout::{rect, Region};
use crate::ui::palette::{plate_gradient, ACCENT, INK, INK_SOFT};
use crate::ui::param_edit::Edit;
use crate::ui::widgets::{key_with, lamp_with};
use egui::text::LayoutJob;
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, UiBuilder};
use ergr_dsp_core::patch::{Patch, Src};
use nice_plug::prelude::{BoolParam, Param};

/// Höhe der Kopfzeile (Nummer, Titel, Schalter) bis zur Trennlinie, und des festen Streifens darunter für die Meldung
/// „NICHT VERBUNDEN“. Der Streifen ist immer reserviert, damit die Geometrie nicht mit dem Zustand springt.
pub const HEADER_H: f32 = 44.0;
pub const STATUS_H: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleState {
    Off,
    /// Eingeschaltet, aber ohne Ausgang im Routing.
    OnUnconnected,
    On,
}

/// Schalter und Routing sind unabhängig: das Routing bleibt, wenn man ein Modul ausschaltet.
pub fn module_state(on: bool, patch: Patch, src: Src) -> ModuleState {
    if !on {
        ModuleState::Off
    } else if patch.has_output(src) {
        ModuleState::On
    } else {
        ModuleState::OnUnconnected
    }
}

pub struct ModuleSwitch<'a> {
    pub param: &'a BoolParam,
    pub host: &'a UiHost<'a>,
    pub state: ModuleState,
}

/// Die AN/AUS-Taste rechts oben auf der Platte.
pub fn switch_rect(region: Region) -> Rect {
    let r = rect(region);
    Rect::from_min_size(pos2(r.right() - 53.0, r.top() + 10.0), vec2(42.0, 25.0))
}

/// Die Fläche für die Regler unter Kopf und Meldestreifen.
pub fn body_rect(region: Region) -> Rect {
    let r = rect(region);
    Rect::from_min_max(pos2(r.left() + 12.0, r.top() + HEADER_H + STATUS_H + 4.0), pos2(r.right() - 12.0, r.bottom() - 10.0))
}

/// Text mit zusätzlicher Laufweite (egui: `TextFormat::extra_letter_spacing`).
pub fn spaced_text(painter: &Painter, pos: Pos2, anchor: Align2, text: &str, size: f32, color: Color32, spacing: f32) {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), FontId::proportional(size), color);
    job.sections[0].format.extra_letter_spacing = spacing;
    let galley = painter.layout_job(job);
    let rect = anchor.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, color);
}

/// Zeichnet die Platte und ruft `body` mit der Reglerfläche auf. `body` bekommt, ob die Klangregler bedienbar sind
/// (nicht bei einem ausgeschalteten Modul). Ohne `module` ist die Platte immer bedienbar.
pub fn plate(ui: &mut Ui, region: Region, number: &str, title: &str, module: Option<ModuleSwitch>, body: impl FnOnce(&mut Ui, bool)) {
    let r = rect(region);
    let painter = ui.painter_at(r);
    painter.add(plate_gradient(r));
    painter.rect_stroke(r, 3.0, Stroke::new(1.0, Color32::from_rgb(0x0b, 0x13, 0x16)), StrokeKind::Inside);
    painter.hline(r.shrink2(vec2(2.0, 0.0)).x_range(), r.top() + 1.5, Stroke::new(1.0, Color32::from_white_alpha(55)));
    painter.hline(r.shrink2(vec2(2.0, 0.0)).x_range(), r.bottom() - 1.5, Stroke::new(1.0, Color32::from_black_alpha(90)));
    painter.text(pos2(r.left() + 15.0, r.top() + 23.0), Align2::LEFT_CENTER, number, FontId::monospace(11.0), INK_SOFT);
    spaced_text(&painter, pos2(r.left() + 41.0, r.top() + 23.0), Align2::LEFT_CENTER, title, 15.0, INK, 1.2);
    let rule = r.shrink2(vec2(12.0, 0.0)).x_range();
    painter.hline(rule.clone(), r.top() + HEADER_H, Stroke::new(1.0, Color32::from_black_alpha(100)));
    painter.hline(rule, r.top() + HEADER_H + 1.0, Stroke::new(1.0, Color32::from_white_alpha(28)));

    let state = module.as_ref().map_or(ModuleState::On, |m| m.state);
    if let Some(ModuleSwitch { param, host, state }) = module {
        let on = state != ModuleState::Off;
        let name = format!("{title} {}", if on { "ausschalten" } else { "einschalten" });
        let response = key_with(ui, switch_rect(region), &name, false, |painter, face, color| {
            painter.text(pos2(face.left() + 5.0, face.center().y), Align2::LEFT_CENTER, if on { "AN" } else { "AUS" }, FontId::proportional(11.0), color);
            lamp_with(painter, pos2(face.right() - 8.0, face.center().y), on, ACCENT);
        });
        if response.clicked() {
            apply(host, param, &[Edit::Begin, Edit::Set(if on { 0.0 } else { 1.0 }), Edit::End]);
        }
        host.open.touch(param.as_ptr());
        if state == ModuleState::OnUnconnected {
            painter.text(pos2(r.left() + 18.0, r.top() + HEADER_H + STATUS_H / 2.0 + 3.0), Align2::LEFT_CENTER, "NICHT VERBUNDEN", FontId::proportional(11.0), INK);
        }
    }
    let mut child = ui.new_child(UiBuilder::new().max_rect(body_rect(region)));
    body(&mut child, state != ModuleState::Off);
}

/// Das Gehäuse hinter allen Platten: Grund, schmaler Rahmen, zwei dunkelbraune Leisten an den Rändern (keine Maserung)
/// und vier Schrauben. Maße aus `index.html`, Funktion `frame`.
pub fn chassis(painter: &Painter, window: Rect, housing: Color32) {
    painter.rect_filled(window, 0.0, housing);
    let origin = window.min.to_vec2();
    let at = |r: Rect| r.translate(origin);
    painter.rect_stroke(at(Rect::from_min_size(pos2(1.0, 1.0), vec2(1398.0, 838.0))), 9.0, Stroke::new(1.0, Color32::from_rgb(0x6a, 0x70, 0x6b)), StrokeKind::Inside);
    painter.rect_stroke(at(Rect::from_min_size(pos2(7.0, 7.0), vec2(1386.0, 826.0))), 5.0, Stroke::new(1.0, Color32::from_rgb(0x0a, 0x11, 0x15)), StrokeKind::Inside);
    for x in [10.0, 1381.0] {
        let rail = at(Rect::from_min_size(pos2(x, 15.0), vec2(9.0, 810.0)));
        painter.rect_filled(rail, 3.0, Color32::from_rgb(0x38, 0x30, 0x2a));
        painter.rect_stroke(rail, 3.0, Stroke::new(1.0, Color32::from_rgb(0x57, 0x48, 0x3a)), StrokeKind::Inside);
    }
    for (x, y) in [(14.0, 28.0), (14.0, 812.0), (1386.0, 28.0), (1386.0, 812.0)] {
        let center = pos2(x, y) + origin;
        painter.circle_filled(center, 4.5, Color32::from_rgb(0x5b, 0x65, 0x63));
        painter.circle_stroke(center, 4.5, Stroke::new(1.0, Color32::from_rgb(0x2a, 0x31, 0x33)));
        painter.line_segment([center + vec2(-2.5, 1.5), center + vec2(2.5, -1.5)], Stroke::new(1.2, Color32::from_rgb(0x20, 0x26, 0x28)));
    }
}
