//! Das Zeichnen des Oszilloskops läuft ohne Host durch (kein Bild, aber auch kein Panic bei leerem Ring, Stille,
//! Sinus, höchster Samplerate und festgehaltenem Bild). Ob es gut aussieht, zeigt erst Live (docs/design.md, 23.6).
use ergr_plugin::params::ErgrParams;
use ergr_plugin::scope::ScopeRing;
use ergr_plugin::scope_view::ScopeView;
use ergr_plugin::ui::layout::{rect, Region};
use std::sync::Arc;

fn frame(ctx: &egui::Context, view: &mut ScopeView, params: &ErgrParams) -> usize {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 840.0))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| view.show(ui, rect(Region::Monitor), params));
    out.textures_delta.clear(); // egui verlangt, dass die Schriftdaten abgeholt oder bewusst verworfen werden
    out.shapes.len()
}

fn fill(ring: &ScopeRing, rate: f32, samples: impl Iterator<Item = f32>) {
    ring.set_rate(rate);
    let all: Vec<f32> = samples.collect();
    for chunk in all.chunks(512) {
        ring.push(5, chunk);
    }
}

#[test]
fn every_view_draws_without_panicking_for_every_kind_of_signal() {
    let params = ErgrParams::default();
    let ctx = egui::Context::default();
    let sine = |rate: f32| (0..40_000).map(move |i| 0.5 * (2.0 * std::f32::consts::PI * 1_000.0 * i as f32 / rate).sin());
    for (name, rate, signal) in [
        ("leer", 48_000.0, None),
        ("Stille", 48_000.0, Some(vec![0.0f32; 40_000])),
        ("Sinus 48 kHz", 48_000.0, Some(sine(48_000.0).collect())),
        ("Sinus 384 kHz", 384_000.0, Some(sine(384_000.0).collect())),
        ("Gleichanteil", 44_100.0, Some(vec![0.7f32; 40_000])),
        ("Übersteuerung", 48_000.0, Some(sine(48_000.0).map(|v| v * 40.0).collect())),
    ] {
        let ring = Arc::new(ScopeRing::new());
        if let Some(s) = signal {
            fill(&ring, rate, s.into_iter());
        }
        let mut view = ScopeView::new(ring);
        for spectrum in [false, true] {
            for div in [0usize, 2, 5] {
                for hold in [false, true] {
                    view.set_view(spectrum, div, hold);
                    let shapes = frame(&ctx, &mut view, &params);
                    assert!(shapes > 0, "{name}: nichts gezeichnet (Spektrum {spectrum}, Teilung {div}, Halten {hold})");
                }
            }
        }
    }
}

#[test]
fn a_filled_ring_draws_more_than_an_empty_one() {
    let params = ErgrParams::default();
    let ctx = egui::Context::default();
    let empty = Arc::new(ScopeRing::new());
    let full = Arc::new(ScopeRing::new());
    fill(&full, 48_000.0, (0..40_000).map(|i| 0.5 * (i as f32 * 0.13).sin()));
    let (mut a, mut b) = (ScopeView::new(empty), ScopeView::new(full));
    for spectrum in [false, true] {
        a.set_view(spectrum, 2, false);
        b.set_view(spectrum, 2, false);
        // Ein Bild einlaufen lassen (egui legt beim ersten Bild Schriften an).
        frame(&ctx, &mut a, &params);
        let (empty_shapes, full_shapes) = (frame(&ctx, &mut a, &params), frame(&ctx, &mut b, &params));
        assert!(full_shapes > empty_shapes, "Spektrum {spectrum}: {full_shapes} gegen {empty_shapes}");
    }
}

// --- Aufgabe 8: der Monitor als flacher Streifen ---

mod common;

use common::rig::*;
use egui::{pos2, vec2, Event, Modifiers};
use ergr_dsp_core::patch::Probe;
use std::sync::atomic::Ordering;

#[test]
fn the_monitor_draws_flat_and_wide_in_its_region() {
    let region = rect(Region::Monitor);
    assert!(region.width() > 5.0 * region.height(), "breit und flach: {:?}", region.size());
    let params = ErgrParams::default();
    let sine = |i: usize| 0.5 * (i as f32 * 0.13).sin();
    for (name, samples) in [("leer", None), ("Stille", Some(vec![0.0f32; 40_000])), ("Sinus", Some((0..40_000).map(sine).collect()))] {
        let ring = Arc::new(ScopeRing::new());
        if let Some(s) = samples {
            fill(&ring, 48_000.0, s.into_iter());
        }
        let mut view = ScopeView::new(ring);
        for spectrum in [false, true] {
            view.set_view(spectrum, 2, false);
            let ctx = egui::Context::default();
            for _ in 0..2 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 840.0))), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| view.show(ui, region, &params));
                out.textures_delta.clear();
                for shape in &out.shapes {
                    let bounds = shape.shape.visual_bounding_rect();
                    assert!(region.expand(3.0).contains_rect(bounds), "{name}, Spektrum {spectrum}: Form {bounds:?} außerhalb von {region:?}");
                }
            }
        }
    }
}

fn monitor_frame(rig: &mut Rig, view: &mut ScopeView, events: Vec<Event>) -> Frame {
    rig.frame(events, |ui, _, p| view.show(ui, rect(Region::Monitor), p))
}

fn click_monitor(rig: &mut Rig, view: &mut ScopeView, at: egui::Pos2) -> Frame {
    monitor_frame(rig, view, vec![]);
    monitor_frame(rig, view, vec![Event::PointerMoved(at), press(at, true, Modifiers::NONE)]);
    monitor_frame(rig, view, vec![press(at, false, Modifiers::NONE)])
}

#[test]
fn the_keys_choose_probe_mode_and_hold_and_the_trigger_has_a_field() {
    let mut rig = Rig::new();
    let mut view = ScopeView::new(Arc::new(ScopeRing::new()));
    assert_eq!(Probe::from_index(rig.params.probe.load(Ordering::Relaxed)), Probe::Out);
    // Messpunktwahl: die Tasten EXC bis OUT sitzen bei 552 + 49 · i, 633, 43 × 24 (index.html).
    for (i, probe) in Probe::ALL.into_iter().enumerate() {
        click_monitor(&mut rig, &mut view, pos2(552.0 + 49.0 * i as f32 + 21.0, 645.0));
        assert_eq!(Probe::from_index(rig.params.probe.load(Ordering::Relaxed)), probe, "Taste {i}");
    }
    // Halten steht in Worten da (nicht nur als gedrückte Taste).
    let frame = monitor_frame(&mut rig, &mut view, vec![]);
    assert!(!frame.texts.iter().any(|(t, _)| t.starts_with("GEHALTEN")));
    let frame = click_monitor(&mut rig, &mut view, pos2(1057.0 + 35.0, 645.0));
    assert!(frame.texts.iter().any(|(t, _)| t.starts_with("GEHALTEN")), "{:?}", frame.texts);
    // Spektrum: die Pegelachse trägt „dBFS“.
    let frame = click_monitor(&mut rig, &mut view, pos2(962.0 + 44.0, 645.0));
    assert!(frame.texts.iter().any(|(t, _)| t == "dBFS"), "{:?}", frame.texts);
    // Zeit: Teilung, Bereich und TRIG erscheinen; TRIG öffnet das Feld mit Zahl und Schieberegler.
    click_monitor(&mut rig, &mut view, pos2(898.0 + 28.0, 645.0));
    let frame = monitor_frame(&mut rig, &mut view, vec![]);
    for needle in ["2 ms/div", "±1", "TRIG"] {
        assert!(frame.texts.iter().any(|(t, _)| t.contains(needle)), "{needle}: {:?}", frame.texts);
    }
    click_monitor(&mut rig, &mut view, pos2(1309.0 + 24.0, 645.0));
    let frame = monitor_frame(&mut rig, &mut view, vec![]);
    assert!(frame.texts.iter().any(|(t, _)| t == "Triggerpegel"), "{:?}", frame.texts);
    assert!(frame.texts.iter().any(|(t, _)| t == "0.00"), "der Triggerwert als Zahl: {:?}", frame.texts);
}
