//! Die Routingansichten: kleine Matrix (Signalweg) und große Patchbay mit Kabeln und vergrößerter Matrix. Beide lesen
//! und schreiben denselben `Patch` im selben `AtomicU32`; Maße und Farben stammen aus `index.html`.

use crate::ui::layout::{rect, Region};
use crate::ui::palette::{plate_gradient, ACCENT, INK, INK_SOFT};
use crate::ui::patchbay::{cable_label, cables, dst_label, src_label, PatchbayEvent, PatchbayState};
use crate::ui::plate::spaced_text;
use crate::ui::widgets::{key_with, KEY_FACE_EDGE};
use egui::epaint::CubicBezierShape;
use egui::{pos2, vec2, Align2, Color32, FontId, Id, Key, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType};
use ergr_dsp_core::patch::{Dst, Patch, Src};
use std::sync::atomic::{AtomicU32, Ordering};

const DARK_PANEL: Color32 = Color32::from_rgb(0x22, 0x2e, 0x33);
const PANEL_EDGE: Color32 = Color32::from_rgb(0x59, 0x6e, 0x70);
const BOX_FILL: Color32 = Color32::from_rgb(0x27, 0x3b, 0x43);
const BOX_SELECTED: Color32 = Color32::from_rgb(0x40, 0x5b, 0x62);
const BOX_EDGE: Color32 = Color32::from_rgb(0x71, 0x82, 0x86);

/// Die Farbe einer Quelle: Kabel und Buchsen tragen sie.
pub fn route_color(src: Src) -> Color32 {
    match src {
        Src::Exc => Color32::from_rgb(0xd7, 0xbc, 0x7e),
        Src::Osc => Color32::from_rgb(0xc1, 0xc9, 0xb3),
        Src::Grn => Color32::from_rgb(0xa9, 0xc8, 0xb5),
        Src::Mem => Color32::from_rgb(0xdf, 0xa8, 0x6d),
        Src::Res => Color32::from_rgb(0x94, 0xc9, 0xd2),
    }
}

pub fn small_cell_center(src: Src, dst: Dst) -> Pos2 {
    pos2([207.0, 278.0, 349.0][dst as usize], 685.0 + 22.0 * src as usize as f32)
}

pub fn large_cell_center(src: Src, dst: Dst) -> Pos2 {
    pos2([1165.0, 1245.0, 1323.0][dst as usize], 244.0 + 72.0 * src as usize as f32)
}

fn source_y(src: Src) -> f32 {
    [221.0, 299.0, 377.0, 455.0, 533.0][src as usize]
}

fn dest_y(dst: Dst) -> f32 {
    [252.0, 377.0, 502.0][dst as usize]
}

pub fn source_box_rect(src: Src) -> Rect {
    Rect::from_min_size(pos2(49.0, source_y(src) - 27.0), vec2(209.0, 54.0))
}

pub fn dest_box_rect(dst: Dst) -> Rect {
    Rect::from_min_size(pos2(785.0, dest_y(dst) - 29.0), vec2(184.0, 58.0))
}

fn cable_points(src: Src, dst: Dst) -> [Pos2; 4] {
    let (y1, y2) = (source_y(src), dest_y(dst));
    [pos2(241.0, y1), pos2(456.0, y1 + 65.0), pos2(585.0, y2 + 93.0), pos2(802.0, y2)]
}

/// Ein Punkt des Kabels bei `t` von 0 (Quellbuchse) bis 1 (Zielbuchse).
pub fn cable_point(src: Src, dst: Dst, t: f32) -> Pos2 {
    let [p0, p1, p2, p3] = cable_points(src, dst);
    let u = 1.0 - t;
    let mix = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
    pos2(mix(p0.x, p1.x, p2.x, p3.x), mix(p0.y, p1.y, p2.y, p3.y))
}

fn distance_to_cable(src: Src, dst: Dst, at: Pos2) -> f32 {
    let points: Vec<Pos2> = (0..=48).map(|i| cable_point(src, dst, i as f32 / 48.0)).collect();
    points
        .windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let ab = b - a;
            let t = (((at - a).dot(ab)) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
            (at - (a + ab * t)).length()
        })
        .fold(f32::MAX, f32::min)
}

fn nearest_cable(patch: Patch, at: Pos2) -> Option<(Src, Dst)> {
    cables(patch)
        .into_iter()
        .map(|(s, d)| ((s, d), distance_to_cable(s, d, at)))
        .filter(|(_, dist)| *dist <= 6.0)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(c, _)| c)
}

/// Eine Buchse: dunkle Fassung, Rand, Füllung in der Farbe bei Verbindung, sonst dunkle Mulde.
fn socket(painter: &Painter, center: Pos2, radius: f32, on: bool, tint: Color32) {
    painter.circle_filled(center, radius + 2.0, Color32::from_rgb(0x0f, 0x1c, 0x22));
    painter.circle_filled(center, radius, Color32::from_rgb(0x56, 0x66, 0x66));
    painter.circle_stroke(center, radius, Stroke::new(1.0, Color32::from_rgb(0x8d, 0x9f, 0x99)));
    painter.circle_filled(center, radius - 3.0, if on { tint } else { Color32::from_rgb(0x14, 0x23, 0x2a) });
    if on {
        painter.circle_filled(center - vec2(1.0, 1.0), if radius > 12.0 { 3.0 } else { 1.8 }, Color32::from_rgb(0xff, 0xf3, 0xcd).gamma_multiply(0.7));
    }
}

/// Eine Routingzelle. `name` nennt Quelle und Ziel („Exciter nach Resonator“) für Tooltip und Hilfsmittel.
pub fn routing_cell(ui: &mut Ui, cell: Rect, on: bool, tint: Color32, name: &str) -> Response {
    let response = ui.interact(cell, Id::new(("ergr-cell", name, cell.center().x as i32, cell.center().y as i32)), Sense::click());
    let radius = (cell.width().min(cell.height()) / 2.0 - 3.0).max(5.0);
    socket(ui.painter(), cell.center(), radius, on, tint);
    if response.hovered() {
        ui.painter().circle_stroke(cell.center(), radius + 3.0, Stroke::new(1.5, INK));
    }
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, name));
    response.on_hover_text(name)
}

pub fn dark_panel(painter: &Painter, panel: Rect) {
    painter.rect_filled(panel, 3.0, DARK_PANEL);
    painter.rect_stroke(panel, 3.0, Stroke::new(1.0, PANEL_EDGE), StrokeKind::Inside);
    painter.hline(panel.shrink2(vec2(3.0, 0.0)).x_range(), panel.top() + 1.5, Stroke::new(1.0, Color32::from_white_alpha(35)));
}

fn store(atomic: &AtomicU32, before: u32, after: Patch) {
    if after.bits() != before {
        atomic.store(after.bits(), Ordering::Relaxed);
    }
}

/// Der Signalweg: die kleine Matrix mit allen 15 Zellen, immer sichtbar und bedienbar. Liefert, ob die Taste
/// „Patchbay“ geklickt wurde.
pub fn signal_matrix(ui: &mut Ui, patch: &AtomicU32, enabled: [bool; 5]) -> bool {
    let panel = rect(Region::Signal);
    dark_panel(ui.painter(), panel);
    spaced_text(ui.painter(), pos2(42.0, 648.0), Align2::LEFT_CENTER, "SIGNALWEG", 12.0, INK, 1.2);
    let to_patchbay = key_with(ui, Rect::from_min_size(pos2(278.0, 634.0), vec2(119.0, 24.0)), "Patchbay öffnen", false, |painter, face, color| {
        painter.text(pos2(face.left() + 14.0, face.center().y), Align2::LEFT_CENTER, "PATCHBAY", FontId::proportional(12.0), color);
        let c = pos2(face.right() - 14.0, face.center().y);
        painter.add(Shape::line(vec![c + vec2(-2.5, -4.0), c + vec2(2.0, 0.0), c + vec2(-2.5, 4.0)], Stroke::new(1.6, color)));
    });
    for (dst, title) in Dst::ALL.into_iter().zip(["RES", "MEM REC", "OUT"]) {
        spaced_text(ui.painter(), pos2(small_cell_center(Src::Exc, dst).x, 670.0), Align2::CENTER_CENTER, title, 10.0, INK_SOFT, 0.8);
    }
    let bits = patch.load(Ordering::Relaxed);
    let mut now = Patch::from_bits(bits);
    for src in Src::ALL {
        let y = small_cell_center(src, Dst::Res).y;
        ui.painter().text(pos2(44.0, y), Align2::LEFT_CENTER, src_label(src), FontId::proportional(12.0), INK);
        if !enabled[src as usize] {
            ui.painter().text(pos2(143.0, y), Align2::LEFT_CENTER, "AUS", FontId::proportional(11.0), INK_SOFT);
        }
        for dst in Dst::ALL {
            let cell = Rect::from_center_size(small_cell_center(src, dst), vec2(20.0, 20.0));
            if routing_cell(ui, cell, now.has(src, dst), route_color(src), &cable_label(src, dst)).clicked() {
                now = now.toggled(src, dst);
            }
        }
    }
    store(patch, bits, now);
    to_patchbay.clicked()
}

/// Die Patchbay-Ansicht anstelle der Modulplatten: Quellen links, Ziele rechts, Kabel aus `Patch::has`, daneben die
/// vergrößerte Matrix. `enabled` sagt, welche Module an sind („AUSGANG“ oder „MODUL AUS“ an der Quelle).
pub fn patchbay_view(ui: &mut Ui, patch: &AtomicU32, state: &mut PatchbayState, enabled: [bool; 5]) {
    let bits = patch.load(Ordering::Relaxed);
    let mut now = Patch::from_bits(bits);
    let mut events: Vec<PatchbayEvent> = Vec::new();

    let board = rect(Region::Patchbay);
    dark_panel(ui.painter(), board);
    spaced_text(ui.painter(), pos2(board.left() + 41.0, board.top() + 23.0), Align2::LEFT_CENTER, "PATCHBAY", 15.0, INK, 1.2);
    spaced_text(ui.painter(), pos2(49.0, 175.0), Align2::LEFT_CENTER, "QUELLEN", 11.0, INK_SOFT, 1.0);
    spaced_text(ui.painter(), pos2(931.0, 175.0), Align2::RIGHT_CENTER, "ZIELE", 11.0, INK_SOFT, 1.0);
    // Zuerst die Platte: was später angelegt wird (Buchsen), hat beim Anklicken Vorrang.
    let plate = ui.interact(board, Id::new("ergr-patchbay-plate"), Sense::click());
    let pointer = plate.hover_pos().or_else(|| plate.interact_pointer_pos());
    let hovered_cable = pointer.and_then(|at| nearest_cable(now, at));
    for (src, dst) in cables(now) {
        let points = cable_points(src, dst);
        let hot = hovered_cable == Some((src, dst));
        let curve = |width: f32, color: Color32| Shape::CubicBezier(CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, Stroke::new(width, color)));
        ui.painter().add(curve(if hot { 9.0 } else { 7.0 }, Color32::from_rgb(0x07, 0x12, 0x16).gamma_multiply(0.7)));
        ui.painter().add(curve(if hot { 6.0 } else { 5.0 }, route_color(src)));
    }
    for src in Src::ALL {
        let (boxed, y) = (source_box_rect(src), source_y(src));
        let selected = state.selected == Some(src);
        let response = ui.interact(boxed, Id::new(("ergr-source", src as usize)), Sense::click());
        let painter = ui.painter();
        painter.rect_filled(boxed, 3.0, if selected { BOX_SELECTED } else { BOX_FILL });
        painter.rect_stroke(boxed, 3.0, Stroke::new(if selected { 1.5 } else { 1.0 }, if selected { Color32::from_rgb(0xf0, 0xd3, 0xa0) } else { BOX_EDGE }), StrokeKind::Inside);
        spaced_text(painter, pos2(65.0, y - 5.0), Align2::LEFT_CENTER, &src_label(src).to_uppercase(), 12.0, INK, 1.0);
        let status = if enabled[src as usize] { "AUSGANG" } else { "MODUL AUS" };
        painter.text(pos2(65.0, y + 15.0), Align2::LEFT_CENTER, status, FontId::proportional(11.0), INK_SOFT);
        socket(painter, pos2(241.0, y), 15.0, now.has_output(src), route_color(src));
        response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, selected, format!("Quelle {} wählen", src_label(src))));
        if response.clicked() {
            events.push(PatchbayEvent::Source(src));
        }
    }
    for dst in Dst::ALL {
        let (boxed, y) = (dest_box_rect(dst), dest_y(dst));
        let response = ui.interact(boxed, Id::new(("ergr-dest", dst as usize)), Sense::click());
        let painter = ui.painter();
        painter.rect_filled(boxed, 3.0, BOX_FILL);
        painter.rect_stroke(boxed, 3.0, Stroke::new(1.0, BOX_EDGE), StrokeKind::Inside);
        let fed = Src::ALL.into_iter().any(|s| now.has(s, dst));
        socket(painter, pos2(802.0, y), 15.0, fed, ACCENT);
        let (name, sub) = match dst {
            Dst::Res => ("RESONATOR", "EINGANG"),
            Dst::Mem => ("MEMORY", "AUFNAHME"),
            Dst::Out => ("OUTPUT", "EINGANG"),
        };
        spaced_text(painter, pos2(833.0, y - 5.0), Align2::LEFT_CENTER, name, 11.0, INK, 1.0);
        painter.text(pos2(833.0, y + 15.0), Align2::LEFT_CENTER, sub, FontId::proportional(11.0), INK_SOFT);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("Ziel {} wählen", dst_label(dst))));
        if response.clicked() {
            events.push(PatchbayEvent::Destination(dst));
        }
    }
    let hint = match state.selected {
        Some(src) => format!("Ziel für {} wählen.", src_label(src)),
        None => "Buchse: Quelle wählen, dann Ziel. Kabel anklicken: Verbindung trennen.".to_string(),
    };
    ui.painter().text(pos2(50.0, 592.0), Align2::LEFT_CENTER, hint, FontId::proportional(12.0), INK_SOFT);
    if let (Some((src, dst)), Some(at)) = (hovered_cable, pointer) {
        let text = cable_label(src, dst);
        let galley = ui.painter().layout_no_wrap(text.clone(), FontId::proportional(12.0), INK);
        let tip = Rect::from_min_size(at + vec2(14.0, 14.0), galley.size() + vec2(12.0, 8.0));
        ui.painter().rect_filled(tip, 3.0, Color32::from_rgb(0x0d, 0x1a, 0x20));
        ui.painter().rect_stroke(tip, 3.0, Stroke::new(1.0, KEY_FACE_EDGE), StrokeKind::Inside);
        ui.painter().text(tip.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.0), INK);
    }
    if plate.clicked() {
        events.push(match plate.interact_pointer_pos().and_then(|at| nearest_cable(now, at)) {
            Some((src, dst)) => PatchbayEvent::Cable(src, dst),
            None => PatchbayEvent::FreePlate,
        });
    }
    if state.selected.is_some() && ui.input(|i| i.key_pressed(Key::Escape)) {
        events.push(PatchbayEvent::Escape);
    }

    // Die große Matrix: dieselben 15 Zellen.
    let matrix = rect(Region::Matrix);
    ui.painter().add(plate_gradient(matrix));
    ui.painter().rect_stroke(matrix, 3.0, Stroke::new(1.0, Color32::from_rgb(0x0b, 0x13, 0x16)), StrokeKind::Inside);
    spaced_text(ui.painter(), pos2(matrix.left() + 41.0, matrix.top() + 23.0), Align2::LEFT_CENTER, "MATRIX", 15.0, INK, 1.2);
    for (dst, title) in Dst::ALL.into_iter().zip(["RES", "MEM REC", "OUT"]) {
        spaced_text(ui.painter(), pos2(large_cell_center(Src::Exc, dst).x, 193.0), Align2::CENTER_CENTER, title, 10.0, INK_SOFT, 0.8);
    }
    for src in Src::ALL {
        let y = large_cell_center(src, Dst::Res).y;
        ui.painter().hline(1018.0..=1357.0, y + 31.0, Stroke::new(1.0, Color32::from_white_alpha(40)));
        ui.painter().text(pos2(1019.0, y), Align2::LEFT_CENTER, src_label(src), FontId::proportional(13.0), INK);
        for dst in Dst::ALL {
            let cell = Rect::from_center_size(large_cell_center(src, dst), vec2(34.0, 34.0));
            if routing_cell(ui, cell, now.has(src, dst), route_color(src), &cable_label(src, dst)).clicked() {
                now = now.toggled(src, dst);
            }
        }
    }
    ui.painter().text(pos2(1018.0, 595.0), Align2::LEFT_CENTER, "Schalter und Audioverbindungen sind unabhängig.", FontId::proportional(11.0), INK_SOFT);

    for event in events {
        now = state.handle(event, now);
    }
    store(patch, bits, now);
}
