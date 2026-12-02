//! Palette des Petrol-Entwurfs: Werte der Spec-Tabelle und die Kontrastschwellen (4,5:1 Text, 3:1 Konturen).
use egui::Color32;
use ergr_plugin::ui::palette::*;

const PLATES: [Color32; 3] = [PLATE_TOP, PLATE_MID, PLATE_BOTTOM];

#[test]
fn contrast_matches_known_pairs() {
    let black_on_white = contrast(Color32::BLACK, Color32::WHITE);
    assert!((black_on_white - 21.0).abs() < 0.05, "{black_on_white}");
    assert!((contrast(HOUSING, HOUSING) - 1.0).abs() < 1e-4);
    assert!((contrast(Color32::WHITE, Color32::BLACK) - black_on_white).abs() < 1e-4, "symmetrisch");
}

#[test]
fn the_palette_holds_the_spec_values() {
    assert_eq!(HOUSING, Color32::from_rgb(0x22, 0x29, 0x2b));
    assert_eq!([PLATE_TOP, PLATE_MID, PLATE_BOTTOM], [Color32::from_rgb(0x46, 0x65, 0x74), Color32::from_rgb(0x31, 0x4e, 0x5d), Color32::from_rgb(0x28, 0x3f, 0x4c)]);
    assert_eq!([INK, INK_SOFT], [Color32::from_rgb(0xf1, 0xed, 0xe3), Color32::from_rgb(0xd7, 0xdd, 0xd6)]);
    assert_eq!(VALUE_FIELD, Color32::from_rgb(0x13, 0x23, 0x2a));
    assert_eq!(ACCENT, Color32::from_rgb(0xe9, 0xbb, 0x70));
    assert_eq!(TRACE, Color32::from_rgb(0xa4, 0xd4, 0xbb));
    assert_eq!([KEY_LIGHT, KEY_DARK], [Color32::from_rgb(0xf4, 0xef, 0xde), Color32::from_rgb(0xa7, 0x9f, 0x8b)]);
}

#[test]
fn label_text_reads_on_every_part_of_a_plate() {
    for ink in [INK, INK_SOFT] {
        for plate in PLATES {
            let c = contrast(ink, plate);
            assert!(c >= 4.5, "{ink:?} auf {plate:?}: {c:.2}");
        }
    }
}

#[test]
fn values_read_on_the_value_field() {
    let c = contrast(INK, VALUE_FIELD);
    assert!(c >= 4.5, "{c:.2}");
}

#[test]
fn pointer_and_active_scale_stand_out() {
    for plate in PLATES {
        let c = contrast(ACCENT, plate);
        assert!(c >= 3.0, "Zeiger auf {plate:?}: {c:.2}");
    }
    let c = contrast(TRACE, MONITOR_BG);
    assert!(c >= 3.0, "Kurve auf dem Monitorgrund: {c:.2}");
}

#[test]
fn a_module_that_is_off_stays_readable() {
    for plate in PLATES {
        let c = contrast(INK_OFF, plate);
        assert!(c >= 4.5, "AUS-Beschriftung auf {plate:?}: {c:.2}");
    }
}

#[test]
fn the_gradient_runs_top_mid_bottom_over_the_full_width() {
    let rect = egui::Rect::from_min_max(egui::pos2(26.0, 104.0), egui::pos2(256.0, 400.0));
    let mesh = plate_gradient(rect);
    assert!(!mesh.is_empty());
    let xs = mesh.vertices.iter().map(|v| v.pos.x);
    assert_eq!(xs.clone().fold(f32::MAX, f32::min), rect.left());
    assert_eq!(xs.fold(f32::MIN, f32::max), rect.right());
    let color_at = |y: f32| -> Vec<Color32> { mesh.vertices.iter().filter(|v| v.pos.y == y).map(|v| v.color).collect() };
    for (y, expected) in [(rect.top(), PLATE_TOP), (rect.center().y, PLATE_MID), (rect.bottom(), PLATE_BOTTOM)] {
        let colors = color_at(y);
        assert!(!colors.is_empty(), "keine Eckpunkte bei y = {y}");
        assert!(colors.iter().all(|c| *c == expected), "bei y = {y}: {colors:?}, erwartet {expected:?}");
    }
    assert!(mesh.vertices.iter().all(|v| PLATES.contains(&v.color)), "nur die drei Stützfarben");
}
