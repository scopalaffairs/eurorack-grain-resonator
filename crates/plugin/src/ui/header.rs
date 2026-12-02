//! Kopf (Name, Presetwahl, Speichern, Menüs, Größe, Ansicht) und Statuszeile. Die Abläufe selbst (Preset laden,
//! speichern, Ordner öffnen) bleiben in `editor.rs`; der Kopf meldet nur, was der Nutzer gewählt hat.

use crate::presets::valid_preset_name;
use crate::ui::layout::{rect, Region, ZOOMS};
use crate::ui::palette::{INK, INK_SOFT};
use crate::ui::plate::spaced_text;
use crate::ui::routing::dark_panel;
use crate::ui::widgets::{chevron_down, key, key_primary, key_with};
pub use crate::ui::widgets::fit_text;
use egui::{pos2, vec2, Align2, Button, Color32, FontId, Label, Popup, PopupCloseBehavior, Rect, RichText, ScrollArea, Stroke, StrokeKind, TextEdit, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Instrument,
    Patchbay,
}

/// Was der Nutzer im Kopf gewählt hat. Die Abläufe führt der Editor nach dem Zeichnen aus.
#[derive(Clone, Debug, PartialEq)]
pub enum HeaderAction {
    Factory(usize),
    User(String),
    Save,
    Overwrite,
    CancelOverwrite,
    OpenPresetFolder,
    RefreshPresets,
    SetSize(f32),
    SetView(View),
}

pub struct HeaderView<'a> {
    /// Das gewählte Preset, wie es im Feld steht.
    pub preset_label: String,
    pub factory: &'a [&'static str],
    pub user: &'a [String],
    pub zoom: f32,
    pub view: View,
    /// Eingabe im Speichern-Dialog (gehört dem Editor und überlebt das Schließen des Dialogs).
    pub name: &'a mut String,
    /// Ein Name, der schon existiert und auf „Überschreiben“ wartet.
    pub confirm_overwrite: Option<&'a str>,
    /// Das Speichern ist gerade gelungen: der Dialog schließt sich.
    pub just_saved: bool,
}

fn percent(zoom: f32) -> String {
    format!("{} %", (zoom * 100.0).round() as i32)
}

fn menu_key(ui: &mut Ui, area: Rect, text: &str, accessible: &str, width_for_text: f32) -> egui::Response {
    key_with(ui, area, accessible, false, |painter, face, color| {
        let shown = fit_text(painter, text, FontId::proportional(13.0), width_for_text);
        painter.text(pos2(face.left() + 12.0, face.center().y), Align2::LEFT_CENTER, shown, FontId::proportional(13.0), color);
        chevron_down(painter, pos2(face.right() - 13.0, face.center().y), color);
    })
}

pub fn header(ui: &mut Ui, view: HeaderView) -> Vec<HeaderAction> {
    let mut actions = Vec::new();
    let panel = rect(Region::Header);
    dark_panel(&ui.painter_at(panel), panel);
    let painter = ui.painter().clone();
    spaced_text(&painter, pos2(45.0, 42.0), Align2::LEFT_CENTER, "EURORACK", 11.0, INK_SOFT, 1.5);
    spaced_text(&painter, pos2(44.0, 62.0), Align2::LEFT_CENTER, "GRAIN RESONATOR", 22.0, INK, 1.3);
    for x in [329.0, 1263.0] {
        painter.vline(x, 34.0..=76.0, Stroke::new(1.0, Color32::from_rgb(0x65, 0x77, 0x79).gamma_multiply(0.7)));
    }
    spaced_text(&painter, pos2(351.0, 40.0), Align2::LEFT_CENTER, "PRESET", 10.0, INK_SOFT, 1.2);
    spaced_text(&painter, pos2(843.0, 40.0), Align2::LEFT_CENTER, "GRÖSSE", 10.0, INK_SOFT, 1.2);
    spaced_text(&painter, pos2(1318.0, 56.0), Align2::CENTER_CENTER, "E / G", 16.0, INK, 1.5);

    // Preset: Liste der Werkspresets und „Eigene“.
    let field = menu_key(ui, Rect::from_min_size(pos2(350.0, 48.0), vec2(242.0, 29.0)), &view.preset_label, "Preset wählen", 242.0 - 12.0 - 26.0)
        .on_hover_text(view.preset_label.clone());
    Popup::menu(&field).show(|ui| {
        ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for (i, name) in view.factory.iter().enumerate() {
                if ui.selectable_label(view.preset_label == *name, *name).clicked() {
                    actions.push(HeaderAction::Factory(i));
                }
            }
            if !view.user.is_empty() {
                ui.separator();
                ui.label(RichText::new("Eigene").weak());
                for name in view.user {
                    if ui.selectable_label(view.preset_label == *name, name).clicked() {
                        actions.push(HeaderAction::User(name.clone()));
                    }
                }
            }
        });
    });

    // Speichern: kleiner Dialog mit Namensfeld, Namensprüfung und Überschreibabfrage.
    let save = key_primary(ui, Rect::from_min_size(pos2(601.0, 48.0), vec2(89.0, 29.0)), "SPEICHERN", "Preset speichern");
    if view.just_saved {
        Popup::close_all(ui.ctx());
    }
    let (name, confirm) = (view.name, view.confirm_overwrite);
    Popup::from_toggle_button_response(&save).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(300.0);
        ui.label(RichText::new("Preset speichern").strong());
        ui.add(TextEdit::singleline(name).hint_text("Name").desired_width(f32::INFINITY));
        let validity = valid_preset_name(name);
        if let (Err(reason), false) = (&validity, name.trim().is_empty()) {
            ui.add(Label::new(reason.clone()).wrap());
        }
        if let Some(existing) = confirm {
            ui.label(format!("„{existing}“ gibt es schon."));
            ui.horizontal(|ui| {
                if ui.button("Überschreiben").clicked() {
                    actions.push(HeaderAction::Overwrite);
                }
                if ui.button("Abbrechen").clicked() {
                    actions.push(HeaderAction::CancelOverwrite);
                }
            });
        } else if ui.add_enabled(validity.is_ok(), Button::new("Speichern")).clicked() {
            actions.push(HeaderAction::Save);
        }
    });

    // Ordneraktionen der Presets.
    let more = key(ui, Rect::from_min_size(pos2(698.0, 48.0), vec2(37.0, 29.0)), "···", false);
    Popup::menu(&more).show(|ui| {
        if ui.button("Ordner öffnen").clicked() {
            actions.push(HeaderAction::OpenPresetFolder);
        }
        if ui.button("Neu einlesen").clicked() {
            actions.push(HeaderAction::RefreshPresets);
        }
    });

    // Größe: genau zwei Stufen.
    let size = menu_key(ui, Rect::from_min_size(pos2(843.0, 48.0), vec2(89.0, 29.0)), &percent(view.zoom), "Größe", 89.0 - 12.0 - 26.0);
    Popup::menu(&size).show(|ui| {
        for zoom in ZOOMS {
            if ui.selectable_label((zoom - view.zoom).abs() < 1e-3, percent(zoom)).clicked() {
                actions.push(HeaderAction::SetSize(zoom));
            }
        }
    });

    if key(ui, Rect::from_min_size(pos2(963.0, 39.0), vec2(137.0, 35.0)), "INSTRUMENT", view.view == View::Instrument).clicked() {
        actions.push(HeaderAction::SetView(View::Instrument));
    }
    if key(ui, Rect::from_min_size(pos2(1108.0, 39.0), vec2(137.0, 35.0)), "PATCHBAY", view.view == View::Patchbay).clicked() {
        actions.push(HeaderAction::SetView(View::Patchbay));
    }
    actions
}

/// Die Statuszeile: Erfolg, Fehler und Validierungsgründe der vorhandenen Aktionen, sonst nichts (keine CPU-, MIDI-
/// oder Latenzwerte). Eine Meldung, die nicht in die Zeile passt, steht gekürzt in der Zeile und vollständig in einem
/// kleinen Feld darüber.
pub fn status_line(ui: &mut Ui, status: Rect, message: &str) {
    if message.is_empty() {
        return;
    }
    let painter = ui.painter().clone();
    let font = FontId::proportional(12.0);
    let room = status.width() - 12.0;
    let one_line = painter.layout_no_wrap(message.to_owned(), font.clone(), INK_SOFT);
    if one_line.size().x <= room {
        painter.text(pos2(status.left() + 6.0, status.center().y), Align2::LEFT_CENTER, message, font, INK_SOFT);
        return;
    }
    let shown = fit_text(&painter, message, font.clone(), room);
    painter.text(pos2(status.left() + 6.0, status.center().y), Align2::LEFT_CENTER, shown, font.clone(), INK_SOFT);
    let galley = painter.layout(message.to_owned(), font, INK, status.width() - 16.0);
    let overlay = Rect::from_min_size(
        pos2(status.left(), status.top() - 6.0 - galley.size().y - 10.0),
        vec2(status.width(), galley.size().y + 10.0),
    );
    painter.rect_filled(overlay, 3.0, Color32::from_rgb(0x0d, 0x1a, 0x20));
    painter.rect_stroke(overlay, 3.0, Stroke::new(1.0, Color32::from_rgb(0x59, 0x6e, 0x70)), StrokeKind::Inside);
    painter.galley(overlay.min + vec2(8.0, 5.0), galley, INK);
}
