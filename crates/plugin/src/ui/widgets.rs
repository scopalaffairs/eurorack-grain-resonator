//! Regler, Fader, Tasten und Lampen nach dem Petrol-Entwurf. Gezeichnet wird mit dem egui-Painter aus wenigen Formen;
//! jede Änderung geht als `Edit`-Folge über `gestures::apply` an den Host (begin, set, end).

use crate::ui::gestures::{apply, UiHost};
use crate::ui::palette::{ACCENT, INK, INK_OFF, INK_SOFT, KEY_DARK, KEY_LIGHT, VALUE_FIELD};
use crate::ui::param_edit::{entry_edits, key_edits, pointer_angle, Edit, Gesture, StepKey, DRAG_RANGE_PX};
use egui::text::{CCursor, CCursorRange};
use egui::{
    pos2, vec2, Align, Align2, Color32, EventFilter, FontId, Id, Key, Mesh, Modifiers, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, TextEdit, Ui, Vec2, WidgetInfo, WidgetType,
};
use crate::params::OscWave;
use nice_plug::prelude::Param;

const RING: Color32 = Color32::from_rgb(0x0e, 0x17, 0x1b);
const RING_EDGE: Color32 = Color32::from_rgb(0x05, 0x09, 0x0b);
const CAP_SHADE: Color32 = Color32::from_rgb(0x1a, 0x24, 0x28);
const CAP_LIGHT: Color32 = Color32::from_rgb(0x32, 0x40, 0x46);
const KEY_FACE: Color32 = Color32::from_rgb(0x13, 0x26, 0x2d);
const KEY_EDGE: Color32 = Color32::from_rgb(0x5d, 0x74, 0x7a);
/// Kantenfarbe der Tasten, auch für kleine Hinweisfelder.
pub const KEY_FACE_EDGE: Color32 = KEY_EDGE;
const KEY_INK_DOWN: Color32 = Color32::from_rgb(0x1c, 0x23, 0x26);

const LABEL_H: f32 = 18.0;
const SCALE_PAD: f32 = 9.0;
const VALUE_H: f32 = 18.0;
const VALUE_W: f32 = 74.0;
const TICKS: usize = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnobSize {
    Small,
    Normal,
    /// Die Helligkeit des Resonators.
    Medium,
    /// Material: die größte dunkle Kappe.
    Large,
    /// Der Memory-Knopf: groß, mit cremefarbener Kappe.
    Memory,
}

impl KnobSize {
    fn radius(self) -> f32 {
        match self {
            KnobSize::Small => 24.0,
            KnobSize::Normal => 28.0,
            KnobSize::Medium => 36.0,
            KnobSize::Large => 45.0,
            KnobSize::Memory => 49.0,
        }
    }
}

/// Platz eines Reglers samt Beschriftung oben und Wertfeld unten.
pub fn knob_cell(size: KnobSize) -> Vec2 {
    let r = size.radius();
    vec2((2.0 * (r + SCALE_PAD)).max(84.0), LABEL_H + SCALE_PAD + 2.0 * r + SCALE_PAD + VALUE_H)
}

/// Die Reglerfläche, deren Knopfmitte bei `center` liegt (die Platten legen die Regler nach Mittelpunkten aus).
pub fn knob_rect_at(center: Pos2, size: KnobSize) -> Rect {
    let cell = knob_cell(size);
    Rect::from_min_size(pos2(center.x - cell.x / 2.0, center.y - (LABEL_H + SCALE_PAD + size.radius())), cell)
}

pub fn knob_center(rect: Rect, size: KnobSize) -> Pos2 {
    pos2(rect.center().x, rect.top() + LABEL_H + SCALE_PAD + size.radius())
}

fn knob_value_rect(rect: Rect, size: KnobSize) -> Rect {
    let top = knob_center(rect, size).y + size.radius() + SCALE_PAD;
    Rect::from_center_size(pos2(rect.center().x, top + VALUE_H / 2.0), vec2(VALUE_W.min(rect.width()), VALUE_H))
}

pub fn value_center(rect: Rect, size: KnobSize) -> Pos2 {
    knob_value_rect(rect, size).center()
}

/// Gilt der Bereich als zweiseitig um null (zum Beispiel Tune, ±24 Halbtöne)? Dann liegt die Mitte bei 12 Uhr.
fn is_bipolar<P: Param>(param: &P) -> bool
where
    P::Plain: Into<f64>,
{
    let (lo, hi): (f64, f64) = (param.preview_plain(0.0).into(), param.preview_plain(1.0).into());
    lo < 0.0 && (lo + hi).abs() < 1e-6 * hi.abs().max(1.0)
}

fn param_id(ptr: nice_plug::prelude::ParamPtr) -> Id {
    Id::new(("ergr-param", ptr))
}

/// Gemeinsame Eingabe von Regler und Fader: Ziehen, Tastatur, Cmd/Ctrl-Klick und das Eingabefeld.
struct Interaction<'a, P: Param> {
    param: &'a P,
    host: &'a UiHost<'a>,
    /// Pixel Zugweg, der den ganzen Bereich fährt.
    drag_range: f32,
}

impl<P: Param> Interaction<'_, P> {
    fn run(&self, ui: &mut Ui, id: Id, drag: &Response, value: &Response, value_rect: Rect) {
        let (param, host) = (self.param, self.host);
        let ptr = param.as_ptr();
        let mut gesture = ui.data_mut(|d| d.get_temp::<Gesture>(id)).unwrap_or_default();
        if gesture.is_active() && !host.open.is_open(ptr) {
            gesture.reset(); // von außen beendet (Zeiger losgelassen außerhalb, Fenster zu): neu mit Begin anfangen
        }
        // Den Fokus nimmt nur ein reiner Klick, kein Zug: egui-baseview reicht Tasten nur an den Host, solange egui keinen
        // Fokus hält, und nach dem Drehen eines Reglers soll die Leertaste weiter den Transport des Hosts starten.
        if drag.clicked() {
            drag.request_focus();
            ui.ctx().request_repaint(); // damit der Sperrfilter unten vor der ersten Pfeiltaste steht
        }
        if drag.has_focus() {
            // Ohne Filter macht egui aus einer Pfeiltaste ohne Modifikator eine Fokusrichtung: der Fokus sprang nach dem
            // ersten Druck zum Nachbarn, und ein späteres Leerzeichen hätte dort geklickt.
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(drag.id, EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() })
            });
            if !drag.hovered() && !drag.dragged() {
                drag.surrender_focus(); // mit dem Zeiger geht auch die Tastatur zurück an den Host
            }
        }
        if drag.dragged() {
            let fine = ui.input(|i| i.modifiers.shift);
            let dy = drag.drag_delta().y * DRAG_RANGE_PX / self.drag_range;
            apply(host, param, &gesture.drag(param.unmodulated_normalized_value(), dy, fine));
        }
        if drag.drag_stopped() {
            apply(host, param, &gesture.finish());
        }
        ui.data_mut(|d| d.insert_temp(id, gesture));

        if drag.clicked() && ui.input(|i| i.modifiers.command) {
            apply(host, param, &[Edit::Begin, Edit::Set(param.default_normalized_value()), Edit::End]);
        }
        if drag.has_focus() {
            let current = param.unmodulated_normalized_value();
            let step = |from: f32, up: bool, fine: bool| {
                if up { param.next_normalized_step(from, fine) } else { param.previous_normalized_step(from, fine) }
            };
            // Shift zuerst: `consume_key` ignoriert ein zusätzliches Shift, die groben Schritte würden sonst auch die feinen fangen.
            for (key, modifiers, step_key) in [
                (Key::ArrowUp, Modifiers::SHIFT, StepKey::FineUp),
                (Key::ArrowRight, Modifiers::SHIFT, StepKey::FineUp),
                (Key::ArrowDown, Modifiers::SHIFT, StepKey::FineDown),
                (Key::ArrowLeft, Modifiers::SHIFT, StepKey::FineDown),
                (Key::ArrowUp, Modifiers::NONE, StepKey::Up),
                (Key::ArrowRight, Modifiers::NONE, StepKey::Up),
                (Key::ArrowDown, Modifiers::NONE, StepKey::Down),
                (Key::ArrowLeft, Modifiers::NONE, StepKey::Down),
                (Key::Home, Modifiers::NONE, StepKey::Home),
                (Key::End, Modifiers::NONE, StepKey::End),
            ] {
                if ui.input_mut(|i| i.consume_key(modifiers, key)) {
                    apply(host, param, &key_edits(current, step_key, step));
                    break;
                }
            }
        }

        let entry_id = id.with("entry");
        let just_opened = drag.double_clicked() || value.double_clicked();
        if just_opened {
            let text = param.normalized_value_to_string(param.unmodulated_normalized_value(), false);
            ui.data_mut(|d| d.insert_temp(entry_id, text));
        }
        if let Some(mut text) = ui.data_mut(|d| d.get_temp::<String>(entry_id)) {
            let edit = ui.put(
                value_rect,
                TextEdit::singleline(&mut text)
                    .id(entry_id.with("edit"))
                    .font(FontId::monospace(13.0))
                    .horizontal_align(Align::Center)
                    .text_color(INK)
                    .background_color(VALUE_FIELD),
            );
            if just_opened {
                // Erst nach dem Anlegen des Feldes: vorher verwirft egui Fokus und Auswahl am Bildende. Alles auswählen,
                // damit die Eingabe den alten Wert ersetzt.
                edit.request_focus();
                let id = entry_id.with("edit");
                let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
                state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()))));
                state.store(ui.ctx(), id);
            }
            if edit.lost_focus() {
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    apply(host, param, &entry_edits(&text, |t| param.string_to_normalized_value(t)));
                }
                ui.data_mut(|d| d.remove_temp::<String>(entry_id));
            } else if !just_opened && !edit.has_focus() {
                // Ein Feld ohne Fokus ist verwaist (Ansicht gewechselt, Fenster neu geöffnet): verwerfen statt als Geist
                // stehen zu lassen, der den Wert verdeckt und keine Eingabe annimmt.
                ui.data_mut(|d| d.remove_temp::<String>(entry_id));
            } else {
                ui.data_mut(|d| d.insert_temp(entry_id, text));
            }
        }
    }

    fn entry_open(&self, ui: &Ui, id: Id) -> bool {
        ui.data(|d| d.get_temp::<String>(id.with("entry")).is_some())
    }
}

fn paint_value(ui: &Ui, rect: Rect, text: &str, enabled: bool) {
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, VALUE_FIELD);
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0, Color32::from_rgb(0x07, 0x10, 0x14)), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, text, FontId::monospace(13.0), if enabled { INK } else { INK_OFF });
}

/// Ein Drehregler: Beschriftung oben, Skala, geriffelter Ring, Kappe mit Zeiger, Wertfeld unten. `rect` hat die Größe
/// von `knob_cell(size)`. Ein ausgeschalteter Regler bleibt lesbar (Beschriftung und Wert) und ist nicht bedienbar.
pub fn knob<P: Param>(ui: &mut Ui, rect: Rect, label: &str, size: KnobSize, param: &P, host: &UiHost, enabled: bool) -> Response
where
    P::Plain: Into<f64>,
{
    let ptr = param.as_ptr();
    host.open.touch(ptr);
    let id = param_id(ptr);
    let (center, radius) = (knob_center(rect, size), size.radius());
    let value_rect = knob_value_rect(rect, size);
    let sense = |s: Sense| if enabled { s } else { Sense::hover() };
    let response = ui.interact(Rect::from_center_size(center, Vec2::splat(2.0 * radius)), id, sense(Sense::click_and_drag()));
    let value_response = ui.interact(value_rect, id.with("value"), sense(Sense::click()));
    let interaction = Interaction { param, host, drag_range: DRAG_RANGE_PX };
    if enabled {
        interaction.run(ui, id, &response, &value_response, value_rect);
    } else {
        // Ein Modul, das ausgeschaltet wird (auch von einem Host), schließt ein offenes Eingabefeld.
        ui.data_mut(|d| d.remove_temp::<String>(id.with("entry")));
    }

    let normalized = param.modulated_normalized_value();
    let value_text = param.normalized_value_to_string(normalized, true);
    let ink = if enabled { INK } else { INK_OFF };
    let painter = ui.painter();
    painter.text(pos2(rect.center().x, rect.top()), Align2::CENTER_TOP, label, FontId::proportional(14.0), ink);
    paint_scale(painter, center, radius, normalized, is_bipolar(param), enabled);
    paint_cap(painter, center, radius, normalized, size, enabled, response.has_focus());
    if !interaction.entry_open(ui, id) {
        paint_value(ui, value_rect, &value_text, enabled);
    }
    response.widget_info(|| WidgetInfo::slider(enabled, normalized as f64, label));
    response.on_hover_text(format!("{label}: {value_text}"))
}

fn direction(angle: f32) -> Vec2 {
    vec2(angle.sin(), -angle.cos())
}

fn paint_scale(painter: &Painter, center: Pos2, radius: f32, normalized: f32, bipolar: bool, enabled: bool) {
    let origin: f32 = if bipolar { 0.5 } else { 0.0 };
    let (lo, hi) = (origin.min(normalized), origin.max(normalized));
    for i in 0..TICKS {
        let at = i as f32 / (TICKS - 1) as f32;
        let active = enabled && at >= lo - 1e-4 && at <= hi + 1e-4 && (normalized > 0.0 || bipolar);
        let d = direction(pointer_angle(at));
        let color = if active { ACCENT } else { INK_SOFT.gamma_multiply(if enabled { 0.55 } else { 0.4 }) };
        painter.line_segment([center + d * (radius + 3.0), center + d * (radius + 3.0 + if i % 5 == 0 { 6.0 } else { 4.0 })], Stroke::new(1.6, color));
    }
}

fn paint_cap(painter: &Painter, center: Pos2, radius: f32, normalized: f32, size: KnobSize, enabled: bool, focused: bool) {
    let dim = |c: Color32| if enabled { c } else { c.gamma_multiply(0.6) };
    painter.circle_filled(center, radius, dim(RING));
    for i in 0..28 {
        let d = direction(i as f32 * std::f32::consts::TAU / 28.0);
        painter.line_segment([center + d * (radius - 3.5), center + d * (radius - 0.5)], Stroke::new(1.4, dim(Color32::from_rgb(0x2b, 0x38, 0x3d))));
    }
    painter.circle_stroke(center, radius, Stroke::new(1.0, RING_EDGE));
    if focused {
        painter.circle_stroke(center, radius + 1.5, Stroke::new(1.5, INK));
    }
    let cap = radius * 0.74;
    let cream = size == KnobSize::Memory;
    let (base, light) = if cream { (KEY_DARK, KEY_LIGHT) } else { (CAP_SHADE, CAP_LIGHT) };
    painter.circle_filled(center, cap, dim(base));
    for step in 1..=4 {
        let t = step as f32 / 4.0;
        let (r, shift) = (cap * (1.0 - 0.14 * t), cap * 0.07 * t);
        painter.circle_filled(center + vec2(-shift, -shift), r, dim(blend(base, light, t)));
    }
    painter.circle_stroke(center, cap, Stroke::new(1.0, dim(Color32::from_rgb(0x08, 0x0f, 0x12))));
    let d = direction(pointer_angle(normalized));
    let pointer = if !enabled { INK_OFF } else if cream { KEY_INK_DOWN } else { ACCENT };
    painter.line_segment([center + d * (cap * 0.2), center + d * (cap * 0.92)], Stroke::new(2.6, pointer));
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

const FADER_W: f32 = 124.0;
const FADER_H: f32 = 400.0;
const TRACK_TOP: f32 = 34.0;
const TRACK_H: f32 = 330.0;
const GRIP: Vec2 = vec2(56.0, 26.0);

pub fn fader_size() -> Vec2 {
    vec2(FADER_W, FADER_H)
}

fn track_x(rect: Rect) -> f32 {
    rect.left() + 74.0
}

/// Mitte der Fadertaste bei einem normalisierten Wert.
pub fn fader_grip_center(rect: Rect, normalized: f32) -> Pos2 {
    pos2(track_x(rect), rect.top() + TRACK_TOP + (1.0 - normalized.clamp(0.0, 1.0)) * TRACK_H)
}

fn fader_value_rect(rect: Rect) -> Rect {
    Rect::from_center_size(pos2(track_x(rect), rect.top() + TRACK_TOP + TRACK_H + 12.0 + VALUE_H / 2.0), vec2(VALUE_W, VALUE_H))
}

/// Der senkrechte Fader mit Skala, Beschriftung (Parametername) oben und Wertfeld unten. `rect` hat `fader_size()`.
pub fn fader<P: Param>(ui: &mut Ui, rect: Rect, param: &P, host: &UiHost) -> Response
where
    P::Plain: Into<f64>,
{
    let ptr = param.as_ptr();
    host.open.touch(ptr);
    let id = param_id(ptr);
    let value_rect = fader_value_rect(rect);
    let lane = Rect::from_min_max(
        pos2(track_x(rect) - GRIP.x / 2.0, rect.top() + TRACK_TOP - GRIP.y / 2.0),
        pos2(track_x(rect) + GRIP.x / 2.0, rect.top() + TRACK_TOP + TRACK_H + GRIP.y / 2.0),
    );
    let response = ui.interact(lane, id, Sense::click_and_drag());
    let value_response = ui.interact(value_rect, id.with("value"), Sense::click());
    let interaction = Interaction { param, host, drag_range: TRACK_H };
    interaction.run(ui, id, &response, &value_response, value_rect);

    let normalized = param.modulated_normalized_value();
    let value_text = param.normalized_value_to_string(normalized, true);
    let label = param.name().to_uppercase();
    let painter = ui.painter();
    painter.text(pos2(track_x(rect), rect.top()), Align2::CENTER_TOP, &label, FontId::proportional(14.0), INK);
    let slot = Rect::from_min_max(pos2(track_x(rect) - 5.0, rect.top() + TRACK_TOP), pos2(track_x(rect) + 5.0, rect.top() + TRACK_TOP + TRACK_H));
    painter.rect_filled(slot, 4.0, RING);
    painter.rect_stroke(slot, 4.0, Stroke::new(1.0, RING_EDGE), StrokeKind::Inside);
    for i in 0..TICKS {
        let at = i as f32 / (TICKS - 1) as f32;
        let y = fader_grip_center(rect, at).y;
        let long = i % 2 == 0;
        painter.line_segment([pos2(track_x(rect) - 38.0, y), pos2(track_x(rect) - if long { 26.0 } else { 31.0 }, y)], Stroke::new(1.4, INK_SOFT));
        if long {
            painter.text(pos2(track_x(rect) - 42.0, y), Align2::RIGHT_CENTER, format!("{at:.1}"), FontId::proportional(11.0), INK_SOFT);
        }
    }
    let grip = Rect::from_center_size(fader_grip_center(rect, normalized), GRIP);
    painter.line_segment([pos2(track_x(rect), grip.bottom()), pos2(track_x(rect), slot.bottom() - 1.0)], Stroke::new(2.0, ACCENT));
    paint_gradient(painter, grip, KEY_LIGHT, KEY_DARK);
    painter.rect_stroke(grip, 3.0, Stroke::new(1.0, RING_EDGE), StrokeKind::Inside);
    for dy in [-5.0, 0.0, 5.0] {
        painter.hline(grip.shrink2(vec2(5.0, 0.0)).x_range(), grip.center().y + dy, Stroke::new(1.6, KEY_INK_DOWN));
    }
    if response.has_focus() {
        painter.rect_stroke(grip.expand(2.0), 4.0, Stroke::new(1.5, INK), StrokeKind::Outside);
    }
    if !interaction.entry_open(ui, id) {
        paint_value(ui, value_rect, &value_text, true);
    }
    response.widget_info(|| WidgetInfo::slider(true, normalized as f64, &label));
    response.on_hover_text(format!("{label}: {value_text}"))
}

fn paint_gradient(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// Eine Taste. Gedrückt: cremefarben, eine Spur tiefer und mit einer Zustandsmarke (Balken unten). `content` zeichnet
/// den Inhalt (Text oder Symbol) in der Farbe, die zum Zustand passt; `accessible` ist der Name für Hilfsmittel.
pub fn key_with(ui: &mut Ui, rect: Rect, accessible: &str, pressed: bool, content: impl FnOnce(&Painter, Rect, Color32)) -> Response {
    key_core(ui, rect, accessible, pressed, true, content)
}

/// Wie `key_with`, aber ein gesperrter Schlüssel (`enabled = false`) reagiert nicht und bleibt lesbar.
pub fn key_core(ui: &mut Ui, rect: Rect, accessible: &str, pressed: bool, enabled: bool, content: impl FnOnce(&Painter, Rect, Color32)) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, Id::new(("ergr-key", accessible, rect.min.x as i32, rect.min.y as i32)), sense);
    let painter = ui.painter();
    let face = if pressed { rect.translate(vec2(0.0, 1.0)) } else { rect };
    if !pressed {
        painter.rect_filled(rect.translate(vec2(0.0, 1.5)), 3.0, Color32::from_black_alpha(110));
        painter.rect_filled(face, 3.0, KEY_FACE);
        painter.hline(face.shrink2(vec2(3.0, 0.0)).x_range(), face.top() + 1.0, Stroke::new(1.0, Color32::from_white_alpha(40)));
    } else {
        paint_gradient(painter, face, KEY_LIGHT, KEY_DARK);
        painter.hline(face.shrink2(vec2(2.0, 0.0)).x_range(), face.top() + 1.0, Stroke::new(2.0, Color32::from_black_alpha(70)));
        let bar = Rect::from_center_size(pos2(face.center().x, face.bottom() - 3.0), vec2(face.width() * 0.4, 2.0));
        painter.rect_filled(bar, 1.0, KEY_INK_DOWN);
    }
    let edge = if enabled && response.hovered() { INK } else if pressed { RING_EDGE } else { KEY_EDGE };
    painter.rect_stroke(face, 3.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    let ink = if !enabled { INK_OFF } else if pressed { KEY_INK_DOWN } else { INK };
    content(painter, face, ink);
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, pressed, accessible));
    response
}

/// Eine Taste mit Text.
pub fn key(ui: &mut Ui, rect: Rect, label: &str, pressed: bool) -> Response {
    key_when(ui, rect, label, pressed, true)
}

/// Eine Taste mit Text, die sich sperren lässt.
pub fn key_when(ui: &mut Ui, rect: Rect, label: &str, pressed: bool, enabled: bool) -> Response {
    key_core(ui, rect, label, pressed, enabled, |painter, face, color| {
        painter.text(face.center(), Align2::CENTER_CENTER, label, FontId::proportional(13.0), color);
    })
}

/// Eine Leuchte: an in der Farbe, aus als dunkle Mulde. Der Zustand steht zusätzlich im Text daneben.
pub fn lamp_with(painter: &Painter, center: Pos2, on: bool, color: Color32) {
    if on {
        painter.circle_filled(center, 4.5, color);
        painter.circle_filled(center - vec2(1.2, 1.4), 1.4, Color32::from_white_alpha(150));
        painter.circle_stroke(center, 4.5, Stroke::new(1.0, RING_EDGE));
    } else {
        painter.circle_filled(center, 4.5, RING);
        painter.circle_stroke(center, 4.5, Stroke::new(1.0, INK_SOFT.gamma_multiply(0.6)));
    }
}

pub fn lamp(painter: &Painter, center: Pos2, on: bool) {
    lamp_with(painter, center, on, ACCENT);
}

fn wave_name(wave: OscWave) -> &'static str {
    match wave {
        OscWave::Sine => "Sine",
        OscWave::Triangle => "Triangle",
        OscWave::Saw => "Saw",
        OscWave::Pulse => "Pulse",
    }
}

/// Eine Schwingung als Linienzug im Rechteck `area` (eine Periode).
fn wave_points(wave: OscWave, area: Rect) -> Vec<Pos2> {
    let at = |t: f32, y: f32| pos2(area.left() + t * area.width(), area.center().y - y * area.height() / 2.0);
    match wave {
        OscWave::Sine => (0..=24).map(|i| at(i as f32 / 24.0, (i as f32 / 24.0 * std::f32::consts::TAU).sin())).collect(),
        OscWave::Triangle => vec![at(0.0, 0.0), at(0.25, 1.0), at(0.75, -1.0), at(1.0, 0.0)],
        OscWave::Saw => vec![at(0.0, -1.0), at(0.5, 1.0), at(0.5, -1.0), at(1.0, 1.0)],
        OscWave::Pulse => vec![at(0.0, -1.0), at(0.2, -1.0), at(0.2, 1.0), at(0.7, 1.0), at(0.7, -1.0), at(1.0, -1.0)],
    }
}

/// Eine Wellenformtaste: das Symbol zeigt die Form, Tooltip und zugänglicher Name nennen sie (Sine, Triangle, Saw, Pulse).
pub fn wave_key(ui: &mut Ui, rect: Rect, wave: OscWave, pressed: bool) -> Response {
    wave_key_when(ui, rect, wave, pressed, true)
}

pub fn wave_key_when(ui: &mut Ui, rect: Rect, wave: OscWave, pressed: bool, enabled: bool) -> Response {
    let name = wave_name(wave);
    key_core(ui, rect, name, pressed, enabled, |painter, face, color| {
        painter.add(Shape::line(wave_points(wave, face.shrink2(vec2(12.0, 9.0))), Stroke::new(1.8, color)));
    })
    .on_hover_text(name)
}

/// Kürzt `text` in der Mitte mit „…“ so, dass es in `max_width` passt; Anfang und Ende bleiben erhalten (bei Dateinamen
/// ist das Ende die Endung). Passt der Text, bleibt er unverändert.
pub fn fit_text(painter: &Painter, text: &str, font: FontId, max_width: f32) -> String {
    let width = |s: &str| painter.layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE).size().x;
    if width(text) <= max_width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let candidate = |kept: usize| {
        let (head, tail) = (kept.div_ceil(2), kept / 2);
        format!("{}…{}", chars[..head].iter().collect::<String>(), chars[chars.len() - tail..].iter().collect::<String>())
    };
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if width(&candidate(mid)) <= max_width { lo = mid } else { hi = mid - 1 }
    }
    candidate(lo)
}

/// Dunkles Feld mit heller Schrift für Auswahlfelder (egui-ComboBox) im Entwurfsstil; `height` ist die Feldhöhe.
pub fn dark_field_style(ui: &mut Ui, height: f32) {
    let v = ui.visuals_mut();
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.weak_bg_fill = VALUE_FIELD;
        w.bg_fill = VALUE_FIELD;
        w.bg_stroke = Stroke::new(1.0, KEY_EDGE);
        w.fg_stroke = Stroke::new(1.0, INK);
    }
    ui.spacing_mut().interact_size.y = height;
}

/// Eine Haupttaste (zum Beispiel Speichern): cremefarben, ohne Zustand.
pub fn key_primary(ui: &mut Ui, rect: Rect, label: &str, accessible: &str) -> Response {
    let response = ui.interact(rect, Id::new(("ergr-key", accessible, rect.min.x as i32, rect.min.y as i32)), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect.translate(vec2(0.0, 1.5)), 3.0, Color32::from_black_alpha(110));
    paint_gradient(painter, rect, KEY_LIGHT, KEY_DARK);
    painter.hline(rect.shrink2(vec2(2.0, 0.0)).x_range(), rect.top() + 1.0, Stroke::new(1.0, Color32::from_white_alpha(120)));
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0, if response.hovered() { INK } else { RING_EDGE }), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(13.0), KEY_INK_DOWN);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, accessible));
    response
}

/// Ein kleiner Pfeil nach unten (der egui-Standardfont hat kein „▾“).
pub fn chevron_down(painter: &Painter, center: Pos2, color: Color32) {
    painter.add(Shape::line(vec![center + vec2(-4.0, -2.0), center + vec2(0.0, 2.5), center + vec2(4.0, -2.0)], Stroke::new(1.6, color)));
}
