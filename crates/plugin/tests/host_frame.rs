//! Die Fenstergröße gegenüber dem Host: Live richtet seinen Rahmen nach `getSize` und `resizeView`, nicht nach dem
//! Inhalt. Stimmen beide nicht mit dem Fenster überein, steht die Oberfläche in einem größeren Rahmen (Live-Befund
//! vom 8. November, Startgröße 90 Prozent).
mod common;

use common::frame::recording;
use ergr_plugin::editor::WINDOW_SIZE;
use ergr_plugin::host_frame::{FrameEditor, HostLink};
use ergr_plugin::params::ErgrParams;
use nice_plug::editor::dpi::{LogicalSize, Size};
use nice_plug::editor::Editor;
use nice_plug_egui::{create_egui_editor, EguiEditorState, EguiNiceSettings, RepaintNotifier};
use std::sync::Arc;

fn logical(w: f64, h: f64) -> Size {
    Size::Logical(LogicalSize::new(w, h))
}

fn editor_at(zoom: f32) -> FrameEditor {
    let state = EguiEditorState::from_size(WINDOW_SIZE, zoom);
    let inner = create_egui_editor(
        state.clone(),
        RepaintNotifier::new(),
        EguiNiceSettings::new(),
        common::editor::test_editor(Arc::new(ErgrParams::default())),
    )
    .unwrap();
    FrameEditor::new(inner, state, HostLink::default())
}

#[cfg(target_os = "macos")]
#[test]
fn the_reported_size_is_the_window_at_the_current_zoom() {
    // nice-plug-egui meldet die Layoutgröße in egui-Punkten (1400 × 840), egal bei welchem Zoom.
    let size = editor_at(0.9).size();
    assert_eq!((size.width, size.height), (1260, 756), "Startgröße 90 Prozent");
    let size = editor_at(1.0).size();
    assert_eq!((size.width, size.height), (1400, 840), "100 Prozent");
}

#[test]
fn a_request_reaches_the_host_on_the_gui_thread() {
    let (seen, callbacks) = recording();
    let link = HostLink::default();
    assert!(!link.request_resize(logical(1260.0, 756.0), 1.0), "ohne Host kein Erfolg");
    link.adopt(callbacks);
    assert!(link.request_resize(logical(1260.0, 756.0), 1.0));
    assert_eq!(*seen.resizes.lock().unwrap(), vec![(1260.0, 756.0)]);
}

#[test]
fn another_thread_never_touches_the_callbacks() {
    // Die Rückrufe gehören dem Fensterthread; ein anderer Thread darf sie nicht aufrufen.
    let (seen, callbacks) = recording();
    let link = HostLink::default();
    link.adopt(callbacks);
    let other = link.clone();
    let reached = std::thread::spawn(move || other.request_resize(logical(1400.0, 840.0), 1.0)).join().unwrap();
    assert!(!reached);
    assert!(seen.resizes.lock().unwrap().is_empty());
}

#[test]
fn the_forwarder_keeps_baseviews_own_calls_working() {
    // baseview bekommt den Weiterleiter statt der echten Rückrufe und meldet darüber Größenänderungen des Fensters.
    let (seen, callbacks) = recording();
    let link = HostLink::default();
    link.adopt(callbacks);
    let mut forwarder = link.forwarder();
    forwarder.request_resize(logical(1400.0, 840.0), 1.0).unwrap();
    forwarder.destroyed();
    assert_eq!(*seen.resizes.lock().unwrap(), vec![(1400.0, 840.0)]);
    assert_eq!(*seen.destroyed.lock().unwrap(), 1);
}
