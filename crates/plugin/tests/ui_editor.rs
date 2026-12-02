//! Der ganze Editor: alle Platten, Kopf, Monitor und Statuszeile in beiden Ansichten und bei beiden Zoomstufen,
//! mit simulierten Zeigerereignissen gegen den Testhost.
mod common;

use common::host::Call;
use common::rig::*;
use egui::{pos2, vec2, Event, Id, Key, Modifiers, Pos2, Rect, Vec2, ViewportCommand};
use ergr_plugin::editor::ErgrEditor;
use ergr_plugin::mailbox::Mailbox;
use ergr_plugin::presets::FACTORY;
use ergr_plugin::ui::header::View;
use ergr_plugin::ui::layout::{rect, Region};
use ergr_plugin::ui::widgets::{knob_center, knob_rect_at, value_center, KnobSize};
use std::sync::Arc;
use nice_plug::prelude::Param;
use std::sync::atomic::Ordering;
use std::sync::PoisonError;

const PRESET: Pos2 = pos2(471.0, 62.5);
const SIZE: Pos2 = pos2(887.5, 62.5);
const TO_PATCHBAY: Pos2 = pos2(1176.5, 56.5);
const TO_INSTRUMENT: Pos2 = pos2(1031.5, 56.5);

fn setup() -> (Rig, ErgrEditor) {
    let rig = Rig::new();
    let mut editor = common::editor::test_editor(rig.params.clone());
    editor.open_window(&rig.ctx, rig.gui.clone());
    rig.ctx.set_zoom_factor(0.9);
    (rig, editor)
}

fn frame(rig: &mut Rig, editor: &mut ErgrEditor, events: Vec<Event>) -> Frame {
    rig.frame(events, |ui, _, _| editor.show(ui))
}

fn settle(rig: &mut Rig, editor: &mut ErgrEditor) -> Frame {
    let mut last = frame(rig, editor, vec![]);
    for _ in 0..3 {
        last = frame(rig, editor, vec![]);
    }
    last
}

fn click(rig: &mut Rig, editor: &mut ErgrEditor, at: Pos2) {
    frame(rig, editor, vec![]);
    frame(rig, editor, vec![Event::PointerMoved(at), press(at, true, Modifiers::NONE)]);
    frame(rig, editor, vec![press(at, false, Modifiers::NONE)]);
}

fn find(frame: &Frame, text: &str) -> Pos2 {
    frame.text_rects.iter().rev().find(|(t, _)| t == text).unwrap_or_else(|| panic!("„{text}“ nicht sichtbar: {:?}", frame.texts)).1.center()
}

fn in_view(rig: &mut Rig, editor: &mut ErgrEditor, view: View) {
    match view {
        View::Patchbay => click(rig, editor, TO_PATCHBAY),
        View::Instrument => click(rig, editor, TO_INSTRUMENT),
    }
}

#[test]
fn the_whole_instrument_draws_at_both_zoom_levels_without_panicking() {
    for zoom in [1.0, 0.9] {
        let (mut rig, mut editor) = setup();
        rig.ctx.set_zoom_factor(zoom);
        for view in [View::Instrument, View::Patchbay, View::Instrument] {
            in_view(&mut rig, &mut editor, view);
            let drawn = settle(&mut rig, &mut editor);
            let at_least = if view == View::Instrument { 1000 } else { 300 };
            assert!(drawn.shapes > at_least, "Zoom {zoom}, {view:?}: nur {} Formen", drawn.shapes);
            assert!(drawn.texts.iter().any(|(t, _)| t == "GRAIN RESONATOR"));
        }
    }
}

#[test]
fn every_text_lies_inside_its_region_at_both_zooms() {
    for zoom in [1.0, 0.9] {
        let (mut rig, mut editor) = setup();
        rig.ctx.set_zoom_factor(zoom);
        for (view, regions) in [(View::Instrument, &Region::INSTRUMENT[..]), (View::Patchbay, &Region::PATCHBAY_VIEW[..])] {
            in_view(&mut rig, &mut editor, view);
            let drawn = settle(&mut rig, &mut editor);
            assert!(!drawn.text_rects.is_empty());
            for (text, r) in &drawn.text_rects {
                let region = regions
                    .iter()
                    .find(|region| rect(**region).contains(r.center()))
                    .unwrap_or_else(|| panic!("Zoom {zoom}, {view:?}: „{text}“ bei {r:?} liegt in keinem Bereich"));
                assert!(rect(*region).expand(1.0).contains_rect(*r), "Zoom {zoom}, {view:?}: „{text}“ {r:?} läuft aus {region:?} ({:?}) heraus", rect(*region));
            }
        }
    }
}

#[test]
fn nothing_scrolls_or_leaves_the_window() {
    let window = Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 840.0));
    let (mut rig, mut editor) = setup();
    for view in [View::Instrument, View::Patchbay] {
        in_view(&mut rig, &mut editor, view);
        let frame = settle(&mut rig, &mut editor);
        assert!(frame.rects.iter().all(|r| window.expand(1.0).contains_rect(*r)), "{view:?}: Form außerhalb von 1400 × 840");
    }
}

#[test]
fn switching_the_view_keeps_routing_and_module_state() {
    let (mut rig, mut editor) = setup();
    let before = (rig.params.values(), rig.params.probe.load(Ordering::Relaxed));
    for view in [View::Patchbay, View::Instrument, View::Patchbay, View::Instrument] {
        in_view(&mut rig, &mut editor, view);
        settle(&mut rig, &mut editor);
    }
    assert_eq!((rig.params.values(), rig.params.probe.load(Ordering::Relaxed)), before, "Ansichtwechsel ändern keinen Zustand");
    assert!(rig.host.calls().is_empty(), "und senden nichts an den Host: {:?}", rig.host.calls());
}

#[test]
fn a_preset_load_changes_nothing_but_the_values() {
    let golden = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/factory-presets.txt")).unwrap();
    for (i, preset) in FACTORY.iter().enumerate() {
        let (mut rig, mut editor) = setup();
        click(&mut rig, &mut editor, PRESET);
        let menu = settle(&mut rig, &mut editor);
        click(&mut rig, &mut editor, find(&menu, preset.name));
        settle(&mut rig, &mut editor);
        let choice = rig.params.sample_choice.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let line = format!("{} | {:?} | {choice}", preset.name, rig.params.values());
        assert_eq!(golden.lines().nth(i), Some(line.as_str()), "Preset {} über die neue Oberfläche weicht von der Basislinie ab", preset.name);
    }
}

#[test]
fn a_refused_resize_is_corrected_and_reported() {
    let (mut rig, mut editor) = setup();
    settle(&mut rig, &mut editor);
    click(&mut rig, &mut editor, SIZE);
    let menu = settle(&mut rig, &mut editor);
    click(&mut rig, &mut editor, find(&menu, "100 %"));
    frame(&mut rig, &mut editor, vec![]);
    assert_eq!(rig.ctx.zoom_factor(), 1.0, "der Wunsch gilt ab dem nächsten Bild (egui setzt den Zoom am Anfang des Durchlaufs)");
    // Der Host lehnt ab: das Fenster bleibt 1260 × 756, bei Zoom 1,0 sind das 1260 × 756 Punkte.
    rig.window = vec2(1260.0, 756.0);
    let mut last = frame(&mut rig, &mut editor, vec![]);
    for _ in 0..30 {
        rig.time += 0.05;
        last = frame(&mut rig, &mut editor, vec![]);
    }
    assert_eq!(rig.ctx.zoom_factor(), 0.9, "nach der Frist stellt der Editor auf die Stufe zurück, die ins Fenster passt");
    let message = "Das Fenster ließ sich nicht auf 100 % ändern, die Größe bleibt 90 %.";
    assert!(last.texts.iter().any(|(t, _)| t == message), "{:?}", last.texts);
    // Mit dem Zoom 0,9 füllt dasselbe Fenster wieder 1400 × 840 Punkte, und nichts ist abgeschnitten.
    rig.window = vec2(1400.0, 840.0);
    let after = settle(&mut rig, &mut editor);
    let window = Rect::from_min_size(Pos2::ZERO, rig.window);
    assert!(after.text_rects.iter().all(|(_, r)| window.contains_rect(*r)), "abgeschnittener Text");
    // Ein Fenster, das dem Wunsch folgt, löst weder Korrektur noch Meldung aus.
    let (mut rig, mut editor) = setup();
    settle(&mut rig, &mut editor);
    click(&mut rig, &mut editor, SIZE);
    let menu = settle(&mut rig, &mut editor);
    click(&mut rig, &mut editor, find(&menu, "100 %"));
    rig.window = vec2(1400.0, 840.0);
    let mut last = frame(&mut rig, &mut editor, vec![]);
    for _ in 0..30 {
        rig.time += 0.05;
        last = frame(&mut rig, &mut editor, vec![]);
    }
    assert_eq!(rig.ctx.zoom_factor(), 1.0);
    assert!(!last.texts.iter().any(|(t, _)| t.starts_with("Das Fenster ließ sich nicht")), "{:?}", last.texts);
}

#[test]
fn switching_the_view_mid_drag_ends_the_gesture() {
    let (mut rig, mut editor) = setup();
    settle(&mut rig, &mut editor);
    let material = rig.params.material.as_ptr();
    let center = knob_center(knob_rect_at(pos2(950.0, 268.0), KnobSize::Large), KnobSize::Large);
    frame(&mut rig, &mut editor, vec![Event::PointerMoved(center), press(center, true, Modifiers::NONE)]);
    for step in 1..=3 {
        frame(&mut rig, &mut editor, vec![Event::PointerMoved(center - vec2(0.0, 10.0 * step as f32))]);
    }
    assert_eq!(rig.host.calls().first(), Some(&Call::Begin(material)), "{:?}", rig.host.calls());
    assert!(!rig.host.calls().iter().any(|c| matches!(c, Call::End(_))), "noch läuft die Geste");
    editor.set_view(View::Patchbay);
    frame(&mut rig, &mut editor, vec![Event::PointerMoved(center - vec2(0.0, 40.0))]);
    let calls = rig.host.calls();
    assert_eq!(calls.last(), Some(&Call::End(material)), "{calls:?}");
    let ends = calls.iter().filter(|c| matches!(c, Call::End(_))).count();
    frame(&mut rig, &mut editor, vec![Event::PointerMoved(center - vec2(0.0, 50.0))]);
    assert_eq!(rig.host.calls().iter().filter(|c| matches!(c, Call::End(_))).count(), ends, "kein zweites End");
}

#[test]
fn closing_the_window_in_the_middle_of_a_drag_ends_the_gesture() {
    let (mut rig, mut editor) = setup();
    settle(&mut rig, &mut editor);
    let material = rig.params.material.as_ptr();
    let center = knob_center(knob_rect_at(pos2(950.0, 268.0), KnobSize::Large), KnobSize::Large);
    frame(&mut rig, &mut editor, vec![Event::PointerMoved(center), press(center, true, Modifiers::NONE)]);
    frame(&mut rig, &mut editor, vec![Event::PointerMoved(center - vec2(0.0, 30.0))]);
    assert_eq!(rig.host.calls().first(), Some(&Call::Begin(material)));
    assert!(!rig.host.calls().iter().any(|c| matches!(c, Call::End(_))));
    // Das Fenster schließt: der egui-Kontext fällt, und mit ihm der Wächter, den `open_window` angelegt hat.
    let ctx = std::mem::take(&mut rig.ctx);
    drop(ctx);
    assert_eq!(rig.host.calls().last(), Some(&Call::End(material)), "{:?}", rig.host.calls());
}

// --- Abschlussprüfung ---

fn material_center() -> Pos2 {
    knob_center(knob_rect_at(pos2(950.0, 268.0), KnobSize::Large), KnobSize::Large)
}

/// Setzt einen Parameter am Host vorbei, wie eine Automation.
fn host_sets<P: Param>(param: &P, normalized: f32) {
    // SAFETY: Der Zeiger gehört zu einem Parameter, der den Aufruf überlebt.
    unsafe { param.as_ptr()._internal_set_normalized_value(normalized) };
}

#[test]
fn arrow_keys_keep_the_focus_on_a_knob_in_the_whole_editor() {
    let (mut rig, mut editor) = setup();
    settle(&mut rig, &mut editor);
    click(&mut rig, &mut editor, material_center());
    settle(&mut rig, &mut editor);
    let id = Id::new(("ergr-param", rig.params.material.as_ptr()));
    let mut last = rig.params.material.unmodulated_normalized_value();
    for press_number in 1..=3 {
        frame(&mut rig, &mut editor, vec![key_event(Key::ArrowUp, Modifiers::NONE)]);
        settle(&mut rig, &mut editor);
        let now = rig.params.material.unmodulated_normalized_value();
        assert!(now > last, "Pfeiltaste {press_number}: der Wert steigt nicht mehr ({last} nach {now}); Fokus liegt auf {:?}", rig.ctx.memory(|m| m.focused()));
        last = now;
    }
    assert_eq!(rig.ctx.memory(|m| m.focused()), Some(id), "der Fokus bleibt auf dem Regler und wandert nicht zum Nachbarn");
}

#[test]
fn an_open_value_entry_does_not_survive_the_knob_disappearing() {
    let entry = |rig: &Rig| rig.ctx.data(|d| d.get_temp::<String>(Id::new(("ergr-param", rig.params.material.as_ptr())).with("entry")));
    let (mut rig, mut editor) = setup();
    settle(&mut rig, &mut editor);
    let value_at = value_center(knob_rect_at(pos2(950.0, 268.0), KnobSize::Large), KnobSize::Large);
    click(&mut rig, &mut editor, value_at);
    click(&mut rig, &mut editor, value_at);
    settle(&mut rig, &mut editor);
    assert!(entry(&rig).is_some(), "Doppelklick öffnet das Eingabefeld");
    // Die Ansicht wechselt ohne Klick (der Regler wird nicht mehr gezeichnet) und kommt zurück.
    editor.set_view(View::Patchbay);
    settle(&mut rig, &mut editor);
    editor.set_view(View::Instrument);
    let back = settle(&mut rig, &mut editor);
    assert!(entry(&rig).is_none(), "das Eingabefeld ohne Fokus bleibt nicht als Geist stehen");
    assert!(back.texts.iter().any(|(t, _)| t == "0.30"), "das Wertfeld zeigt den Wert wieder: {:?}", back.texts);

    // Ein Host schaltet das Modul aus, während das Feld offen ist.
    let (mut rig, mut editor) = setup();
    settle(&mut rig, &mut editor);
    let impulse = value_center(knob_rect_at(pos2(86.0, 217.0), KnobSize::Small), KnobSize::Small);
    click(&mut rig, &mut editor, impulse);
    click(&mut rig, &mut editor, impulse);
    settle(&mut rig, &mut editor);
    let impulse_entry = |rig: &Rig| rig.ctx.data(|d| d.get_temp::<String>(Id::new(("ergr-param", rig.params.impulse.as_ptr())).with("entry")));
    assert!(impulse_entry(&rig).is_some());
    host_sets(&rig.params.exc_on, 0.0);
    let off = settle(&mut rig, &mut editor);
    assert!(impulse_entry(&rig).is_none(), "ein ausgeschaltetes Modul schließt das Eingabefeld");
    assert!(off.texts.iter().any(|(t, c)| t == "1.00" && *c == ergr_plugin::ui::palette::INK_OFF), "der Wert bleibt lesbar: {:?}", off.texts);
}

/// Fährt den Größenwunsch „100 Prozent“ und gibt zurück, welche `InnerSize`-Befehle in welchem Zoom entstanden sind.
/// `host_follows`: das Fenster wird so groß, wie der Wunsch es verlangt; sonst bleibt es bei 1260 × 756 Punkten.
fn inner_size_commands(host_follows: bool) -> Vec<(f32, Vec2)> {
    zoom_run(host_follows).0
}

/// Wie `inner_size_commands`, dazu die Rahmengrößen, um die der Editor den Host dabei gebeten hat.
fn zoom_run(host_follows: bool) -> (Vec<(f32, Vec2)>, Vec<(f64, f64)>) {
    let (mut rig, mut editor) = setup();
    let (asked, callbacks) = common::frame::recording();
    let link = ergr_plugin::host_frame::HostLink::default();
    link.adopt(callbacks);
    editor.set_host_link(link);
    let seen: std::cell::RefCell<Vec<(f32, Vec2)>> = std::cell::RefCell::new(Vec::new());
    let mut step = |rig: &mut Rig, editor: &mut ErgrEditor, events: Vec<Event>| {
        let f = frame(rig, editor, events);
        for command in f.commands {
            if let ViewportCommand::InnerSize(size) = command {
                seen.borrow_mut().push((rig.ctx.zoom_factor(), size));
            }
        }
    };
    for _ in 0..3 {
        step(&mut rig, &mut editor, vec![]);
    }
    assert!(seen.borrow().is_empty(), "ohne Zoomänderung kein Befehl: {:?}", seen.borrow());
    let click_at = |rig: &mut Rig, editor: &mut ErgrEditor, step: &mut dyn FnMut(&mut Rig, &mut ErgrEditor, Vec<Event>), at: Pos2| {
        step(rig, editor, vec![]);
        step(rig, editor, vec![Event::PointerMoved(at), press(at, true, Modifiers::NONE)]);
        step(rig, editor, vec![press(at, false, Modifiers::NONE)]);
    };
    click_at(&mut rig, &mut editor, &mut step, SIZE);
    for _ in 0..3 {
        step(&mut rig, &mut editor, vec![]);
    }
    let menu = frame(&mut rig, &mut editor, vec![]);
    click_at(&mut rig, &mut editor, &mut step, find(&menu, "100 %"));
    // Bei Zoom 1,0 füllt ein folgendes Fenster 1400 × 840 Punkte, ein ablehnendes bleibt bei 1260 × 756.
    rig.window = if host_follows { vec2(1400.0, 840.0) } else { vec2(1260.0, 756.0) };
    for _ in 0..40 {
        rig.time += 0.05;
        step(&mut rig, &mut editor, vec![]);
    }
    let asked = asked.resizes.lock().unwrap().clone();
    (seen.into_inner(), asked)
}

#[test]
fn a_zoom_change_tells_the_host_the_new_frame_size() {
    // baseview ändert das Fenster ohne Rückfrage; Live richtet den Rahmen aber nur nach `resizeView`.
    assert_eq!(zoom_run(true).1, vec![(1400.0, 840.0)], "der Host folgt: ein Wunsch, 100 Prozent");
    assert_eq!(
        zoom_run(false).1,
        vec![(1400.0, 840.0), (1260.0, 756.0)],
        "der Host lehnt ab: der Wunsch, dann die Rückkehr auf 90 Prozent"
    );
}

#[test]
fn a_zoom_change_asks_egui_baseview_for_the_whole_layout_size() {
    // egui-baseview rechnet bei einer Zoomänderung „bisherige Punktgröße mal neuer Zoom“; erst `InnerSize` setzt das
    // Fenster auf die Layoutgröße mal Zoom. Ohne den Befehl fordert eine Korrektur nach abgelehntem Wunsch 1134 × 680 an.
    let layout = vec2(1400.0, 840.0);
    assert_eq!(inner_size_commands(true), vec![(1.0, layout)], "der Host folgt: ein Befehl, im Bild des neuen Zooms");
    assert_eq!(
        inner_size_commands(false),
        vec![(1.0, layout), (0.9, layout)],
        "der Host lehnt ab: der Wunsch und die Korrektur auf 0,9 bringen je einen Befehl, jeweils im Bild des neuen Zooms"
    );
}

#[test]
fn a_newer_source_status_replaces_an_older_message() {
    let mailbox = Arc::new(Mailbox::new());
    let mut rig = Rig::new();
    let mut editor = common::editor::test_editor_with_mailbox(rig.params.clone(), mailbox.clone());
    editor.open_window(&rig.ctx, rig.gui.clone());
    rig.ctx.set_zoom_factor(0.9);
    settle(&mut rig, &mut editor);
    // Ein abgelehnter Größenwunsch hinterlässt eine Meldung in der Statuszeile.
    click(&mut rig, &mut editor, SIZE);
    let menu = settle(&mut rig, &mut editor);
    click(&mut rig, &mut editor, find(&menu, "100 %"));
    rig.window = vec2(1260.0, 756.0);
    let mut last = frame(&mut rig, &mut editor, vec![]);
    for _ in 0..40 {
        rig.time += 0.05;
        last = frame(&mut rig, &mut editor, vec![]);
    }
    assert!(last.texts.iter().any(|(t, _)| t.starts_with("Das Fenster ließ sich nicht")), "{:?}", last.texts);
    // Danach scheitert das Laden einer Sample-Datei: der Fehler darf nicht unter der alten Meldung verschwinden.
    mailbox.set_status("Fehler: defekte Datei".to_string());
    rig.window = vec2(1400.0, 840.0);
    let after = settle(&mut rig, &mut editor);
    assert!(after.texts.iter().any(|(t, _)| t == "Fehler: defekte Datei"), "{:?}", after.texts);
    assert!(!after.texts.iter().any(|(t, _)| t.starts_with("Das Fenster ließ sich nicht")), "die ältere Meldung bleibt nicht stehen");
}
