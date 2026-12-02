//! Gemeinsames Gerüst der Oberflächentests: egui läuft Bild für Bild mit simulierten Ereignissen, ein Testhost
//! zeichnet die Aufrufe an den Host auf.
use super::host::RecordingHost;
use egui::{vec2, Color32, Event, Key, Modifiers, PointerButton, Pos2, Rect};
use ergr_plugin::params::ErgrParams;
use ergr_plugin::ui::gestures::{OpenGestures, UiHost};
use std::sync::Arc;

pub const WINDOW: egui::Vec2 = vec2(1400.0, 840.0);

pub struct Rig {
    pub ctx: egui::Context,
    pub gui: nice_plug::context::gui::GuiContext,
    pub host: Arc<RecordingHost>,
    pub params: Arc<ErgrParams>,
    pub open: Arc<OpenGestures>,
    pub time: f64,
    /// Fenstergröße in egui-Punkten; Tests ändern sie, um ein Fenster zu spielen, das einem Größenwunsch nicht folgt.
    pub window: egui::Vec2,
}

pub struct Frame {
    pub texts: Vec<(String, Color32)>,
    pub shapes: usize,
    pub rects: Vec<Rect>,
    pub text_rects: Vec<(String, Rect)>,
    /// Schriftgröße je gezeichnetem Text (egui-Punkte).
    pub text_sizes: Vec<(String, f32)>,
    /// Befehle an das Fenster (zum Beispiel `InnerSize`), die dieses Bild an egui-baseview gibt.
    pub commands: Vec<egui::ViewportCommand>,
    pub events: Vec<egui::output::OutputEvent>,
}

fn collect(shape: &egui::Shape, texts: &mut Vec<(String, Color32)>, rects: &mut Vec<Rect>, text_rects: &mut Vec<(String, Rect)>, sizes: &mut Vec<(String, f32)>, count: &mut usize) {
    match shape {
        egui::Shape::Vec(inner) => inner.iter().for_each(|s| collect(s, texts, rects, text_rects, sizes, count)),
        egui::Shape::Rect(r) => {
            rects.push(r.rect);
            *count += 1;
        }
        egui::Shape::Text(t) => {
            let color = t.override_text_color.unwrap_or_else(|| t.galley.job.sections[0].format.color);
            texts.push((t.galley.text().to_string(), color));
            text_rects.push((t.galley.text().to_string(), Rect::from_min_size(t.pos, t.galley.size())));
            sizes.push((t.galley.text().to_string(), t.galley.job.sections[0].format.font_id.size));
            *count += 1;
        }
        _ => *count += 1,
    }
}

impl Rig {
    pub fn new() -> Self {
        let (gui, host) = RecordingHost::context();
        Self {
            ctx: egui::Context::default(),
            gui,
            host,
            params: Arc::new(ErgrParams::default()),
            open: Arc::new(OpenGestures::default()),
            time: 0.0,
            window: WINDOW,
        }
    }

    /// Ein Bild mit Ereignissen; `draw` bekommt Oberfläche und Host.
    pub fn frame(&mut self, events: Vec<Event>, mut draw: impl FnMut(&mut egui::Ui, &UiHost, &ErgrParams)) -> Frame {
        self.time += 0.016;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.window)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let setter = self.gui.param_setter();
        let (open, params) = (self.open.clone(), self.params.clone());
        let mut out = self.ctx.run_ui(input, |ui| {
            open.begin_frame();
            draw(ui, &UiHost { setter: &setter, open: &open }, &params);
        });
        out.textures_delta.clear();
        let (mut texts, mut shapes, mut rects, mut text_rects, mut text_sizes) = (Vec::new(), 0, Vec::new(), Vec::new(), Vec::new());
        out.shapes.iter().for_each(|c| collect(&c.shape, &mut texts, &mut rects, &mut text_rects, &mut text_sizes, &mut shapes));
        let commands = out.viewport_output.values().flat_map(|v| v.commands.clone()).collect();
        Frame { texts, shapes, rects, text_rects, text_sizes, commands, events: out.platform_output.events.clone() }
    }
}

pub fn press(pos: Pos2, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers }
}

pub fn key_event(key: Key, modifiers: Modifiers) -> Event {
    Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers }
}

