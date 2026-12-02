//! Farben des Petrol-Entwurfs (Tabelle „Material, Farbe und Schrift“ der Spec) und die Kontrastrechnung dazu.

use egui::{pos2, Color32, Mesh, Rect};

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub const HOUSING: Color32 = rgb(0x22292b);
pub const PLATE_TOP: Color32 = rgb(0x466574);
pub const PLATE_MID: Color32 = rgb(0x314e5d);
pub const PLATE_BOTTOM: Color32 = rgb(0x283f4c);
/// Hauptbeschriftung.
pub const INK: Color32 = rgb(0xf1ede3);
/// Nebenbeschriftung. Auf der hellsten Stelle der Platte erreicht sie 4,51:1 und ist damit die dunkelste lesbare Schrift.
pub const INK_SOFT: Color32 = rgb(0xd7ddd6);
/// Beschriftung eines abgeschalteten Moduls: bleibt so lesbar wie die Nebenbeschriftung. „AUS“ steht ausgeschrieben
/// daneben und die Regler werden dunkler, die Schrift nicht.
pub const INK_OFF: Color32 = INK_SOFT;
pub const VALUE_FIELD: Color32 = rgb(0x13232a);
/// Knopfzeiger und aktive Skalen.
pub const ACCENT: Color32 = rgb(0xe9bb70);
pub const TRACE: Color32 = rgb(0xa4d4bb);
/// Grund der Monitorfläche (aus `instrument.svg`, nicht in der Spec-Tabelle).
pub const MONITOR_BG: Color32 = rgb(0x0f1c22);
/// Cremefarbene Tasten und Memory-Knopf: Verlauf von hell nach dunkel.
pub const KEY_LIGHT: Color32 = rgb(0xf4efde);
pub const KEY_DARK: Color32 = rgb(0xa79f8b);

fn linear(channel: u8) -> f32 {
    let c = channel as f32 / 255.0;
    if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn luminance(c: Color32) -> f32 {
    0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
}

/// Kontrastverhältnis nach WCAG 2.x (1 bis 21), unabhängig von der Reihenfolge der Farben.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Verlauf einer Platte: oben, Mitte (bei der halben Höhe) und unten, über die ganze Breite. Zwei gestapelte Vierecke
/// mit Eckfarben, keine Textur und keine Rechnung pro Bild.
pub fn plate_gradient(rect: Rect) -> Mesh {
    let mut mesh = Mesh::default();
    let mid = rect.center().y;
    for (y0, c0, y1, c1) in [(rect.top(), PLATE_TOP, mid, PLATE_MID), (mid, PLATE_MID, rect.bottom(), PLATE_BOTTOM)] {
        let first = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(rect.left(), y0), c0);
        mesh.colored_vertex(pos2(rect.right(), y0), c0);
        mesh.colored_vertex(pos2(rect.right(), y1), c1);
        mesh.colored_vertex(pos2(rect.left(), y1), c1);
        mesh.add_triangle(first, first + 1, first + 2);
        mesh.add_triangle(first, first + 2, first + 3);
    }
    mesh
}
