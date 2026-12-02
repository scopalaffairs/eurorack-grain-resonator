//! Vorschau der Oberfläche ohne Host. Nur von Hand, mit Grafikadapter:
//! `ERGR_PREVIEW_DIR=<Ordner> cargo test -p ergr_plugin --test preview -- --ignored`
mod common;

use common::host::RecordingHost;
use ergr_plugin::params::ErgrParams;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
#[ignore = "braucht einen Grafikadapter und ERGR_PREVIEW_DIR"]
fn preview_renders_the_current_editor_to_a_png() {
    let dir = PathBuf::from(std::env::var("ERGR_PREVIEW_DIR").expect("ERGR_PREVIEW_DIR setzen"));
    let params = Arc::new(ErgrParams::default());
    let mut editor = common::editor::test_editor(params);
    let (ctx, _host) = RecordingHost::context();
    editor.attach(ctx);
    let path = dir.join("current.png");
    common::preview::render_png(egui::vec2(1400.0, 840.0), 1.0, &path, |ui| editor.show(ui));
    let bytes = std::fs::metadata(&path).unwrap().len();
    assert!(bytes > 10_000, "das Bild ist verdächtig klein: {bytes} Bytes");
}

/// Komponentenseite: alle Reglergrößen, zweiseitig, abgeschaltet, Fader, Tasten und Lampen auf einer Platte.
#[test]
#[ignore = "braucht einen Grafikadapter und ERGR_PREVIEW_DIR"]
fn preview_renders_the_component_sheet() {
    use egui::{pos2, vec2, Rect};
    use ergr_plugin::ui::gestures::{OpenGestures, UiHost};
    use ergr_plugin::ui::palette::{plate_gradient, HOUSING};
    use ergr_plugin::ui::widgets::*;

    let dir = PathBuf::from(std::env::var("ERGR_PREVIEW_DIR").expect("ERGR_PREVIEW_DIR setzen"));
    let params = ErgrParams::default();
    let (gui, _host) = RecordingHost::context();
    let open = OpenGestures::default();
    let path = dir.join("components.png");
    common::preview::render_png(vec2(900.0, 420.0), 1.0, &path, |ui| {
        let setter = gui.param_setter();
        let host = UiHost { setter: &setter, open: &open };
        let painter = ui.painter().clone();
        painter.rect_filled(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 420.0)), 0.0, HOUSING);
        painter.add(plate_gradient(Rect::from_min_size(pos2(10.0, 10.0), vec2(880.0, 400.0))));
        let mut x = 20.0;
        let mut cell = |size: KnobSize| {
            let rect = Rect::from_min_size(pos2(x, 20.0), knob_cell(size));
            x += rect.width() + 8.0;
            rect
        };
        knob(ui, cell(KnobSize::Small), "Time", KnobSize::Small, &params.memory_time, &host, true);
        knob(ui, cell(KnobSize::Normal), "Impulse", KnobSize::Normal, &params.impulse, &host, true);
        knob(ui, cell(KnobSize::Normal), "Tune", KnobSize::Normal, &params.tune, &host, true);
        knob(ui, cell(KnobSize::Normal), "Noise Decay", KnobSize::Normal, &params.noise_decay, &host, false);
        knob(ui, cell(KnobSize::Large), "Material", KnobSize::Large, &params.material, &host, true);
        knob(ui, cell(KnobSize::Memory), "Amount", KnobSize::Memory, &params.memory, &host, true);
        fader(ui, Rect::from_min_size(pos2(760.0, 10.0), fader_size()), &params.level, &host);
        for (i, (label, pressed)) in [("SPEICHERN", true), ("PATCHBAY", false), ("FREEZE", false), ("EINGEFROREN", true)].into_iter().enumerate() {
            key(ui, Rect::from_min_size(pos2(20.0 + 130.0 * i as f32, 250.0), vec2(120.0, 30.0)), label, pressed);
        }
        let painter = ui.painter();
        lamp(painter, pos2(40.0, 320.0), true);
        lamp(painter, pos2(70.0, 320.0), false);
    });
    assert!(std::fs::metadata(&path).unwrap().len() > 10_000);
}

/// Die sechs Platten auf dem Gehäuse, 1400 × 840, zum Vergleich mit `instrument.png`.
#[test]
#[ignore = "braucht einen Grafikadapter und ERGR_PREVIEW_DIR"]
fn preview_renders_the_six_plates() {
    use egui::{pos2, vec2, Rect};
    use ergr_dsp_core::patch::Patch;
    use ergr_plugin::core::ClearFlag;
    use ergr_plugin::samples::all_choices;
    use ergr_plugin::ui::gestures::{OpenGestures, UiHost};
    use ergr_plugin::ui::modules::*;
    use ergr_plugin::ui::palette::HOUSING;

    let dir = PathBuf::from(std::env::var("ERGR_PREVIEW_DIR").expect("ERGR_PREVIEW_DIR setzen"));
    let params = ErgrParams::default();
    let (gui, _host) = RecordingHost::context();
    let open = OpenGestures::default();
    let choices = all_choices(None);
    let source = SourceView { choices: &choices, current: "synth:noise".into(), status: String::new() };
    let clear = ClearFlag::default();
    for (name, zoom) in [("plates.png", 1.0), ("plates-compact.png", 0.9)] {
        common::preview::render_png(vec2(1400.0, 840.0), zoom, &dir.join(name), |ui| {
            let setter = gui.param_setter();
            let host = UiHost { setter: &setter, open: &open };
            ui.painter().rect_filled(Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 840.0)), 0.0, HOUSING);
            let patch = Patch::DEFAULT;
            exciter(ui, &params, &host, patch);
            oscillator(ui, &params, &host, patch);
            grains(ui, &params, &host, patch, &source);
            memory(ui, &params, &host, patch, &clear);
            resonator(ui, &params, &host, patch);
            out(ui, &params, &host);
        });
    }
}

/// Patchbay-Ansicht mit kleiner Matrix, zum Vergleich mit `patchbay.png`.
#[test]
#[ignore = "braucht einen Grafikadapter und ERGR_PREVIEW_DIR"]
fn preview_renders_the_patchbay_view() {
    use egui::{pos2, vec2, Rect};
    use ergr_dsp_core::patch::Patch;
    use ergr_plugin::ui::palette::HOUSING;
    use ergr_plugin::ui::patchbay::PatchbayState;
    use ergr_plugin::ui::routing::{patchbay_view, signal_matrix};
    use std::sync::atomic::AtomicU32;

    let dir = PathBuf::from(std::env::var("ERGR_PREVIEW_DIR").expect("ERGR_PREVIEW_DIR setzen"));
    let patch = AtomicU32::new(Patch::DEFAULT.bits());
    let mut state = PatchbayState::default();
    common::preview::render_png(vec2(1400.0, 840.0), 1.0, &dir.join("patchbay-view.png"), |ui| {
        ui.painter().rect_filled(Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 840.0)), 0.0, HOUSING);
        patchbay_view(ui, &patch, &mut state, [true, false, true, true, true]);
        signal_matrix(ui, &patch, [true, false, true, true, true]);
    });
}

/// Der Monitor mit einem Sinus, Zeit und Spektrum, zum Vergleich mit `instrument.png`.
#[test]
#[ignore = "braucht einen Grafikadapter und ERGR_PREVIEW_DIR"]
fn preview_renders_the_monitor() {
    use egui::{pos2, vec2, Rect};
    use ergr_plugin::scope::ScopeRing;
    use ergr_plugin::scope_view::ScopeView;
    use ergr_plugin::ui::layout::{rect, Region};
    use ergr_plugin::ui::palette::HOUSING;

    let dir = PathBuf::from(std::env::var("ERGR_PREVIEW_DIR").expect("ERGR_PREVIEW_DIR setzen"));
    let params = ErgrParams::default();
    let ring = Arc::new(ScopeRing::new());
    ring.set_rate(48_000.0);
    let samples: Vec<f32> = (0..40_000)
        .map(|i| 0.5 * (std::f32::consts::TAU * 440.0 * i as f32 / 48_000.0).sin() + 0.2 * (std::f32::consts::TAU * 1320.0 * i as f32 / 48_000.0).sin())
        .collect();
    for chunk in samples.chunks(512) {
        ring.push(5, chunk);
    }
    for (name, spectrum) in [("monitor-time.png", false), ("monitor-spectrum.png", true)] {
        let mut view = ScopeView::new(ring.clone());
        view.set_view(spectrum, 2, false);
        common::preview::render_png(vec2(1400.0, 840.0), 1.0, &dir.join(name), |ui| {
            ui.painter().rect_filled(Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 840.0)), 0.0, HOUSING);
            view.show(ui, rect(Region::Monitor), &params);
        });
    }
}

/// Der ganze Editor mit dem Preset „Memory Drone“, Instrument und Patchbay, 100 und 90 Prozent
/// (Vergleich mit `instrument.png`, `patchbay.png`, `compact.png`).
#[test]
#[ignore = "braucht einen Grafikadapter und ERGR_PREVIEW_DIR"]
fn preview_renders_the_whole_editor() {
    use ergr_plugin::presets::{sound, FACTORY};
    use ergr_plugin::ui::header::View;

    let dir = PathBuf::from(std::env::var("ERGR_PREVIEW_DIR").expect("ERGR_PREVIEW_DIR setzen"));
    let params = Arc::new(ErgrParams::default());
    let mut editor = common::editor::test_editor(params);
    let (ctx, _host) = RecordingHost::context();
    editor.attach(ctx.clone());
    let preset = FACTORY.iter().find(|p| p.name == "Memory Drone").expect("Werkspreset");
    editor.apply_sound(&ctx.param_setter(), &sound(preset).unwrap());
    for (view, label) in [(View::Instrument, "instrument"), (View::Patchbay, "patchbay")] {
        editor.set_view(view);
        for (zoom, suffix) in [(1.0, ""), (0.9, "-compact")] {
            let path = dir.join(format!("editor-{label}{suffix}.png"));
            common::preview::render_png(egui::vec2(1400.0, 840.0), zoom, &path, |ui| editor.show(ui));
        }
    }
}
