//! Geometrie der Instrumentansicht (Spec, Tabelle „Aufbau der Instrumentansicht“), Zoomstufen und Fenstergröße.
use egui::{pos2, vec2, Rect};
use ergr_plugin::ui::layout::*;
use std::time::Duration;

fn t(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

#[test]
fn regions_equal_the_spec_table() {
    // Rechteck x, y, Breite, Höhe wörtlich aus der Spec.
    let table = [
        (Region::Header, [26.0, 20.0, 1348.0, 70.0]),
        (Region::Exciter, [26.0, 104.0, 230.0, 296.0]),
        (Region::Oscillator, [26.0, 408.0, 230.0, 204.0]),
        (Region::Grains, [264.0, 104.0, 334.0, 508.0]),
        (Region::Memory, [606.0, 104.0, 238.0, 508.0]),
        (Region::Resonator, [852.0, 104.0, 366.0, 508.0]),
        (Region::Out, [1226.0, 104.0, 148.0, 508.0]),
        (Region::Signal, [26.0, 624.0, 386.0, 170.0]),
        (Region::Monitor, [420.0, 624.0, 954.0, 170.0]),
        (Region::Status, [26.0, 806.0, 1348.0, 24.0]),
    ];
    for (region, [x, y, w, h]) in table {
        assert_eq!(rect(region), Rect::from_min_size(pos2(x, y), vec2(w, h)), "{region:?}");
    }
}

#[test]
fn patchbay_and_matrix_take_the_place_of_the_module_plates() {
    // Maße aus index.html (panel(26,104,966,508) und panel(1000,104,374,508)), dieselbe Fläche wie Exciter bis Out.
    assert_eq!(rect(Region::Patchbay), Rect::from_min_size(pos2(26.0, 104.0), vec2(966.0, 508.0)));
    assert_eq!(rect(Region::Matrix), Rect::from_min_size(pos2(1000.0, 104.0), vec2(374.0, 508.0)));
    let plates = Rect::from_min_max(pos2(26.0, 104.0), pos2(1374.0, 612.0));
    for region in [Region::Patchbay, Region::Matrix] {
        assert!(plates.contains_rect(rect(region)), "{region:?} liegt außerhalb der Plattenfläche");
    }
}

#[test]
fn no_region_overlaps_another_and_all_lie_inside_the_window() {
    let window = Rect::from_min_size(pos2(0.0, 0.0), REF_SIZE);
    for (view, regions) in [("Instrument", &Region::INSTRUMENT[..]), ("Patchbay", &Region::PATCHBAY_VIEW[..])] {
        for (i, a) in regions.iter().enumerate() {
            assert!(window.contains_rect(rect(*a)), "{view}: {a:?} liegt außerhalb von 1400 × 840");
            for b in &regions[i + 1..] {
                assert!(!rect(*a).intersects(rect(*b)), "{view}: {a:?} überlappt {b:?}");
            }
        }
    }
}

#[test]
fn the_two_zoom_steps_give_the_two_window_sizes() {
    assert_eq!(ZOOMS, [1.0, 0.9]);
    assert_eq!(window_size(1.0), (1400, 840));
    assert_eq!(window_size(0.9), (1260, 756));
}

#[test]
fn zoom_times_screen_scale_is_whole_for_common_scales() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for zoom in ZOOMS {
            let (w, h) = physical_size(zoom, scale).unwrap_or_else(|| panic!("Zoom {zoom} mal Skala {scale} ist nicht ganzzahlig"));
            assert_eq!((w as f32, h as f32), (1400.0 * zoom * scale, 840.0 * zoom * scale).into_rounded(), "Zoom {zoom}, Skala {scale}");
        }
    }
    assert_eq!(physical_size(0.9, 1.25), Some((1575, 945)));
    // Skala 1,1 ergibt bei Zoom 0,9 keine ganze Zahl (1386,0 mal 831,6): erlaubt, dann gibt es kein Maß.
    assert_eq!(physical_size(0.9, 1.1), None);
}

trait IntoRounded {
    fn into_rounded(self) -> (f32, f32);
}
impl IntoRounded for (f32, f32) {
    fn into_rounded(self) -> (f32, f32) {
        (self.0.round(), self.1.round())
    }
}

#[test]
fn fitting_zoom_picks_the_largest_step_that_fits() {
    assert_eq!(fitting_zoom(vec2(1400.0, 840.0)), 1.0);
    assert_eq!(fitting_zoom(vec2(1399.0, 840.0)), 0.9);
    assert_eq!(fitting_zoom(vec2(1260.0, 756.0)), 0.9);
    // Kleinere Fenster sind nicht unterstützt: die kleinste Stufe bleibt.
    assert_eq!(fitting_zoom(vec2(1000.0, 500.0)), 0.9);
}

#[test]
fn a_window_that_follows_the_request_needs_no_correction() {
    let mut tracker = ZoomTracker::new(0.9);
    tracker.request(1.0, t(0));
    for ms in [0, 200, 1_100, 5_000] {
        assert_eq!(tracker.settle(vec2(1400.0, 840.0), t(ms)), None, "bei {ms} ms");
    }
    assert_eq!(tracker.applied(), 1.0);
}

#[test]
fn a_window_that_refuses_to_grow_is_corrected_once() {
    let mut tracker = ZoomTracker::new(0.9);
    tracker.request(1.0, t(0));
    let window = vec2(1260.0, 756.0);
    assert_eq!(tracker.settle(window, t(500)), None, "die Frist läuft noch");
    assert_eq!(tracker.settle(window, t(1_100)), Some(ZoomCorrection { zoom: 0.9 }));
    assert_eq!(tracker.settle(window, t(5_000)), None, "kein zweiter Versuch");
    assert_eq!(tracker.applied(), 0.9);
}

#[test]
fn a_window_that_refuses_to_shrink_is_corrected_so_no_margin_is_drawn() {
    let mut tracker = ZoomTracker::new(1.0);
    tracker.request(0.9, t(0));
    let window = vec2(1400.0, 840.0);
    assert_eq!(tracker.settle(window, t(900)), None);
    assert_eq!(tracker.settle(window, t(1_100)), Some(ZoomCorrection { zoom: 1.0 }));
    assert_eq!(tracker.applied(), 1.0);
}
