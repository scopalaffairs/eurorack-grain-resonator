//! Routing: der Automat der Patchbay (ohne egui), die Kabel aus `Patch::has` und beide Matrizen auf demselben Patch.
mod common;

use common::rig::*;
use egui::{pos2, vec2, Event, Modifiers, Pos2};
use ergr_dsp_core::patch::{Dst, Patch, Src};
use ergr_plugin::ui::patchbay::*;
use ergr_plugin::ui::routing::*;
use std::sync::atomic::{AtomicU32, Ordering};

fn all_pairs() -> Vec<(Src, Dst)> {
    Src::ALL.into_iter().flat_map(|s| Dst::ALL.into_iter().map(move |d| (s, d))).collect()
}

#[test]
fn a_source_then_a_destination_toggles_the_same_cell_as_the_matrix() {
    assert_eq!(all_pairs().len(), 15);
    for (s, d) in all_pairs() {
        let mut state = PatchbayState::default();
        let patch = Patch::DEFAULT;
        assert_eq!(state.handle(PatchbayEvent::Source(s), patch), patch, "die Wahl einer Quelle ändert nichts");
        assert_eq!(state.selected, Some(s));
        let after = state.handle(PatchbayEvent::Destination(d), patch);
        assert_eq!(after, patch.toggled(s, d), "{s:?} nach {d:?}");
        assert_eq!(state.selected, None, "nach dem Schalten ist die Auswahl leer");
    }
}

#[test]
fn the_selection_rules_of_the_patchbay() {
    let patch = Patch::DEFAULT;
    // Eine zweite Quelle ersetzt die erste.
    let mut state = PatchbayState::default();
    state.handle(PatchbayEvent::Source(Src::Exc), patch);
    state.handle(PatchbayEvent::Source(Src::Grn), patch);
    assert_eq!(state.selected, Some(Src::Grn));
    assert_eq!(state.handle(PatchbayEvent::Destination(Dst::Out), patch), patch.toggled(Src::Grn, Dst::Out));
    // Ein Ziel ohne Quelle ändert nichts.
    let mut state = PatchbayState::default();
    assert_eq!(state.handle(PatchbayEvent::Destination(Dst::Out), patch), patch);
    assert_eq!(state.selected, None);
    // Escape und ein Klick auf die freie Platte brechen die Auswahl ab.
    for cancel in [PatchbayEvent::Escape, PatchbayEvent::FreePlate] {
        let mut state = PatchbayState::default();
        state.handle(PatchbayEvent::Source(Src::Mem), patch);
        assert_eq!(state.handle(cancel, patch), patch);
        assert_eq!(state.selected, None);
    }
    // Ein Klick auf ein Kabel trennt genau diese Verbindung.
    let mut state = PatchbayState::default();
    let cut = state.handle(PatchbayEvent::Cable(Src::Grn, Dst::Res), patch);
    assert!(patch.has(Src::Grn, Dst::Res) && !cut.has(Src::Grn, Dst::Res));
    assert_eq!(cut.bits(), patch.bits() & !(1 << (Dst::Res as u32 * 8 + Src::Grn as u32)), "nur dieses Bit");
}

#[test]
fn self_connections_and_several_sources_per_destination_are_all_cables() {
    let patch = [(Src::Res, Dst::Res), (Src::Mem, Dst::Mem), (Src::Exc, Dst::Res), (Src::Grn, Dst::Res), (Src::Mem, Dst::Res)]
        .into_iter()
        .fold(Patch::EMPTY, |p, (s, d)| p.with(s, d, true));
    let mut cables = cables(patch).iter().map(|(s, d)| (*s as u32, *d as u32)).collect::<Vec<_>>();
    cables.sort();
    let mut expected = [(Src::Res, Dst::Res), (Src::Mem, Dst::Mem), (Src::Exc, Dst::Res), (Src::Grn, Dst::Res), (Src::Mem, Dst::Res)]
        .iter()
        .map(|(s, d)| (*s as u32, *d as u32))
        .collect::<Vec<_>>();
    expected.sort();
    assert_eq!(cables, expected);
}

#[test]
fn every_one_of_the_32768_patches_has_as_many_cables_as_set_bits() {
    for k in 0u32..32_768 {
        let bits = (k & 0x1F) | ((k >> 5) & 0x1F) << 8 | ((k >> 10) & 0x1F) << 16;
        let patch = Patch::from_bits(bits);
        let list = cables(patch);
        assert_eq!(list.len() as u32, k.count_ones(), "Muster {k:#x}");
        let rebuilt = list.iter().fold(Patch::EMPTY, |p, (s, d)| p.with(*s, *d, true));
        assert_eq!(rebuilt, patch, "Muster {k:#x}");
    }
    // Fremde Bits aus einem beschädigten Zustand erzeugen keine Kabel.
    assert_eq!(cables(Patch::from_bits(0xFFFF_FFFF)).len(), 15);
}

#[test]
fn the_selection_survives_a_patch_that_changes_underneath() {
    let mut state = PatchbayState::default();
    state.handle(PatchbayEvent::Source(Src::Exc), Patch::DEFAULT);
    let after = state.handle(PatchbayEvent::Destination(Dst::Out), Patch::EMPTY);
    assert_eq!(after, Patch::EMPTY.with(Src::Exc, Dst::Out, true));
}

#[test]
fn a_cable_names_its_ends_for_the_tooltip() {
    assert_eq!(cable_label(Src::Exc, Dst::Res), "Exciter nach Resonator");
    assert_eq!(cable_label(Src::Res, Dst::Mem), "Resonator nach Memory Aufnahme");
    assert_eq!(cable_label(Src::Mem, Dst::Out), "Memory nach Output");
}

fn run(rig: &mut Rig, atomic: &AtomicU32, state: &mut PatchbayState, events: Vec<Event>, view: View) -> Frame {
    rig.frame(events, |ui, _, _| match view {
        View::Small => {
            signal_matrix(ui, atomic, [true; 5]);
        }
        View::Patchbay => patchbay_view(ui, atomic, state, [true; 5]),
    })
}

#[derive(Clone, Copy)]
enum View {
    Small,
    Patchbay,
}

fn click_at(rig: &mut Rig, atomic: &AtomicU32, state: &mut PatchbayState, at: Pos2, view: View) -> Frame {
    run(rig, atomic, state, vec![], view);
    run(rig, atomic, state, vec![Event::PointerMoved(at), press(at, true, Modifiers::NONE)], view);
    run(rig, atomic, state, vec![press(at, false, Modifiers::NONE)], view)
}

#[test]
fn the_small_matrix_and_the_large_matrix_edit_the_same_atomic() {
    for (s, d) in all_pairs() {
        for (name, at) in [("klein", small_cell_center(s, d)), ("groß", large_cell_center(s, d))] {
            let (mut rig, mut state) = (Rig::new(), PatchbayState::default());
            let atomic = AtomicU32::new(Patch::DEFAULT.bits());
            let view = if name == "klein" { View::Small } else { View::Patchbay };
            click_at(&mut rig, &atomic, &mut state, at, view);
            assert_eq!(atomic.load(Ordering::Relaxed), Patch::DEFAULT.toggled(s, d).bits(), "{name}: {s:?} nach {d:?}");
        }
    }
}

#[test]
fn sockets_and_a_click_on_a_cable_work_on_the_same_atomic() {
    let (mut rig, mut state) = (Rig::new(), PatchbayState::default());
    let atomic = AtomicU32::new(Patch::DEFAULT.bits());
    // Quellbuchse, dann Zielbuchse schaltet dieselbe Zelle wie die Matrix.
    click_at(&mut rig, &atomic, &mut state, source_box_rect(Src::Osc).center(), View::Patchbay);
    assert_eq!(state.selected, Some(Src::Osc));
    let frame = run(&mut rig, &atomic, &mut state, vec![], View::Patchbay);
    assert!(frame.texts.iter().any(|(t, _)| t == "Ziel für Oscillator wählen."), "{:?}", frame.texts);
    click_at(&mut rig, &atomic, &mut state, dest_box_rect(Dst::Out).center(), View::Patchbay);
    assert_eq!(atomic.load(Ordering::Relaxed), Patch::DEFAULT.toggled(Src::Osc, Dst::Out).bits());
    assert_eq!(state.selected, None);
    // Escape bricht die Auswahl ab.
    click_at(&mut rig, &atomic, &mut state, source_box_rect(Src::Exc).center(), View::Patchbay);
    run(&mut rig, &atomic, &mut state, vec![common::rig::key_event(egui::Key::Escape, Modifiers::NONE)], View::Patchbay);
    assert_eq!(state.selected, None);
    // Ein Klick auf die Mitte des Kabels Exciter nach Resonator trennt es.
    let before = atomic.load(Ordering::Relaxed);
    assert!(Patch::from_bits(before).has(Src::Exc, Dst::Res));
    click_at(&mut rig, &atomic, &mut state, cable_point(Src::Exc, Dst::Res, 0.5), View::Patchbay);
    assert_eq!(atomic.load(Ordering::Relaxed), Patch::from_bits(before).with(Src::Exc, Dst::Res, false).bits());
    // Ein Klick auf die freie Platte ändert nichts.
    let bits = atomic.load(Ordering::Relaxed);
    click_at(&mut rig, &atomic, &mut state, pos2(500.0, 130.0), View::Patchbay);
    assert_eq!(atomic.load(Ordering::Relaxed), bits);
}

#[test]
fn pointing_at_a_cable_names_its_ends() {
    let (mut rig, mut state) = (Rig::new(), PatchbayState::default());
    let atomic = AtomicU32::new(Patch::DEFAULT.bits());
    let at = cable_point(Src::Grn, Dst::Res, 0.5);
    run(&mut rig, &atomic, &mut state, vec![], View::Patchbay);
    let frame = run(&mut rig, &atomic, &mut state, vec![Event::PointerMoved(at)], View::Patchbay);
    assert!(frame.texts.iter().any(|(t, _)| t == "Grains nach Resonator"), "{:?}", frame.texts);
    let far = run(&mut rig, &atomic, &mut state, vec![Event::PointerMoved(pos2(600.0, 150.0))], View::Patchbay);
    assert!(!far.texts.iter().any(|(t, _)| t == "Grains nach Resonator"));
}

#[test]
fn both_views_draw_every_kind_of_patch_without_panicking() {
    let mut rig = Rig::new();
    let mut state = PatchbayState::default();
    state.selected = Some(Src::Res);
    for bits in [0, Patch::DEFAULT.bits(), u32::MAX, 0x00_1F_1F_1F, 0x0010_100D] {
        let atomic = AtomicU32::new(bits);
        for view in [View::Small, View::Patchbay] {
            let frame = run(&mut rig, &atomic, &mut state, vec![], view);
            assert!(frame.shapes > 50, "bits {bits:#x}: nichts gezeichnet");
        }
    }
    let _ = vec2(0.0, 0.0);
}

#[test]
fn the_off_marker_in_the_small_matrix_is_at_least_11_points() {
    let (mut rig, mut state) = (Rig::new(), PatchbayState::default());
    let atomic = AtomicU32::new(Patch::DEFAULT.bits());
    let frame = rig.frame(vec![], |ui, _, _| {
        signal_matrix(ui, &atomic, [true, false, true, true, true]);
    });
    let _ = &mut state;
    let size = frame.text_sizes.iter().find(|(t, _)| t == "AUS").map(|(_, s)| *s).expect("„AUS“ fehlt");
    assert!(size >= 11.0, "„AUS“ ist {size} Punkte groß");
}
