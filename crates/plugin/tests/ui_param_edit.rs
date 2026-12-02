//! Reglerlogik ohne Fenster: Winkel, Gesten als Folge `Begin`, `Set`, `End` und das sichere Beenden offener Gesten
//! (Tests 9 bis 13 gegen aufgezeichnete Host-Aufrufe).
mod common;

use common::host::{Call, RecordingHost};
use ergr_plugin::params::ErgrParams;
use ergr_plugin::ui::gestures::*;
use ergr_plugin::ui::param_edit::*;
use nice_plug::prelude::*;
use std::sync::Arc;

fn assert_sets(edits: &[Edit], expected: &[f32]) {
    let sets: Vec<f32> = edits.iter().filter_map(|e| if let Edit::Set(v) = e { Some(*v) } else { None }).collect();
    assert_eq!(sets.len(), expected.len(), "{edits:?}");
    for (got, want) in sets.iter().zip(expected) {
        assert!((got - want).abs() < 1e-4, "{edits:?}, erwartet {expected:?}");
    }
}

#[test]
fn the_pointer_sweeps_270_degrees_from_lower_left_to_lower_right() {
    assert_eq!(SWEEP_DEG, 270.0);
    let deg = |n: f32| pointer_angle(n).to_degrees();
    for (n, want) in [(0.0, -135.0), (0.5, 0.0), (1.0, 135.0), (-1.0, -135.0), (2.0, 135.0)] {
        assert!((deg(n) - want).abs() < 1e-3, "{n}: {}", deg(n));
    }
}

#[test]
fn a_bipolar_parameter_points_up_at_its_middle() {
    let p = ErgrParams::default();
    for (name, n) in [
        ("tune", p.tune.unmodulated_normalized_value()),
        ("osc_tune", p.osc_tune.unmodulated_normalized_value()),
        ("grain_rate", p.grain_rate.unmodulated_normalized_value()),
    ] {
        assert!(pointer_angle(n).abs() < 1e-4, "{name} zeigt nicht auf 12 Uhr");
    }
}

#[test]
fn a_drag_is_one_begin_many_sets_one_end() {
    let mut g = Gesture::default();
    let mut edits = Vec::new();
    for dy in [-10.0, -20.0, 5.0] {
        edits.extend(g.drag(0.5, dy, false));
    }
    edits.extend(g.finish());
    assert_eq!(edits.len(), 5, "{edits:?}");
    assert_eq!(edits[0], Edit::Begin);
    assert_eq!(edits[4], Edit::End);
    assert_sets(&edits, &[0.55, 0.65, 0.625]);
    assert!(edits.iter().all(|e| !matches!(e, Edit::Set(v) if !(0.0..=1.0).contains(v))));
}

#[test]
fn a_drag_never_leaves_the_range() {
    let mut g = Gesture::default();
    let up = g.drag(0.9, -10_000.0, false);
    let down = g.drag(0.9, 10_000.0, false);
    assert_sets(&up, &[1.0]);
    assert_sets(&down, &[0.0]);
}

#[test]
fn shift_moves_one_tenth_as_far() {
    let coarse = Gesture::default().drag(0.5, -20.0, false);
    let fine = Gesture::default().drag(0.5, -20.0, true);
    assert_sets(&coarse, &[0.6]);
    assert_sets(&fine, &[0.51]);
}

#[test]
fn an_abandoned_gesture_still_ends() {
    let mut g = Gesture::default();
    g.drag(0.5, -1.0, false);
    assert_eq!(g.cancel(), vec![Edit::End]);
    assert!(Gesture::default().cancel().is_empty(), "ohne Geste nichts beenden");
    let mut g = Gesture::default();
    g.drag(0.5, -1.0, false);
    assert_eq!(g.finish(), vec![Edit::End]);
    assert!(g.finish().is_empty(), "zweimal beenden ergibt beim zweiten Mal nichts");
}

#[test]
fn the_user_wins_over_the_host_while_dragging() {
    let mut g = Gesture::default();
    g.drag(0.5, 0.0, false);
    // Der Host automatisiert den Wert auf 0,9: die Geste rechnet vom eigenen Stand weiter.
    let next = g.drag(0.9, -20.0, false);
    assert_sets(&next, &[0.6]);
}

#[test]
fn a_key_press_is_a_complete_gesture() {
    let step = |current: f32, up: bool, fine: bool| current + if up { 1.0 } else { -1.0 } * if fine { 0.01 } else { 0.1 };
    let up = key_edits(0.5, StepKey::Up, step);
    assert_eq!(up.len(), 3);
    assert_eq!((up[0], up[2]), (Edit::Begin, Edit::End));
    assert_sets(&up, &[0.6]);
    assert_sets(&key_edits(0.5, StepKey::FineDown, step), &[0.49]);
    assert_sets(&key_edits(0.5, StepKey::Home, step), &[0.0]);
    assert_sets(&key_edits(0.5, StepKey::End, step), &[1.0]);
    assert_sets(&key_edits(0.95, StepKey::Up, step), &[1.0]);
    assert_eq!(key_edits(0.5, StepKey::Home, step)[0], Edit::Begin);
}

#[test]
fn entry_parses_and_clamps_or_refuses() {
    let parse = |t: &str| t.trim().parse::<f32>().ok();
    let ok = entry_edits("0.4", parse);
    assert_eq!((ok[0], ok[2]), (Edit::Begin, Edit::End));
    assert_sets(&ok, &[0.4]);
    assert_sets(&entry_edits("7", parse), &[1.0]);
    assert!(entry_edits("abc", parse).is_empty());
    assert!(entry_edits("", parse).is_empty());
}

/// Host-Kontext, offene Gesten und Parameter eines Tests.
fn rig() -> (nice_plug::context::gui::GuiContext, Arc<RecordingHost>, Arc<ErgrParams>, Arc<OpenGestures>) {
    let (ctx, host) = RecordingHost::context();
    (ctx, host, Arc::new(ErgrParams::default()), Arc::new(OpenGestures::default()))
}

fn apply_to_material(ctx: &nice_plug::context::gui::GuiContext, p: &ErgrParams, open: &OpenGestures, edits: &[Edit]) {
    let setter = ctx.param_setter();
    apply(&UiHost { setter: &setter, open }, &p.material, edits);
}

#[test]
fn closing_the_window_ends_every_open_gesture() {
    let (ctx, host, p, open) = rig();
    apply_to_material(&ctx, &p, &open, &[Edit::Begin, Edit::Set(0.7)]);
    drop(CloseGuard::new(ctx.clone(), p.clone(), open.clone()));
    let m = p.material.as_ptr();
    assert_eq!(host.calls(), vec![Call::Begin(m), Call::Set(m, 0.7), Call::End(m)]);
    assert!((p.material.value() - 0.7).abs() < 1e-6, "der gesetzte Wert bleibt");
}

#[test]
fn a_finished_gesture_is_not_ended_twice() {
    let (ctx, host, p, open) = rig();
    apply_to_material(&ctx, &p, &open, &[Edit::Begin, Edit::Set(0.7), Edit::End]);
    drop(CloseGuard::new(ctx.clone(), p.clone(), open.clone()));
    assert_eq!(host.calls().len(), 3, "{:?}", host.calls());
}

#[test]
fn dropping_the_egui_context_drops_the_guard() {
    let (ctx, host, p, open) = rig();
    let egui_ctx = egui::Context::default();
    install_close_guard(&egui_ctx, CloseGuard::new(ctx.clone(), p.clone(), open.clone()));
    apply_to_material(&ctx, &p, &open, &[Edit::Begin, Edit::Set(0.7)]);
    assert_eq!(host.calls().len(), 2, "solange das Fenster lebt, bleibt die Geste offen");
    drop(egui_ctx);
    assert_eq!(host.calls().last(), Some(&Call::End(p.material.as_ptr())));
}

#[test]
fn a_lost_release_or_a_vanished_knob_ends_the_gesture_next_frame() {
    let m = |p: &ErgrParams| p.material.as_ptr();
    // (a) Die Maustaste wurde außerhalb losgelassen: kein Zeiger mehr gedrückt.
    let (ctx, host, p, open) = rig();
    apply_to_material(&ctx, &p, &open, &[Edit::Begin, Edit::Set(0.7)]);
    open.begin_frame();
    open.touch(m(&p));
    end_stale(&open, &p, &ctx.param_setter(), false);
    assert_eq!(host.calls().last(), Some(&Call::End(m(&p))));
    assert!(!open.is_open(m(&p)));
    // (b) Der Zeiger ist gedrückt, aber der Regler wurde in diesem Bild nicht gezeichnet.
    let (ctx, host, p, open) = rig();
    apply_to_material(&ctx, &p, &open, &[Edit::Begin, Edit::Set(0.7)]);
    open.begin_frame();
    end_stale(&open, &p, &ctx.param_setter(), true);
    assert_eq!(host.calls().last(), Some(&Call::End(m(&p))));
    // (c) Zeiger gedrückt und Regler gezeichnet: die Geste bleibt offen.
    let (ctx, host, p, open) = rig();
    apply_to_material(&ctx, &p, &open, &[Edit::Begin, Edit::Set(0.7)]);
    open.begin_frame();
    open.touch(m(&p));
    end_stale(&open, &p, &ctx.param_setter(), true);
    assert_eq!(host.calls().len(), 2, "{:?}", host.calls());
    assert!(open.is_open(m(&p)));
}

#[test]
fn the_parameter_list_is_complete() {
    let p = ErgrParams::default();
    let listed: Vec<_> = all_params(&p).iter().map(|r| r.as_ptr()).collect();
    let map: Vec<_> = p.param_map().into_iter().map(|(_, ptr, _)| ptr).collect();
    assert_eq!(listed.len(), map.len(), "die Liste muss alle Parameter enthalten");
    for ptr in &listed {
        assert!(map.contains(ptr), "{ptr:?} steht nicht in param_map()");
    }
}
