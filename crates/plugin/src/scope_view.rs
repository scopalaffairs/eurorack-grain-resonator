//! Oszilloskop im Fenster: Zustand der Ansicht und Zeichnung als flacher Streifen unten (docs/design.md, Abschnitt 23,
//! Maße aus `index.html`, Funktion `monitor`). Die Rechnung liegt in `scope`; hier steht nur, was ohne Host nicht zu
//! testen ist.

use crate::params::ErgrParams;
use crate::scope::{
    freq_label, freq_to_x, level_label, peak, pick_time_window, rms_db, spectrum_db, time_span_samples, x_to_freq,
    AMPLITUDE_RANGES, CAPACITY, DIVISIONS, FFT_SIZE, FLOOR_DB, MIN_HZ, TIME_DIVS_MS,
};
use crate::scope::ScopeRing;
use crate::ui::palette::{ACCENT, INK, INK_SOFT, TRACE};
use crate::ui::plate::spaced_text;
use crate::ui::routing::dark_panel;
use crate::ui::widgets::{dark_field_style, key};
use egui::{
    pos2, vec2, Align2, ComboBox, Color32, FontId, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder,
};
use ergr_dsp_core::patch::Probe;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

const FREQ_GRID_HZ: [f32; 10] = [20.0, 50.0, 100.0, 200.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0, 20_000.0];
/// Raster: dünn und blass, damit die Kurve klar davon getrennt bleibt.
const GRID: Color32 = Color32::from_rgba_premultiplied(14, 18, 19, 56);
const PLOT_BG: Color32 = Color32::from_rgb(0x10, 0x20, 0x25);
const PLOT_EDGE: Color32 = Color32::from_rgb(0x4a, 0x64, 0x69);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Time,
    Spectrum,
}

/// Zustand des Oszilloskops im Fenster. Er geht mit dem Fenster verloren; nur der Messpunkt liegt im Plugin-Zustand
/// (`ErgrParams::probe`).
pub struct ScopeView {
    ring: Arc<ScopeRing>,
    mode: Mode,
    time_div: usize,
    amp_range: usize,
    trigger: f32,
    hold: bool,
    /// Zuletzt gelesene Samples (bei „Halten“ bleiben sie stehen).
    samples: Vec<f32>,
    spec: Vec<f32>,
}

impl ScopeView {
    pub fn new(ring: Arc<ScopeRing>) -> Self {
        Self { ring, mode: Mode::Time, time_div: 2, amp_range: 0, trigger: 0.0, hold: false, samples: Vec::new(), spec: Vec::new() }
    }

    /// Schaltet die Ansicht um (für Tests des Zeichnens ohne Mausklick).
    pub fn set_view(&mut self, spectrum: bool, time_div: usize, hold: bool) {
        self.mode = if spectrum { Mode::Spectrum } else { Mode::Time };
        self.time_div = time_div.min(TIME_DIVS_MS.len() - 1);
        self.hold = hold;
    }

    pub fn trigger(&self) -> f32 {
        self.trigger
    }

    /// Fenster des Monitors in Punkten; `rect` ist `layout::rect(Region::Monitor)`. Die Maße des Entwurfs gelten
    /// relativ zu dessen Ecke.
    pub fn show(&mut self, ui: &mut Ui, rect: Rect, params: &ErgrParams) {
        let origin = rect.min - pos2(420.0, 624.0);
        let at = |x: f32, y: f32| pos2(x, y) + origin;
        let area = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(at(x, y), vec2(w, h));
        dark_panel(&ui.painter_at(rect), rect);
        spaced_text(ui.painter(), at(437.0, 648.0), Align2::LEFT_CENTER, "MONITOR", 12.0, INK, 1.2);

        let current = Probe::from_index(params.probe.load(Ordering::Relaxed));
        for (i, (probe, name)) in
            [(Probe::Exc, "EXC"), (Probe::Osc, "OSC"), (Probe::Grn, "GRN"), (Probe::Mem, "MEM"), (Probe::Res, "RES"), (Probe::Out, "OUT")].into_iter().enumerate()
        {
            if key(ui, area(552.0 + 49.0 * i as f32, 633.0, 43.0, 24.0), name, current == probe).clicked() {
                params.probe.store(probe.index(), Ordering::Relaxed);
            }
        }
        if key(ui, area(898.0, 633.0, 57.0, 24.0), "ZEIT", self.mode == Mode::Time).clicked() {
            self.mode = Mode::Time;
        }
        if key(ui, area(962.0, 633.0, 88.0, 24.0), "SPEKTRUM", self.mode == Mode::Spectrum).clicked() {
            self.mode = Mode::Spectrum;
        }
        if key(ui, area(1057.0, 633.0, 71.0, 24.0), "HALTEN", self.hold).clicked() {
            self.hold = !self.hold;
        }
        if self.mode == Mode::Time {
            self.time_controls(ui, area(1150.0, 633.0, 93.0, 24.0), area(1251.0, 633.0, 50.0, 24.0), area(1309.0, 633.0, 48.0, 24.0));
        }

        let rate = self.ring.rate();
        if !self.hold {
            // Genug für beide Ansichten: Zeitbild plus Raum für die Flanke, und die FFT.
            let span = time_span_samples(TIME_DIVS_MS[self.time_div], rate);
            let n = (2 * span).max(FFT_SIZE).min(CAPACITY);
            if self.ring.read_last(n, &mut self.samples).is_none() {
                self.samples.clear(); // zu wenig Samples oder der Messpunkt hat gerade gewechselt: „sammle …“
            }
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }

        let plot = area(437.0, 665.0, 920.0, 108.0);
        let response = ui.interact(plot, Id::new("ergr-scope-plot"), Sense::hover());
        let painter = ui.painter_at(plot);
        painter.rect_filled(plot, 2.0, PLOT_BG);
        let hover = response.hover_pos();
        let readout = match self.mode {
            Mode::Time => self.draw_time(&painter, plot, rate, hover),
            Mode::Spectrum => self.draw_spectrum(&painter, plot, rate, hover),
        };
        painter.rect_stroke(plot, 2.0, Stroke::new(1.0, PLOT_EDGE), StrokeKind::Inside);
        ui.painter().text(at(438.0, 787.0), Align2::LEFT_CENTER, readout, FontId::monospace(11.0), INK_SOFT);
        let probe_name = ["EXC", "OSC", "GRN", "MEM", "RES", "OUT"][current.index() as usize];
        let state = if self.hold { format!("GEHALTEN · {probe_name}") } else { format!("MESSPUNKT · {probe_name}") };
        ui.painter().text(at(1355.0, 787.0), Align2::RIGHT_CENTER, state, FontId::proportional(11.0), INK_SOFT);
    }

    /// Zeit pro Teilung, Amplitudenbereich und das Triggerfeld.
    fn time_controls(&mut self, ui: &mut Ui, div: Rect, amp: Rect, trig: Rect) {
        for (rect, id) in [(div, "scope_time_div"), (amp, "scope_amp")] {
            ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                dark_field_style(ui, rect.height());
                let (text, count) = if id == "scope_time_div" {
                    (format!("{} ms/div", TIME_DIVS_MS[self.time_div]), TIME_DIVS_MS.len())
                } else {
                    (format!("±{}", AMPLITUDE_RANGES[self.amp_range]), AMPLITUDE_RANGES.len())
                };
                ComboBox::from_id_salt(id).width(rect.width()).selected_text(text).show_ui(ui, |ui| {
                    for i in 0..count {
                        if id == "scope_time_div" {
                            ui.selectable_value(&mut self.time_div, i, format!("{} ms", TIME_DIVS_MS[i]));
                        } else {
                            ui.selectable_value(&mut self.amp_range, i, format!("±{}", AMPLITUDE_RANGES[i]));
                        }
                    }
                });
            });
        }
        let button = key(ui, trig, "TRIG", false).on_hover_text(format!("Triggerpegel {:+.2}", self.trigger));
        egui::Popup::from_toggle_button_response(&button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.label("Triggerpegel");
            ui.add(egui::DragValue::new(&mut self.trigger).range(-1.0..=1.0).fixed_decimals(2).speed(0.01));
            ui.add(egui::Slider::new(&mut self.trigger, -1.0..=1.0).fixed_decimals(2).show_value(false));
        });
    }

    fn label(painter: &Painter, pos: Pos2, anchor: Align2, text: String) {
        painter.text(pos, anchor, text, FontId::monospace(10.0), INK_SOFT);
    }

    fn draw_time(&self, painter: &Painter, rect: Rect, rate: f32, hover: Option<Pos2>) -> String {
        let grid = GRID;
        let range = AMPLITUDE_RANGES[self.amp_range];
        let y_of = |v: f32| rect.center().y - (v / range).clamp(-1.0, 1.0) * rect.height() / 2.0;
        for i in 0..=DIVISIONS {
            let x = rect.left() + rect.width() * i as f32 / DIVISIONS as f32;
            painter.vline(x, rect.y_range(), Stroke::new(1.0, grid));
        }
        for i in 0..=4 {
            let y = rect.top() + rect.height() * i as f32 / 4.0;
            painter.hline(rect.x_range(), y, Stroke::new(1.0, grid));
        }
        Self::label(painter, rect.left_top() + egui::vec2(3.0, 2.0), Align2::LEFT_TOP, format!("+{range}"));
        Self::label(painter, rect.left_center() + egui::vec2(3.0, -2.0), Align2::LEFT_BOTTOM, "0".into());
        Self::label(painter, rect.left_bottom() + egui::vec2(3.0, -2.0), Align2::LEFT_BOTTOM, format!("-{range}"));

        let span = time_span_samples(TIME_DIVS_MS[self.time_div], rate);
        let need = (2 * span).min(self.samples.len());
        if self.samples.len() < span || need < span {
            painter.text(rect.center(), Align2::CENTER_CENTER, "sammle …", FontId::proportional(14.0), INK_SOFT);
            return "Zeitbereich: warte auf Daten".into();
        }
        let tail = &self.samples[self.samples.len() - need..];
        let (start, triggered) = pick_time_window(tail, span, self.trigger);
        let seg = &tail[start..(start + span).min(tail.len())];
        let step = |i: usize| rect.left() + rect.width() * i as f32 / (seg.len().max(2) - 1) as f32;
        painter.add(Shape::line(seg.iter().enumerate().map(|(i, v)| Pos2::new(step(i), y_of(*v))).collect(), Stroke::new(1.8, TRACE)));
        // Triggerpegel als dünne Linie am rechten Rand.
        let ty = y_of(self.trigger);
        painter.hline(rect.right() - 14.0..=rect.right(), ty, Stroke::new(1.5, ACCENT));
        let ms_div = seg.len() as f32 * 1000.0 / rate / DIVISIONS as f32;
        Self::label(painter, rect.right_bottom() + egui::vec2(-4.0, -2.0), Align2::RIGHT_BOTTOM, format!("{ms_div:.2} ms/Teilung"));

        let mut text = format!(
            "Spitze {:.3}   Effektiv {:.1} dBFS{}",
            seg.iter().fold(0.0f32, |m, v| m.max(v.abs())),
            rms_db(seg),
            if triggered { "" } else { "   (frei laufend)" }
        );
        if let Some(pos) = hover.filter(|p| rect.contains(*p)) {
            let frac = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            let i = ((frac * (seg.len() - 1) as f32).round() as usize).min(seg.len() - 1);
            painter.vline(pos.x, rect.y_range(), Stroke::new(1.0, INK.gamma_multiply(0.5)));
            text = format!("t = {:.2} ms   Wert {:+.4}   |   {text}", i as f32 * 1000.0 / rate, seg[i]);
        }
        text
    }

    fn draw_spectrum(&mut self, painter: &Painter, rect: Rect, rate: f32, hover: Option<Pos2>) -> String {
        let grid = GRID;
        let y_of = |db: f32| rect.top() + rect.height() * (-db.clamp(FLOOR_DB, 0.0) / -FLOOR_DB);
        let x_of = |hz: f32| rect.left() + rect.width() * freq_to_x(hz, rate);
        let mut db = 0.0f32;
        while db >= FLOOR_DB {
            painter.hline(rect.x_range(), y_of(db), Stroke::new(1.0, grid));
            Self::label(painter, Pos2::new(rect.left() + 3.0, y_of(db).clamp(rect.top() + 7.0, rect.bottom() - 17.0)), Align2::LEFT_CENTER, level_label(db));
            db -= 20.0;
        }
        for hz in FREQ_GRID_HZ.iter().filter(|hz| **hz < rate / 2.0) {
            painter.vline(x_of(*hz), rect.y_range(), Stroke::new(1.0, grid));
            Self::label(painter, Pos2::new(x_of(*hz) + 2.0, rect.bottom() - 2.0), Align2::LEFT_BOTTOM, freq_label(*hz));
        }
        Self::label(painter, rect.right_top() + egui::vec2(-4.0, 2.0), Align2::RIGHT_TOP, "dBFS".into());

        if self.samples.len() < FFT_SIZE {
            painter.text(rect.center(), Align2::CENTER_CENTER, "sammle …", FontId::proportional(14.0), INK_SOFT);
            return "Spektrum: warte auf Daten".into();
        }
        spectrum_db(&self.samples[self.samples.len() - FFT_SIZE..], &mut self.spec);
        let bin_hz = rate / FFT_SIZE as f32;
        let points: Vec<Pos2> = self
            .spec
            .iter()
            .enumerate()
            .skip((MIN_HZ / bin_hz).ceil() as usize)
            .map(|(k, v)| Pos2::new(x_of(k as f32 * bin_hz), y_of(*v)))
            .collect();
        painter.add(Shape::line(points, Stroke::new(1.8, TRACE)));

        let mut text = match peak(&self.spec, rate) {
            Some((hz, level)) => {
                painter.circle_stroke(Pos2::new(x_of(hz), y_of(level)), 4.0, Stroke::new(1.5, ACCENT));
                format!("Spitze {hz:.1} Hz   {level:.1} dBFS")
            }
            None => "Spitze: keine (Stille)".to_string(),
        };
        if let Some(pos) = hover.filter(|p| rect.contains(*p)) {
            let hz = x_to_freq((pos.x - rect.left()) / rect.width(), rate);
            let k = (hz / bin_hz).round() as usize;
            let level = self.spec[k.saturating_sub(1)..(k + 2).min(self.spec.len())].iter().fold(FLOOR_DB, |m, v| m.max(*v));
            painter.vline(pos.x, rect.y_range(), Stroke::new(1.0, INK.gamma_multiply(0.5)));
            text = format!("Cursor {hz:.1} Hz   {level:.1} dBFS   |   {text}");
        }
        text
    }
}
