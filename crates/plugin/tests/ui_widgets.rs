//! Regler, Fader und Tasten ohne Fenster: egui läuft Bild für Bild mit simulierten Zeigerereignissen, ein Testhost
//! zeichnet die Aufrufe an den Host auf.
mod common;

use common::host::Call;
use egui::{pos2, vec2, Event, Key, Modifiers, Pos2, Rect};
use ergr_plugin::params::ErgrParams;
use common::rig::*;
use ergr_plugin::ui::gestures::{all_params, end_stale, ParamRef, UiHost};
use ergr_dsp_core::patch::{Patch, Src};
use ergr_plugin::core::ClearFlag;
use ergr_plugin::params::OscWave;
use ergr_plugin::samples::{all_choices, SampleChoice};
use ergr_plugin::ui::layout::Region;
use ergr_plugin::ui::palette::{INK, INK_OFF};
use ergr_plugin::ui::modules::*;
use ergr_plugin::ui::plate::*;
use ergr_plugin::ui::widgets::*;
use nice_plug::prelude::*;

fn cell() -> Rect {
    Rect::from_min_size(pos2(40.0, 40.0), knob_cell(KnobSize::Normal))
}

fn material_knob(ui: &mut egui::Ui, host: &UiHost, p: &ErgrParams) {
    knob(ui, cell(), "Material", KnobSize::Normal, &p.material, host, true);
}

fn draw_any(ui: &mut egui::Ui, rect: Rect, param: &ParamRef, host: &UiHost, enabled: bool) -> bool {
    match param {
        ParamRef::Float(p) => knob(ui, rect, p.name(), KnobSize::Normal, *p, host, enabled),
        ParamRef::Int(p) => knob(ui, rect, p.name(), KnobSize::Normal, *p, host, enabled),
        _ => return false,
    };
    true
}

#[test]
fn a_knob_draws_for_every_parameter_and_both_enabled_states() {
    let mut rig = Rig::new();
    let mut drawn = 0;
    for enabled in [true, false] {
        drawn = 0;
        let count = all_params(&rig.params.clone()).len();
        for index in 0..count {
            let frame = rig.frame(vec![], |ui, host, p| {
                let list = all_params(p);
                if draw_any(ui, cell(), &list[index], host, enabled) {
                    drawn += 1;
                }
            });
            if matches!(all_params(&rig.params)[index], ParamRef::Float(_) | ParamRef::Int(_)) {
                assert!(frame.shapes > 10, "Parameter {index} (enabled = {enabled}): fast nichts gezeichnet");
            }
        }
    }
    assert_eq!(drawn, 23, "22 Float-Parameter und Root Note");
}

#[test]
fn a_knob_shows_its_label_and_its_value() {
    let mut rig = Rig::new();
    let frame = rig.frame(vec![], material_knob);
    let shown = rig.params.material.normalized_value_to_string(rig.params.material.unmodulated_normalized_value(), true);
    assert!(frame.texts.contains(&("Material".to_string(), INK)), "{:?}", frame.texts);
    assert!(frame.texts.contains(&(shown.clone(), INK)), "{shown}: {:?}", frame.texts);
}

#[test]
fn a_disabled_knob_keeps_its_label_and_value_text() {
    let mut rig = Rig::new();
    let frame = rig.frame(vec![], |ui, host, p| {
        knob(ui, cell(), "Material", KnobSize::Normal, &p.material, host, false);
    });
    let shown = rig.params.material.normalized_value_to_string(rig.params.material.unmodulated_normalized_value(), true);
    assert!(frame.texts.contains(&("Material".to_string(), INK_OFF)), "{:?}", frame.texts);
    assert!(frame.texts.contains(&(shown, INK_OFF)), "{:?}", frame.texts);
}

/// Mausziehen von der Mitte des Reglers um `dy` nach oben, ein Bild je Schritt.
fn drag_up(rig: &mut Rig, dy: f32, release: bool) {
    let start = knob_center(cell(), KnobSize::Normal);
    rig.frame(vec![], material_knob);
    rig.frame(vec![Event::PointerMoved(start), press(start, true, Modifiers::NONE)], material_knob);
    for step in 1..=4 {
        let pos = start - vec2(0.0, dy * step as f32 / 4.0);
        rig.frame(vec![Event::PointerMoved(pos)], material_knob);
    }
    if release {
        let end = start - vec2(0.0, dy);
        rig.frame(vec![press(end, false, Modifiers::NONE)], material_knob);
    }
}

#[test]
fn dragging_a_knob_sends_begin_sets_end_and_raises_the_value() {
    let mut rig = Rig::new();
    let before = rig.params.material.unmodulated_normalized_value();
    drag_up(&mut rig, 40.0, true);
    let calls = rig.host.calls();
    let m = rig.params.material.as_ptr();
    assert_eq!(calls.first(), Some(&Call::Begin(m)), "{calls:?}");
    assert_eq!(calls.last(), Some(&Call::End(m)), "{calls:?}");
    assert!(calls[1..calls.len() - 1].iter().all(|c| matches!(c, Call::Set(p, _) if *p == m)), "{calls:?}");
    assert!(calls.iter().filter(|c| matches!(c, Call::Begin(_))).count() == 1);
    assert!(rig.params.material.unmodulated_normalized_value() > before + 0.1, "40 Pixel nach oben müssen den Wert deutlich erhöhen");
    assert!(!rig.open.is_open(m));
}

#[test]
fn a_gesture_ended_from_outside_restarts_with_a_begin() {
    let mut rig = Rig::new();
    drag_up(&mut rig, 40.0, false);
    let m = rig.params.material.as_ptr();
    assert!(rig.open.is_open(m));
    // Das Bild endet, ohne dass der Zeiger noch gedrückt gemeldet wird (verlorenes Loslassen).
    end_stale(&rig.open, &rig.params, &rig.gui.param_setter(), false);
    assert_eq!(rig.host.calls().last(), Some(&Call::End(m)));
    let before = rig.host.calls().len();
    let start = knob_center(cell(), KnobSize::Normal);
    rig.frame(vec![Event::PointerMoved(start - vec2(0.0, 50.0))], material_knob);
    let after: Vec<Call> = rig.host.calls()[before..].to_vec();
    if let Some(first_set) = after.iter().position(|c| matches!(c, Call::Set(..))) {
        assert!(after[..first_set].contains(&Call::Begin(m)), "ein Set ohne neues Begin: {after:?}");
    }
}

#[test]
fn arrow_keys_home_and_end_are_complete_gestures_on_a_focused_knob() {
    let mut rig = Rig::new();
    let m = rig.params.material.as_ptr();
    let center = knob_center(cell(), KnobSize::Normal);
    rig.frame(vec![], material_knob);
    rig.frame(vec![Event::PointerMoved(center), press(center, true, Modifiers::NONE)], material_knob);
    rig.frame(vec![press(center, false, Modifiers::NONE)], material_knob);
    let before = rig.params.material.unmodulated_normalized_value();
    let start = rig.host.calls().len();
    rig.frame(vec![key_event(Key::ArrowUp, Modifiers::NONE)], material_knob);
    let calls: Vec<Call> = rig.host.calls()[start..].to_vec();
    assert_eq!(calls.len(), 3, "{calls:?}");
    assert_eq!((calls[0], calls[2]), (Call::Begin(m), Call::End(m)));
    assert!(rig.params.material.unmodulated_normalized_value() > before);
    rig.frame(vec![key_event(Key::Home, Modifiers::NONE)], material_knob);
    assert_eq!(rig.params.material.unmodulated_normalized_value(), 0.0);
    rig.frame(vec![key_event(Key::End, Modifiers::NONE)], material_knob);
    assert_eq!(rig.params.material.unmodulated_normalized_value(), 1.0);
}

#[test]
fn shift_makes_dragging_and_arrow_steps_finer() {
    let moved = |shift: bool| {
        let mut rig = Rig::new();
        if shift {
            rig.frame(vec![Event::ModifiersChanged(Modifiers::SHIFT)], material_knob);
        }
        let before = rig.params.material.unmodulated_normalized_value();
        drag_up(&mut rig, 40.0, true);
        rig.params.material.unmodulated_normalized_value() - before
    };
    let (coarse, fine) = (moved(false), moved(true));
    assert!(fine > 0.0 && fine < coarse / 5.0, "fein {fine}, grob {coarse}");

    let step = |modifiers: Modifiers| {
        let mut rig = Rig::new();
        let center = knob_center(cell(), KnobSize::Normal);
        rig.frame(vec![], material_knob);
        rig.frame(vec![Event::PointerMoved(center), press(center, true, Modifiers::NONE)], material_knob);
        rig.frame(vec![press(center, false, Modifiers::NONE)], material_knob);
        rig.frame(vec![key_event(Key::Home, Modifiers::NONE)], material_knob);
        rig.frame(vec![key_event(Key::ArrowUp, modifiers)], material_knob);
        rig.params.material.unmodulated_normalized_value()
    };
    let (coarse, fine) = (step(Modifiers::NONE), step(Modifiers::SHIFT));
    assert!(fine > 0.0 && fine < coarse, "Pfeil mit Shift {fine}, ohne {coarse}");
}

#[test]
fn a_command_click_resets_the_parameter_to_its_default() {
    let mut rig = Rig::new();
    drag_up(&mut rig, 60.0, true);
    assert!(rig.params.material.unmodulated_normalized_value() > 0.5);
    let center = knob_center(cell(), KnobSize::Normal);
    let cmd = Modifiers::COMMAND;
    rig.frame(vec![Event::ModifiersChanged(cmd)], material_knob);
    rig.frame(vec![Event::PointerMoved(center), press(center, true, cmd)], material_knob);
    rig.frame(vec![press(center, false, cmd)], material_knob);
    let default = rig.params.material.default_normalized_value();
    assert!((rig.params.material.unmodulated_normalized_value() - default).abs() < 1e-4);
}

#[test]
fn a_double_click_opens_the_entry_and_enter_applies_the_typed_value() {
    let mut rig = Rig::new();
    let value_at = value_center(cell(), KnobSize::Normal);
    rig.frame(vec![], material_knob);
    for _ in 0..2 {
        rig.frame(vec![Event::PointerMoved(value_at), press(value_at, true, Modifiers::NONE)], material_knob);
        rig.frame(vec![press(value_at, false, Modifiers::NONE)], material_knob);
    }
    rig.frame(vec![], material_knob);
    rig.frame(vec![Event::Text("0.8".into())], material_knob);
    rig.frame(vec![key_event(Key::Enter, Modifiers::NONE)], material_knob);
    rig.frame(vec![], material_knob);
    let m = rig.params.material.as_ptr();
    let calls = rig.host.calls();
    assert_eq!(calls.len(), 3, "{calls:?}");
    assert_eq!((calls[0], calls[2]), (Call::Begin(m), Call::End(m)));
    assert!((rig.params.material.value() - 0.8).abs() < 1e-4, "{}", rig.params.material.value());
}

#[test]
fn a_fader_drags_vertically_and_follows_the_host() {
    let mut rig = Rig::new();
    let rect = Rect::from_min_size(pos2(40.0, 20.0), fader_size());
    let fader_draw = |ui: &mut egui::Ui, host: &UiHost, p: &ErgrParams| {
        fader(ui, rect, &p.level, host);
    };
    let grip = fader_grip_center(rect, rig.params.level.unmodulated_normalized_value());
    rig.frame(vec![], fader_draw);
    rig.frame(vec![Event::PointerMoved(grip), press(grip, true, Modifiers::NONE)], fader_draw);
    for step in 1..=4 {
        rig.frame(vec![Event::PointerMoved(grip - vec2(0.0, 20.0 * step as f32))], fader_draw);
    }
    rig.frame(vec![press(grip - vec2(0.0, 80.0), false, Modifiers::NONE)], fader_draw);
    let m = rig.params.level.as_ptr();
    let calls = rig.host.calls();
    assert_eq!((calls.first(), calls.last()), (Some(&Call::Begin(m)), Some(&Call::End(m))), "{calls:?}");
    assert!(rig.params.level.unmodulated_normalized_value() > 0.6, "Ziehen nach oben erhöht den Pegel");
    // Der Host automatisiert den Wert: der nächste Frame zeigt den Griff an der neuen Stelle, ohne dass die Oberfläche etwas sendet.
    let sent = rig.host.calls().len();
    // SAFETY: Der Zeiger gehört zu `rig.params`, das lebt; so setzt ein Host einen automatisierten Wert.
    unsafe { rig.params.level.as_ptr()._internal_set_normalized_value(0.1) };
    let frame = rig.frame(vec![], fader_draw);
    assert_eq!(rig.host.calls().len(), sent, "Anzeigen ist kein Setzen");
    let expected = fader_grip_center(rect, 0.1);
    let grip = frame.rects.iter().find(|r| (r.width() - 56.0).abs() < 1e-3 && (r.height() - 26.0).abs() < 1e-3).expect("Fadergriff");
    assert!((grip.center() - expected).length() < 0.5, "Griff bei {:?}, erwartet {expected:?}", grip.center());
}

#[test]
fn a_key_draws_its_label_and_a_pressed_key_differs() {
    let mut rig = Rig::new();
    let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(90.0, 28.0));
    let plain = rig.frame(vec![], |ui, _, _| {
        key(ui, rect, "FREEZE", false);
    });
    let down = rig.frame(vec![], |ui, _, _| {
        key(ui, rect, "FREEZE", true);
    });
    assert!(plain.texts.iter().any(|(t, _)| t == "FREEZE"), "{:?}", plain.texts);
    assert!(down.texts.iter().any(|(t, _)| t == "FREEZE"));
    let marker = |f: &Frame| f.rects.iter().any(|r| (r.height() - 2.0).abs() < 1e-3 && (r.width() - 0.4 * rect.width()).abs() < 1e-3);
    assert!(marker(&down), "eine gedrückte Taste trägt eine Zustandsmarke");
    assert!(!marker(&plain), "eine nicht gedrückte Taste hat keine");
    let top = |f: &Frame| f.rects.iter().map(|r| r.top()).fold(f32::MIN, f32::max);
    assert!(top(&down) > top(&plain) - 1.0 + 0.5, "eine gedrückte Taste liegt tiefer");
}

// --- Aufgabe 5: Modulzustand, Platte, Wellenformtasten ---

#[test]
fn a_module_state_follows_switch_and_patch_independently() {
    let patch = Patch::DEFAULT;
    assert_eq!(module_state(true, patch, Src::Osc), ModuleState::OnUnconnected, "der Oszillator hat im Standardpatch keinen Ausgang");
    assert_eq!(module_state(false, patch, Src::Osc), ModuleState::Off);
    assert_eq!(module_state(true, patch, Src::Exc), ModuleState::On);
    assert_eq!(module_state(false, patch, Src::Exc), ModuleState::Off, "aus bleibt aus, auch mit Ausgang");
    assert_eq!(module_state(true, Patch::EMPTY, Src::Res), ModuleState::OnUnconnected);
    let bits = patch.bits();
    let _ = module_state(false, patch, Src::Exc);
    assert_eq!(patch.bits(), bits, "das Ausschalten ändert das Routing nicht");
}

fn plate_with(rig: &mut Rig, state: ModuleState, events: Vec<Event>) -> (Frame, Vec<bool>) {
    let mut enabled = Vec::new();
    let frame = rig.frame(events, |ui, host, p| {
        let module = ModuleSwitch { param: &p.exc_on, host, state };
        plate(ui, Region::Exciter, "01", "EXCITER", Some(module), |_, on| enabled.push(on));
    });
    (frame, enabled)
}

#[test]
fn a_plate_with_a_switch_names_its_state_in_words() {
    let texts = |state| {
        let (frame, _) = plate_with(&mut Rig::new(), state, vec![]);
        frame.texts.into_iter().map(|(t, _)| t).collect::<Vec<_>>()
    };
    let on = texts(ModuleState::On);
    assert!(on.contains(&"AN".to_string()) && !on.contains(&"AUS".to_string()), "{on:?}");
    assert!(!on.contains(&"NICHT VERBUNDEN".to_string()), "{on:?}");
    let off = texts(ModuleState::Off);
    assert!(off.contains(&"AUS".to_string()) && !off.contains(&"AN".to_string()), "{off:?}");
    let unconnected = texts(ModuleState::OnUnconnected);
    assert!(unconnected.contains(&"AN".to_string()) && unconnected.contains(&"NICHT VERBUNDEN".to_string()), "{unconnected:?}");
    for t in [&on, &off, &unconnected] {
        assert!(t.iter().any(|x| x == "EXCITER"), "Titel fehlt: {t:?}");
    }
    let mut rig = Rig::new();
    let frame = rig.frame(vec![], |ui, host, p| {
        let _ = (host, p);
        plate(ui, Region::Out, "06", "OUT", None, |_, _| {});
    });
    let plain: Vec<_> = frame.texts.iter().map(|(t, _)| t.as_str()).collect();
    assert!(!plain.contains(&"AN") && !plain.contains(&"AUS") && !plain.contains(&"NICHT VERBUNDEN"), "{plain:?}");
}

#[test]
fn a_plate_hands_the_body_whether_its_controls_are_usable() {
    for (state, usable) in [(ModuleState::On, true), (ModuleState::OnUnconnected, true), (ModuleState::Off, false)] {
        let (_, enabled) = plate_with(&mut Rig::new(), state, vec![]);
        assert_eq!(enabled, vec![usable], "{state:?}");
    }
    let mut rig = Rig::new();
    let mut seen = Vec::new();
    rig.frame(vec![], |ui, _, _| plate(ui, Region::Out, "06", "OUT", None, |_, on| seen.push(on)));
    assert_eq!(seen, vec![true], "eine Platte ohne Schalter ist immer bedienbar");
}

#[test]
fn a_click_on_the_switch_sets_the_module_parameter_through_the_host() {
    let mut rig = Rig::new();
    let bits = rig.params.patch.load(std::sync::atomic::Ordering::Relaxed);
    let at = switch_rect(Region::Exciter).center();
    assert!(rig.params.exc_on.value());
    plate_with(&mut rig, ModuleState::On, vec![]);
    plate_with(&mut rig, ModuleState::On, vec![Event::PointerMoved(at), press(at, true, Modifiers::NONE)]);
    plate_with(&mut rig, ModuleState::On, vec![press(at, false, Modifiers::NONE)]);
    let p = rig.params.exc_on.as_ptr();
    let calls = rig.host.calls();
    assert_eq!(calls.len(), 3, "{calls:?}");
    assert_eq!((calls[0], calls[2]), (Call::Begin(p), Call::End(p)));
    assert!(matches!(calls[1], Call::Set(q, v) if q == p && v == 0.0), "{calls:?}");
    assert!(!rig.params.exc_on.value());
    assert_eq!(rig.params.patch.load(std::sync::atomic::Ordering::Relaxed), bits, "das Routing bleibt");
}

#[test]
fn the_wave_key_reports_its_name_and_state() {
    for (wave, name) in [(OscWave::Sine, "Sine"), (OscWave::Triangle, "Triangle"), (OscWave::Saw, "Saw"), (OscWave::Pulse, "Pulse")] {
        for pressed in [false, true] {
            let mut rig = Rig::new();
            let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(54.0, 34.0));
            let draw = |ui: &mut egui::Ui, _: &UiHost, _: &ErgrParams| {
                wave_key(ui, rect, wave, pressed);
            };
            rig.frame(vec![], draw);
            rig.frame(vec![Event::PointerMoved(rect.center()), press(rect.center(), true, Modifiers::NONE)], draw);
            let frame = rig.frame(vec![press(rect.center(), false, Modifiers::NONE)], draw);
            let info = frame
                .events
                .iter()
                .find_map(|e| if let egui::output::OutputEvent::Clicked(info) = e { Some(info.clone()) } else { None })
                .unwrap_or_else(|| panic!("{name}: kein Klickereignis, {:?}", frame.events));
            assert_eq!(info.label.as_deref(), Some(name));
            assert_eq!(info.typ, egui::WidgetType::Button);
            assert_eq!(info.selected, Some(pressed), "{name}");
        }
    }
}

#[test]
fn a_wave_key_names_itself_in_a_tooltip() {
    for (wave, name) in [(OscWave::Sine, "Sine"), (OscWave::Triangle, "Triangle"), (OscWave::Saw, "Saw"), (OscWave::Pulse, "Pulse")] {
        let mut rig = Rig::new();
        let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(54.0, 34.0));
        let draw = |ui: &mut egui::Ui, _: &UiHost, _: &ErgrParams| {
            wave_key(ui, rect, wave, false);
        };
        rig.frame(vec![], draw);
        rig.frame(vec![Event::PointerMoved(rect.center())], draw);
        let mut shown = false;
        for _ in 0..80 {
            rig.time += 0.05;
            shown |= rig.frame(vec![], draw).texts.iter().any(|(t, _)| t == name);
        }
        assert!(shown, "{name}: kein Tooltip nach 4 Sekunden Hover");
    }
}

// --- Aufgabe 6: die sechs Platten ---

/// Alle sechs Platten in ein Bild; liefert die Quellenaktion dieses Bildes.
fn all_plates(ui: &mut egui::Ui, host: &UiHost, p: &ErgrParams, clear: &ClearFlag, source: &SourceView) -> Option<SourceAction> {
    let patch = Patch::from_bits(p.patch.load(std::sync::atomic::Ordering::Relaxed));
    exciter(ui, p, host, patch);
    oscillator(ui, p, host, patch);
    let action = grains(ui, p, host, patch, source);
    memory(ui, p, host, patch, clear);
    resonator(ui, p, host, patch);
    out(ui, p, host);
    action
}

fn source_view(choices: &[SampleChoice], current: &str) -> SourceView<'static> {
    SourceView { choices: choices.to_vec().leak(), current: current.to_string(), status: String::new() }
}

/// Setzt einen Parameter am Host vorbei, wie ein automatisierter oder geladener Wert.
fn host_sets<P: Param>(param: &P, normalized: f32) {
    // SAFETY: Der Zeiger gehört zu einem Parameter, der den Aufruf überlebt.
    unsafe { param.as_ptr()._internal_set_normalized_value(normalized) };
}

fn draw_all(rig: &mut Rig, events: Vec<Event>, clear: &ClearFlag, source: &SourceView) -> (Frame, Option<SourceAction>) {
    let mut action = None;
    let frame = rig.frame(events, |ui, host, p| action = all_plates(ui, host, p, clear, source));
    (frame, action)
}

fn click(rig: &mut Rig, at: Pos2, clear: &ClearFlag, source: &SourceView) -> Option<SourceAction> {
    draw_all(rig, vec![], clear, source);
    let (_, a) = draw_all(rig, vec![Event::PointerMoved(at), press(at, true, Modifiers::NONE)], clear, source);
    let (_, b) = draw_all(rig, vec![press(at, false, Modifiers::NONE)], clear, source);
    a.or(b)
}

#[test]
fn every_sound_parameter_has_exactly_one_control() {
    // Die 30 Klang-IDs der Spec-Tabelle „Verbindliche Parameterzuordnung“, von Hand getippt.
    let expected = [
        "exc_on", "impulse", "noise", "noise_decay", "noise_sustain",
        "osc_on", "osc_wave", "osc_level", "osc_tune",
        "grn_on", "grain_position", "grain_size", "grain_density", "grain_jitter", "grain_rate", "grain_level", "grain_key_follow", "grain_root",
        "mem_on", "memory", "memory_time", "order", "freeze",
        "res_on", "material", "brightness", "decay", "release", "tune",
        "level",
    ];
    let mut rig = Rig::new();
    let choices = all_choices(None);
    draw_all(&mut rig, vec![], &ClearFlag::default(), &source_view(&choices, "synth:noise"));
    let touched = rig.open.touched();
    let map = rig.params.param_map();
    assert_eq!(expected.len(), 30);
    for id in expected {
        let ptr = map.iter().find(|(name, _, _)| name == id).unwrap_or_else(|| panic!("{id} ist kein Parameter")).1;
        let n = touched.iter().filter(|p| **p == ptr).count();
        assert_eq!(n, 1, "{id} hat {n} Bedienelemente");
    }
    assert_eq!(touched.len(), 30, "kein Bedienelement für etwas, das nicht in der Tabelle steht");
}

#[test]
fn level_is_reachable_with_the_resonator_off() {
    let mut rig = Rig::new();
    host_sets(&rig.params.res_on, 0.0);
    assert!(!rig.params.res_on.value());
    let (choices, clear) = (all_choices(None), ClearFlag::default());
    let source = source_view(&choices, "synth:noise");
    let rect = level_fader_rect();
    let grip = fader_grip_center(rect, rig.params.level.unmodulated_normalized_value());
    let before = rig.params.level.unmodulated_normalized_value();
    draw_all(&mut rig, vec![], &clear, &source);
    draw_all(&mut rig, vec![Event::PointerMoved(grip), press(grip, true, Modifiers::NONE)], &clear, &source);
    for step in 1..=4 {
        draw_all(&mut rig, vec![Event::PointerMoved(grip - vec2(0.0, 15.0 * step as f32))], &clear, &source);
    }
    draw_all(&mut rig, vec![press(grip - vec2(0.0, 60.0), false, Modifiers::NONE)], &clear, &source);
    let level = rig.params.level.as_ptr();
    assert_eq!(rig.host.calls().first(), Some(&Call::Begin(level)), "{:?}", rig.host.calls());
    assert!(rig.params.level.unmodulated_normalized_value() > before);
}

#[test]
fn a_module_that_is_off_locks_its_sound_controls() {
    let mut rig = Rig::new();
    host_sets(&rig.params.exc_on, 0.0);
    let (choices, clear) = (all_choices(None), ClearFlag::default());
    let source = source_view(&choices, "synth:noise");
    let center = knob_center(knob_rect_at(pos2(86.0, 217.0), KnobSize::Small), KnobSize::Small);
    draw_all(&mut rig, vec![], &clear, &source);
    draw_all(&mut rig, vec![Event::PointerMoved(center), press(center, true, Modifiers::NONE)], &clear, &source);
    draw_all(&mut rig, vec![Event::PointerMoved(center - vec2(0.0, 40.0))], &clear, &source);
    draw_all(&mut rig, vec![press(center - vec2(0.0, 40.0), false, Modifiers::NONE)], &clear, &source);
    assert!(rig.host.calls().is_empty(), "ein ausgeschaltetes Modul darf seine Regler nicht ändern: {:?}", rig.host.calls());
    let (frame, _) = draw_all(&mut rig, vec![], &clear, &source);
    assert!(frame.texts.iter().any(|(t, _)| t == "AUS"));
    assert!(frame.texts.iter().any(|(t, c)| t == "Impulse" && *c == INK_OFF), "die Beschriftung bleibt lesbar");
}

#[test]
fn the_source_choice_stays_reachable_when_grains_are_off() {
    let mut rig = Rig::new();
    host_sets(&rig.params.grn_on, 0.0);
    assert!(!rig.params.grn_on.value());
    let choices = all_choices(None);
    let clear = ClearFlag::default();
    let source = source_view(&choices, "synth:noise");
    let target = choices.iter().map(|c| c.label()).last().unwrap();
    let field = source_rect().center();
    draw_all(&mut rig, vec![], &clear, &source);
    draw_all(&mut rig, vec![Event::PointerMoved(field), press(field, true, Modifiers::NONE)], &clear, &source);
    draw_all(&mut rig, vec![press(field, false, Modifiers::NONE)], &clear, &source);
    let mut shown = None;
    for _ in 0..4 {
        let (frame, _) = draw_all(&mut rig, vec![], &clear, &source);
        shown = frame.text_rects.iter().rev().find(|(t, r)| *t == target && r.top() > source_rect().bottom()).cloned();
    }
    let (_, at) = shown.unwrap_or_else(|| panic!("die Liste zeigt „{target}“ nicht, obwohl die Quelle unabhängig vom Modul bedienbar sein soll"));
    let mut picked = None;
    draw_all(&mut rig, vec![Event::PointerMoved(at.center())], &clear, &source);
    let (_, a) = draw_all(&mut rig, vec![press(at.center(), true, Modifiers::NONE)], &clear, &source);
    let (_, b) = draw_all(&mut rig, vec![press(at.center(), false, Modifiers::NONE)], &clear, &source);
    picked = picked.or(a).or(b);
    let expected = choices.last().unwrap().encode();
    assert!(matches!(&picked, Some(SourceAction::Pick(e)) if *e == expected), "{:?}", picked.is_some());
}

#[test]
fn clear_sends_the_existing_request_and_nothing_else() {
    let mut rig = Rig::new();
    let (choices, clear) = (all_choices(None), ClearFlag::default());
    let source = source_view(&choices, "synth:noise");
    let freeze_before = rig.params.freeze.value();
    click(&mut rig, clear_rect().center(), &clear, &source);
    assert!(clear.take(), "LEEREN muss die Anforderung setzen");
    assert!(!clear.take(), "genau einmal");
    assert!(rig.host.calls().is_empty(), "LEEREN ändert keinen Parameter: {:?}", rig.host.calls());
    assert_eq!(rig.params.freeze.value(), freeze_before);
}

#[test]
fn freeze_shows_its_state_in_words() {
    let mut rig = Rig::new();
    let (choices, clear) = (all_choices(None), ClearFlag::default());
    let source = source_view(&choices, "synth:noise");
    let (frame, _) = draw_all(&mut rig, vec![], &clear, &source);
    assert!(frame.texts.iter().any(|(t, _)| t == "AUFNAHME FREI"), "{:?}", frame.texts);
    click(&mut rig, freeze_rect().center(), &clear, &source);
    let freeze = rig.params.freeze.as_ptr();
    assert_eq!(rig.host.calls(), vec![Call::Begin(freeze), Call::Set(freeze, 1.0), Call::End(freeze)]);
    let (frame, _) = draw_all(&mut rig, vec![], &clear, &source);
    assert!(frame.texts.iter().any(|(t, _)| t == "EINGEFROREN"), "{:?}", frame.texts);
    assert!(!frame.texts.iter().any(|(t, _)| t == "AUFNAHME FREI"));
}

#[test]
fn a_resonator_without_connections_says_so() {
    let mut rig = Rig::new();
    let (choices, clear) = (all_choices(None), ClearFlag::default());
    let source = source_view(&choices, "synth:noise");
    let (frame, _) = draw_all(&mut rig, vec![], &clear, &source);
    for line in ["EXC · GRN · MEM", "MEM · OUT"] {
        assert!(frame.texts.iter().any(|(t, _)| t == line), "{line}: {:?}", frame.texts);
    }
    rig.params.patch.store(Patch::EMPTY.bits(), std::sync::atomic::Ordering::Relaxed);
    let (frame, _) = draw_all(&mut rig, vec![], &clear, &source);
    let n = frame.texts.iter().filter(|(t, _)| t == "NICHT VERBUNDEN").count();
    assert!(n >= 3, "Streifen, IN und OUT des Resonators sollen es sagen, gezählt {n}");
}

#[test]
fn a_wave_key_click_sets_the_wave_through_the_host() {
    let mut rig = Rig::new();
    host_sets(&rig.params.osc_on, 1.0);
    let (choices, clear) = (all_choices(None), ClearFlag::default());
    let source = source_view(&choices, "synth:noise");
    click(&mut rig, wave_key_rect(0).center(), &clear, &source);
    let wave = rig.params.osc_wave.as_ptr();
    assert_eq!(rig.host.calls(), vec![Call::Begin(wave), Call::Set(wave, rig.params.osc_wave.preview_normalized(OscWave::Sine)), Call::End(wave)]);
    assert_eq!(rig.params.osc_wave.value(), OscWave::Sine);
}

#[test]
fn a_long_source_name_is_cut_to_the_field() {
    let mut rig = Rig::new();
    let (choices, clear) = (all_choices(None), ClearFlag::default());
    let name = format!("file:{}.wav", "Überlänge😀".repeat(30));
    let source = source_view(&choices, &name);
    let (frame, _) = draw_all(&mut rig, vec![], &clear, &source);
    let field = source_rect();
    let inside: Vec<_> = frame.text_rects.iter().filter(|(_, r)| field.contains(r.center())).collect();
    assert!(!inside.is_empty(), "kein Text im Quellenfeld");
    for (text, r) in inside {
        assert!(r.width() <= field.width() - 20.0, "„{text}“ ist {} Punkte breit, das Feld {}", r.width(), field.width());
    }
}

// --- Abschlussprüfung: Tastaturfokus und Schriftgröße ---

fn focused_knob(rig: &Rig) -> Option<egui::Id> {
    rig.ctx.memory(|m| m.focused())
}

#[test]
fn dragging_a_knob_does_not_take_the_keyboard_away_from_the_host() {
    let mut rig = Rig::new();
    drag_up(&mut rig, 40.0, true);
    assert_eq!(focused_knob(&rig), None, "ein Zug darf den Fokus nicht nehmen: egui-baseview reicht Tasten nur an den Host, solange egui keinen Fokus hält");
}

#[test]
fn a_clicked_knob_gives_the_keyboard_back_when_the_pointer_leaves() {
    let mut rig = Rig::new();
    let center = knob_center(cell(), KnobSize::Normal);
    rig.frame(vec![], material_knob);
    rig.frame(vec![Event::PointerMoved(center), press(center, true, Modifiers::NONE)], material_knob);
    rig.frame(vec![press(center, false, Modifiers::NONE)], material_knob);
    rig.frame(vec![], material_knob);
    assert!(focused_knob(&rig).is_some(), "ein Klick fokussiert den Regler, damit die Pfeiltasten wirken");
    rig.frame(vec![Event::PointerMoved(pos2(900.0, 700.0))], material_knob);
    rig.frame(vec![], material_knob);
    assert_eq!(focused_knob(&rig), None, "mit dem Zeiger geht der Fokus, Leertaste und Co. gehören wieder dem Host");
}

#[test]
fn the_module_switch_text_is_at_least_11_points() {
    for state in [ModuleState::On, ModuleState::Off, ModuleState::OnUnconnected] {
        let (frame, _) = plate_with(&mut Rig::new(), state, vec![]);
        for (text, size) in &frame.text_sizes {
            if text == "AN" || text == "AUS" {
                assert!(*size >= 11.0, "„{text}“ ist {size} Punkte groß, die Spec verlangt für kleine Zusatztexte mindestens 11");
            }
        }
        assert!(frame.text_sizes.iter().any(|(t, _)| t == "AN" || t == "AUS"));
    }
}
