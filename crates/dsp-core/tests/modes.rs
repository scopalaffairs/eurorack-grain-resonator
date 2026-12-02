use ergr_dsp_core::modes::{ratio, ratio_for_material, TABLES};
use ergr_dsp_core::resonator::MAX_MODES;

#[test]
fn every_table_starts_at_one_and_rises_strictly() {
    for t in 0..TABLES {
        assert_eq!(ratio(t, 0), 1.0, "Tabelle {t}");
        for i in 1..MAX_MODES {
            assert!(ratio(t, i) > ratio(t, i - 1), "Tabelle {t}, Mode {i}");
        }
    }
}

#[test]
fn known_values_of_each_family() {
    assert_eq!(ratio(0, 3), 4.0); // harmonisch
    assert_eq!(ratio(1, 3), 7.0); // ungeradzahlig
    // Frei-freier Stab: 1, 2.756, 5.404, 8.933 (Literaturwerte).
    for (i, expected) in [1.0f32, 2.756, 5.404, 8.933].iter().enumerate() {
        assert!((ratio(2, i) - expected).abs() < 0.01, "Stab Mode {i}: {}", ratio(2, i));
    }
}

#[test]
fn material_blends_between_neighbouring_tables_and_hits_the_ends() {
    for i in 0..MAX_MODES {
        assert_eq!(ratio_for_material(0.0, i), ratio(0, i));
        assert!((ratio_for_material(1.0, i) - ratio(3, i)).abs() < 1e-4);
        let mid = ratio_for_material(0.5, i);
        let (a, b) = (ratio(1, i), ratio(2, i));
        assert!(mid >= a.min(b) - 1e-4 && mid <= a.max(b) + 1e-4);
    }
}

#[test]
fn material_stays_monotonic_over_its_whole_range_and_clamps_out_of_range_input() {
    for step in 0..=100 {
        let m = step as f32 / 100.0;
        for i in 1..MAX_MODES {
            assert!(ratio_for_material(m, i) > ratio_for_material(m, i - 1));
        }
    }
    assert_eq!(ratio_for_material(-3.0, 5), ratio_for_material(0.0, 5));
    assert_eq!(ratio_for_material(9.0, 5), ratio_for_material(1.0, 5));
}
