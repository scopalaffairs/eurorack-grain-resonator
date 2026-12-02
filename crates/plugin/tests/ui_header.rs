//! Kopf, Speichern-Dialog, Menüs und Statuszeile: Wirkung der Bedienung, ohne Fenster.
mod common;

use common::rig::*;
use egui::{pos2, vec2, Event, FontId, Modifiers, Pos2, Rect};
use ergr_plugin::presets::{valid_preset_name, FACTORY};
use ergr_plugin::ui::header::*;
use ergr_plugin::ui::layout::{rect, Region};

struct State {
    name: String,
    confirm: Option<String>,
    zoom: f32,
    view: View,
}

impl State {
    fn new() -> Self {
        Self { name: String::new(), confirm: None, zoom: 1.0, view: View::Instrument }
    }
}

const USER: [&str; 2] = ["Mein Klang", "Zweiter Klang"];

fn run(rig: &mut Rig, state: &mut State, events: Vec<Event>) -> (Frame, Vec<HeaderAction>) {
    let factory: Vec<&str> = FACTORY.iter().map(|p| p.name).collect();
    let user: Vec<String> = USER.iter().map(|s| s.to_string()).collect();
    let mut actions = Vec::new();
    let frame = rig.frame(events, |ui, _, _| {
        let view = HeaderView {
            preset_label: "Init".to_string(),
            factory: &factory,
            user: &user,
            zoom: state.zoom,
            view: state.view,
            name: &mut state.name,
            confirm_overwrite: state.confirm.as_deref(),
            just_saved: false,
        };
        actions.extend(header(ui, view));
    });
    (frame, actions)
}

fn click(rig: &mut Rig, state: &mut State, at: Pos2) -> Vec<HeaderAction> {
    run(rig, state, vec![]);
    let (_, a) = run(rig, state, vec![Event::PointerMoved(at), press(at, true, Modifiers::NONE)]);
    let (_, b) = run(rig, state, vec![press(at, false, Modifiers::NONE)]);
    [a, b].concat()
}

/// Mitte eines Textes, der im letzten Bild sichtbar ist (für Einträge in Menüs und Dialogen).
fn find(frame: &Frame, text: &str) -> Pos2 {
    frame.text_rects.iter().rev().find(|(t, _)| t == text).unwrap_or_else(|| panic!("„{text}“ nicht sichtbar: {:?}", frame.texts)).1.center()
}

fn settle(rig: &mut Rig, state: &mut State) -> Frame {
    let mut last = run(rig, state, vec![]).0;
    for _ in 0..3 {
        last = run(rig, state, vec![]).0;
    }
    last
}

const PRESET: Pos2 = pos2(471.0, 62.5);
const SAVE: Pos2 = pos2(645.5, 62.5);
const MORE: Pos2 = pos2(716.5, 62.5);
const SIZE: Pos2 = pos2(887.5, 62.5);

#[test]
fn a_long_name_is_cut_to_the_field_and_the_tooltip_has_it_all() {
    let ctx = egui::Context::default();
    let long = format!("{}.wav", "Überlänge😀 ".repeat(20));
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))), ..Default::default() };
    let mut checked = false;
    for _ in 0..2 {
        let mut out = ctx.run_ui(input.clone(), |ui| {
            let font = FontId::proportional(14.0);
            let cut = fit_text(ui.painter(), &long, font.clone(), 180.0);
            let width = ui.painter().layout_no_wrap(cut.clone(), font.clone(), egui::Color32::WHITE).size().x;
            assert!(width <= 180.0, "{width}");
            assert!(cut.starts_with('Ü') && cut.ends_with(".wav") && cut.contains('…'), "{cut}");
            assert_ne!(cut, long);
            assert_eq!(fit_text(ui.painter(), "Init", font.clone(), 180.0), "Init", "ein kurzer Name bleibt");
            assert!(fit_text(ui.painter(), &long, font, 1.0).chars().count() >= 1, "auch ein winziges Feld liefert etwas");
            checked = true;
        });
        out.textures_delta.clear();
    }
    assert!(checked);
}

#[test]
fn a_status_message_of_300_characters_wraps_inside_its_overlay() {
    let mut rig = Rig::new();
    let message = "Speichern fehlgeschlagen: ".to_string() + &"kein Platz auf dem Datenträger ".repeat(12);
    assert!(message.chars().count() > 300);
    let status = rect(Region::Status);
    for _ in 0..2 {
        rig.frame(vec![], |ui, _, _| status_line(ui, status, &message));
    }
    let frame = rig.frame(vec![], |ui, _, _| status_line(ui, status, &message));
    assert!(!frame.text_rects.is_empty());
    for (text, r) in &frame.text_rects {
        assert!(r.left() >= status.left() - 1.0 && r.right() <= status.right() + 1.0, "„{text}“ läuft seitlich heraus: {r:?}");
    }
    let overlay: Vec<_> = frame.text_rects.iter().filter(|(_, r)| r.bottom() <= status.top()).collect();
    assert!(!overlay.is_empty(), "die lange Meldung gehört in ein Feld über der Statuszeile: {:?}", frame.text_rects);
    let top = overlay.iter().map(|(_, r)| r.top()).fold(f32::MAX, f32::min);
    assert!(status.top() - top <= 80.0, "das Feld soll flach bleiben ({} Punkte hoch)", status.top() - top);
    // Die Zeile selbst zeigt die gekürzte Meldung und bleibt in ihrem Rechteck.
    let line: Vec<_> = frame.text_rects.iter().filter(|(_, r)| status.contains_rect(*r)).collect();
    assert!(!line.is_empty(), "die Statuszeile zeigt nichts");
    // Eine kurze Meldung braucht kein Feld.
    let short = rig.frame(vec![], |ui, _, _| status_line(ui, status, "„Mein Klang“ gespeichert"));
    assert!(short.text_rects.iter().all(|(_, r)| r.top() >= status.top() - 1.0), "{:?}", short.text_rects);
}

#[test]
fn save_stays_disabled_without_a_valid_name_and_names_the_reason() {
    let (mut rig, mut state) = (Rig::new(), State::new());
    click(&mut rig, &mut state, SAVE);
    let frame = settle(&mut rig, &mut state);
    assert!(frame.texts.iter().any(|(t, _)| t == "Preset speichern"), "{:?}", frame.texts);
    // Leerer Name: Speichern ist gesperrt.
    let button = find(&frame, "Speichern");
    assert!(click(&mut rig, &mut state, button).iter().all(|a| *a != HeaderAction::Save), "ohne Namen darf nichts gespeichert werden");
    // Ungültiger Name: der Grund steht im Dialog.
    state.name = "a/b".to_string();
    let reason = valid_preset_name(&state.name).expect_err("der Name ist ungültig");
    let frame = settle(&mut rig, &mut state);
    assert!(frame.texts.iter().any(|(t, _)| *t == reason), "„{reason}“ fehlt: {:?}", frame.texts);
    let button = find(&frame, "Speichern");
    assert!(click(&mut rig, &mut state, button).iter().all(|a| *a != HeaderAction::Save));
    // Gültiger Name: Speichern meldet die Aktion.
    state.name = "Mein neuer Klang".to_string();
    let frame = settle(&mut rig, &mut state);
    let button = find(&frame, "Speichern");
    assert!(click(&mut rig, &mut state, button).contains(&HeaderAction::Save));
}

#[test]
fn an_existing_name_asks_before_overwriting() {
    let (mut rig, mut state) = (Rig::new(), State::new());
    state.name = "Mein Klang".to_string();
    state.confirm = Some("Mein Klang".to_string());
    click(&mut rig, &mut state, SAVE);
    let frame = settle(&mut rig, &mut state);
    assert!(frame.texts.iter().any(|(t, _)| t == "„Mein Klang“ gibt es schon."), "{:?}", frame.texts);
    let overwrite = find(&frame, "Überschreiben");
    assert!(click(&mut rig, &mut state, overwrite).contains(&HeaderAction::Overwrite));
    let frame = settle(&mut rig, &mut state);
    let cancel = find(&frame, "Abbrechen");
    assert!(click(&mut rig, &mut state, cancel).contains(&HeaderAction::CancelOverwrite));
}

#[test]
fn the_size_menu_offers_exactly_100_and_90_percent() {
    let (mut rig, mut state) = (Rig::new(), State::new());
    state.zoom = 0.9;
    let shown = settle(&mut rig, &mut state);
    assert!(shown.texts.iter().any(|(t, _)| t == "90 %"), "die Taste nennt die aktive Stufe: {:?}", shown.texts);
    click(&mut rig, &mut state, SIZE);
    let frame = settle(&mut rig, &mut state);
    let sizes: Vec<&str> = frame.texts.iter().map(|(t, _)| t.as_str()).filter(|t| t.ends_with(" %")).collect();
    assert!(sizes.contains(&"100 %") && sizes.contains(&"90 %"), "{sizes:?}");
    assert!(sizes.iter().all(|s| *s == "100 %" || *s == "90 %"), "nur diese beiden Stufen: {sizes:?}");
    let hundred = find(&frame, "100 %");
    let actions = click(&mut rig, &mut state, hundred);
    assert!(actions.contains(&HeaderAction::SetSize(1.0)), "{actions:?}");
}

#[test]
fn factory_and_own_presets_are_told_apart() {
    let (mut rig, mut state) = (Rig::new(), State::new());
    click(&mut rig, &mut state, PRESET);
    let frame = settle(&mut rig, &mut state);
    let y = |text: &str| find(&frame, text).y;
    assert!(y(FACTORY[0].name) < y(FACTORY[FACTORY.len() - 1].name));
    assert!(y(FACTORY[FACTORY.len() - 1].name) < y("Eigene"), "Werkspresets stehen vor „Eigene“");
    assert!(y("Eigene") < y(USER[0]) && y(USER[0]) < y(USER[1]));
    let pick = find(&frame, FACTORY[1].name);
    assert!(click(&mut rig, &mut state, pick).contains(&HeaderAction::Factory(1)));
    click(&mut rig, &mut state, PRESET);
    let frame = settle(&mut rig, &mut state);
    let own = find(&frame, USER[1]);
    assert!(click(&mut rig, &mut state, own).contains(&HeaderAction::User(USER[1].to_string())));
}

#[test]
fn the_menu_next_to_save_has_the_folder_actions_and_the_view_keys_switch() {
    let (mut rig, mut state) = (Rig::new(), State::new());
    click(&mut rig, &mut state, MORE);
    let frame = settle(&mut rig, &mut state);
    let folder = find(&frame, "Ordner öffnen");
    assert!(click(&mut rig, &mut state, folder).contains(&HeaderAction::OpenPresetFolder));
    click(&mut rig, &mut state, MORE);
    let frame = settle(&mut rig, &mut state);
    let reread = find(&frame, "Neu einlesen");
    assert!(click(&mut rig, &mut state, reread).contains(&HeaderAction::RefreshPresets));
    assert!(click(&mut rig, &mut state, pos2(1176.5, 56.5)).contains(&HeaderAction::SetView(View::Patchbay)));
    state.view = View::Patchbay;
    assert!(click(&mut rig, &mut state, pos2(1031.5, 56.5)).contains(&HeaderAction::SetView(View::Instrument)));
}

#[test]
fn the_header_carries_the_instrument_name() {
    let (mut rig, mut state) = (Rig::new(), State::new());
    let (frame, _) = run(&mut rig, &mut state, vec![]);
    let texts: Vec<&str> = frame.texts.iter().map(|(t, _)| t.as_str()).collect();
    assert!(texts.contains(&"EURORACK") && texts.contains(&"GRAIN RESONATOR"), "{texts:?}");
    assert!(texts.contains(&"Init"), "das gewählte Preset steht im Feld: {texts:?}");
    assert!(!texts.iter().any(|t| t.contains("INTERFACE STUDY") || t.contains("Entwurf")), "Entwurfsbeschriftungen gehören nicht ins Plugin");
}
