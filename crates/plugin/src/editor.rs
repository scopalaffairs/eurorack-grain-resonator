//! egui-Fenster (docs/design.md, Abschnitte 16.1, 18.3, 19.3 und 20.3): Presets, Signalweg-Leiste, Matrix,
//! Regler in Gruppen, Sample-Auswahl, Statuszeile.

use crate::core::ClearFlag;
use crate::host_frame::HostLink;
use crate::loader;
use crate::mailbox::Mailbox;
use crate::params::{values_from_voice, ErgrParams, OscWave};
use crate::presets::{
    choice, current_sound, list_user, load_user, presets_dir, save_user, sound, user_exists, valid_preset_name, FACTORY,
};
use crate::samples::{self, SampleChoice};
use crate::scope::ScopeRing;
use crate::scope_view::ScopeView;
use crate::ui::gestures::{end_all, end_stale, install_close_guard, CloseGuard, OpenGestures, UiHost};
use crate::ui::header::{header, status_line, HeaderAction, HeaderView, View};
use crate::ui::layout as ui_layout;
use crate::ui::layout::{rect, Region, ZoomTracker};
use crate::ui::modules::{exciter, grains, memory, oscillator, out, resonator, SourceAction, SourceView};
use crate::ui::palette::HOUSING;
use crate::ui::patchbay::PatchbayState;
use crate::ui::plate::chassis;
use crate::ui::routing::{patchbay_view, signal_matrix};
use crate::{ErgrPlugin, Task};
use ergr_dsp_core::patch::Patch;
use ergr_render::scene::{format_sound, Sound};
use nice_plug::context::gui::{AsyncExecutor, GuiContext, ParamSetter};
use nice_plug::editor::dpi::{LogicalSize, Size};
use nice_plug::prelude::*;
use nice_plug_egui::NiceEguiApp;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

/// Fenstergröße bei Zoom 1 (1400 × 840, siehe `ui::layout`); die Stufe 90 Prozent ist nur ein anderer Zoom.
pub const WINDOW_SIZE: LogicalSize<f32> = LogicalSize::new(ui_layout::REF_SIZE.x, ui_layout::REF_SIZE.y);

/// Zuletzt gewähltes Preset (nur Anzeige; gespeichert werden die Parameterwerte).
#[derive(Clone, Debug, PartialEq)]
enum PresetChoice {
    Factory(usize),
    User(String),
}

pub struct ErgrEditor {
    params: Arc<ErgrParams>,
    mailbox: Arc<Mailbox>,
    sample_dir: Option<PathBuf>,
    /// Gemeinsam mit dem Plugin: verhindert doppeltes Laden, wenn Fenster und `process` dieselbe Änderung sehen.
    choice_hash: Arc<AtomicU64>,
    executor: AsyncExecutor<ErgrPlugin>,
    /// Schalter „Gedächtnis leeren“, vom Audiothread einmal pro Block abgeholt.
    clear: ClearFlag,
    choices: Vec<SampleChoice>,
    gui_ctx: Option<GuiContext>,
    presets_dir: Option<PathBuf>,
    user_presets: Vec<String>,
    preset: Option<PresetChoice>,
    /// Eingabefeld für den Namen beim Speichern.
    preset_name: String,
    /// Erfolg oder Fehler der letzten Preset-Aktion.
    preset_message: String,
    /// Oszilloskop als Streifen unten (docs/design.md, Abschnitt 23).
    scope: ScopeView,
    /// Name, der schon existiert und auf die Antwort „Überschreiben“ wartet.
    confirm_overwrite: Option<String>,
    /// Offene Gesten der Regler; das Fenster beendet sie beim Schließen (`ui::gestures`).
    open: Arc<OpenGestures>,
    view: View,
    patchbay: PatchbayState,
    /// Größenwunsch und tatsächliche Fenstergröße (`ui::layout::ZoomTracker`).
    zoom: ZoomTracker,
    /// Meldung zu einem Größenwunsch, den der Host nicht erfüllt hat.
    zoom_message: String,
    /// Das Speichern ist im letzten Bild gelungen: der Dialog schließt sich.
    just_saved: bool,
    /// Der Zoom im letzten Bild, um eine Änderung zu bemerken (egui setzt ihn erst am Anfang des nächsten Durchlaufs).
    seen_zoom: Option<f32>,
    /// Der Ladezustand der Quelle im letzten Bild: eine Änderung ersetzt ältere Meldungen.
    last_source_status: String,
    /// Weg zum Host, um den Rahmen nach einem Größenwechsel nachzuziehen (`host_frame`).
    host: HostLink,
}

impl ErgrEditor {
    pub fn new(
        params: Arc<ErgrParams>,
        mailbox: Arc<Mailbox>,
        sample_dir: Option<PathBuf>,
        choice_hash: Arc<AtomicU64>,
        executor: AsyncExecutor<ErgrPlugin>,
        clear: ClearFlag,
        scope: Arc<ScopeRing>,
    ) -> Self {
        let choices = samples::all_choices(sample_dir.as_deref());
        let presets_dir = presets_dir();
        let user_presets = presets_dir.as_deref().map(list_user).unwrap_or_default();
        Self {
            params,
            mailbox,
            sample_dir,
            choice_hash,
            executor,
            clear,
            choices,
            gui_ctx: None,
            presets_dir,
            user_presets,
            preset: None,
            preset_name: String::new(),
            preset_message: String::new(),
            scope: ScopeView::new(scope),
            confirm_overwrite: None,
            open: Arc::new(OpenGestures::default()),
            view: View::Instrument,
            patchbay: PatchbayState::default(),
            zoom: ZoomTracker::new(ui_layout::START_ZOOM),
            zoom_message: String::new(),
            just_saved: false,
            seen_zoom: None,
            last_source_status: String::new(),
            host: HostLink::default(),
        }
    }

    /// Der Weg, auf dem das Fenster dem Host einen Größenwechsel ankündigt (leer, bis der Host Rückrufe gibt).
    pub fn set_host_link(&mut self, host: HostLink) {
        self.host = host;
    }

    /// Verbindet den Editor mit einem Host-Kontext, ohne ein Fenster zu öffnen (für Tests und die Vorschau).
    pub fn attach(&mut self, ctx: GuiContext) {
        self.gui_ctx = Some(ctx);
    }

    /// Wechselt die Ansicht (für Tests und die Vorschau; im Fenster geschieht das über die Tasten im Kopf).
    pub fn set_view(&mut self, view: View) {
        self.view = view;
    }

    /// Alles, was beim Öffnen eines Fensters geschieht: Host-Kontext verbinden und den Wächter an den egui-Kontext
    /// hängen, der beim Schließen jede offene Geste beendet (nice-plug-egui ruft `editor_closed` nie auf).
    pub fn open_window(&mut self, egui_ctx: &egui::Context, gui_ctx: GuiContext) {
        install_close_guard(egui_ctx, CloseGuard::new(gui_ctx.clone(), self.params.clone(), self.open.clone()));
        self.attach(gui_ctx);
    }

    /// Was die Statuszeile zeigt: zuerst die Meldung der letzten Preset-Aktion oder Größenänderung, sonst der
    /// Ladezustand der Quelle.
    fn status_text(&self) -> String {
        [self.preset_message.clone(), self.zoom_message.clone(), self.mailbox.status()].into_iter().find(|m| !m.is_empty()).unwrap_or_default()
    }

    fn current_choice(&self) -> String {
        self.params.sample_choice.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn select(&self, encoded: String) {
        loader::select_choice(&self.params, &self.choice_hash, encoded, || self.executor.execute_background(Task::LoadChoice));
    }

    fn refresh(&mut self) {
        self.choices = samples::all_choices(self.sample_dir.as_deref());
    }

    fn refresh_presets(&mut self) {
        self.user_presets = self.presets_dir.as_deref().map(list_user).unwrap_or_default();
    }

    fn apply_factory(&self, setter: &ParamSetter, index: usize) -> Result<(), String> {
        let preset = FACTORY.get(index).ok_or_else(|| "unbekanntes Preset".to_string())?;
        let sound = sound(preset).map_err(|e| format!("Preset {}: {e}", preset.name))?;
        self.apply_sound(setter, &sound);
        Ok(())
    }

    fn apply_user(&self, setter: &ParamSetter, name: &str) -> Result<(), String> {
        let dir = self.presets_dir.as_deref().ok_or_else(|| "kein Preset-Ordner verfügbar (HOME fehlt)".to_string())?;
        let sound = load_user(dir, name)?;
        self.apply_sound(setter, &sound);
        Ok(())
    }

    fn finish_pick(&mut self, result: Result<(), String>, picked: PresetChoice) {
        match result {
            Ok(()) => {
                self.preset = Some(picked);
                self.preset_message.clear();
            }
            Err(e) => self.preset_message = e,
        }
    }

    /// Speichert den aktuellen Klang; gibt es den Namen schon, wartet das Fenster auf „Überschreiben“.
    fn save_preset(&mut self) {
        let name = match valid_preset_name(&self.preset_name) {
            Ok(n) => n,
            Err(e) => {
                self.preset_message = e;
                return;
            }
        };
        match self.presets_dir.as_deref() {
            None => self.preset_message = "kein Preset-Ordner verfügbar (HOME fehlt)".to_string(),
            Some(dir) if user_exists(dir, &name) => {
                self.confirm_overwrite = Some(name);
                self.preset_message.clear();
            }
            Some(_) => self.write_preset(&name),
        }
    }

    fn write_preset(&mut self, name: &str) {
        let Some(dir) = self.presets_dir.clone() else {
            self.preset_message = "kein Preset-Ordner verfügbar (HOME fehlt)".to_string();
            return;
        };
        let sound = current_sound(&self.params.values(), &self.current_choice());
        match format_sound(&sound).and_then(|text| save_user(&dir, name, &text)) {
            Ok(()) => {
                self.refresh_presets();
                self.preset = Some(PresetChoice::User(name.to_string()));
                self.preset_message = format!("„{name}“ gespeichert");
                self.just_saved = true;
            }
            Err(e) => self.preset_message = format!("Speichern fehlgeschlagen: {e}"),
        }
        self.confirm_overwrite = None;
    }

    fn open_presets_folder(&mut self) {
        let result = match &self.presets_dir {
            None => Err("kein Preset-Ordner verfügbar (HOME fehlt)".to_string()),
            Some(dir) => samples::ensure_dir(dir)
                .map_err(|e| format!("{}: {e}", dir.display()))
                .and_then(|_| open_in_file_manager(dir)),
        };
        if let Err(error) = result {
            self.preset_message = format!("Ordner konnte nicht geöffnet werden: {error}");
        }
    }

    /// Setzt alle Klangparameter, die Matrix und die Grain-Quelle auf einen Klang (docs/design.md, 19.3 und 20.3).
    pub fn apply_sound(&self, setter: &ParamSetter, sound: &Sound) {
        let v = values_from_voice(&sound.voice);
        let p = &self.params;
        set(setter, &p.material, v.material);
        set(setter, &p.brightness, v.brightness);
        set(setter, &p.decay, v.decay_s);
        set(setter, &p.release, v.release_s);
        set(setter, &p.tune, v.tune_semitones);
        set(setter, &p.level, v.level);
        set(setter, &p.impulse, v.impulse);
        set(setter, &p.noise, v.noise);
        set(setter, &p.noise_decay, v.noise_decay_ms);
        set(setter, &p.noise_sustain, v.noise_sustain);
        set(setter, &p.grain_level, v.grain_level);
        set(setter, &p.grain_position, v.grain_position);
        set(setter, &p.grain_size, v.grain_size_ms);
        set(setter, &p.grain_density, v.grain_density);
        set(setter, &p.grain_jitter, v.grain_jitter);
        set(setter, &p.grain_rate, v.grain_rate_semitones);
        set(setter, &p.grain_key_follow, v.grain_key_follow);
        set(setter, &p.grain_root, v.grain_root_note);
        set(setter, &p.memory, v.memory_amount);
        set(setter, &p.order, v.memory_order);
        set(setter, &p.freeze, v.memory_freeze);
        set(setter, &p.memory_time, v.memory_time_s);
        set(setter, &p.exc_on, v.exc_on);
        set(setter, &p.osc_on, v.osc_on);
        set(setter, &p.grn_on, v.grn_on);
        set(setter, &p.mem_on, v.mem_on);
        set(setter, &p.res_on, v.res_on);
        set(setter, &p.osc_wave, OscWave::from(v.osc_wave));
        set(setter, &p.osc_level, v.osc_level);
        set(setter, &p.osc_tune, v.osc_tune_semitones);
        p.patch.store(v.patch, Ordering::Relaxed);
        self.select(choice(sound));
    }

    fn open_folder(&self) {
        let result = match &self.sample_dir {
            None => Err("kein Sample-Ordner verfügbar (HOME fehlt)".to_string()),
            Some(dir) => samples::ensure_dir(dir)
                .map_err(|e| format!("{}: {e}", dir.display()))
                .and_then(|_| open_in_file_manager(dir)),
        };
        if let Err(error) = result {
            self.mailbox.set_status(format!("Ordner konnte nicht geöffnet werden: {error}"));
        }
    }
}

#[cfg(target_os = "macos")]
fn open_in_file_manager(dir: &std::path::Path) -> Result<(), String> {
    std::process::Command::new("open").arg(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(not(target_os = "macos"))]
fn open_in_file_manager(_dir: &std::path::Path) -> Result<(), String> {
    Err("nur unter macOS umgesetzt".to_string())
}

/// Setzt einen Parameter über den Host (begin, set, end), damit Automation und Rückgängig ihn sehen.
fn set<P: Param>(setter: &ParamSetter, param: &P, value: P::Plain) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

impl NiceEguiApp for ErgrEditor {
    fn build(
        &mut self,
        egui_ctx: egui::Context,
        nice_gui_ctx: GuiContext,
        _frame: &mut nice_plug_egui::Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        self.open_window(&egui_ctx, nice_gui_ctx);
        self.refresh();
        self.refresh_presets();
        Ok(())
    }

    /// nice-plug-egui 0.5.1 ruft das nie auf; der `CloseGuard` beendet die Gesten dann beim Freigeben des Fensters.
    /// Ein künftiger Aufruf soll dasselbe tun.
    fn editor_closed(&mut self) {
        if let Some(ctx) = self.gui_ctx.take() {
            end_all(&self.open, &self.params, &ctx.param_setter());
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut nice_plug_egui::Frame) {
        self.show(ui);
    }
}

impl ErgrEditor {
    /// Zeichnet das ganze Fenster. Ohne `Frame` (den nur ein echtes Fenster erzeugt), damit Tests und die Vorschau es aufrufen können.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let Some(gui) = self.gui_ctx.clone() else {
            return;
        };
        let setter = gui.param_setter();
        let p = Arc::clone(&self.params);
        let now = Duration::from_secs_f64(ui.input(|i| i.time));
        self.open.begin_frame();

        // egui-baseview rechnet bei jeder Zoomänderung „bisherige Punktgröße mal neuer Zoom“ als neue Fenstergröße. Das
        // stimmt nach einem erfüllten Wunsch, aber nicht nach einer Korrektur (abgelehntes Wachsen ergäbe 1134 × 680,
        // abgelehntes Schrumpfen 1555 × 933). Im Bild, in dem der neue Zoom gilt, bitten wir deshalb ausdrücklich um die
        // Layoutgröße mal Zoom; egui-baseview rechnet `InnerSize` mit dem neuen Zoom.
        let zoom_now = ui.ctx().zoom_factor();
        if self.seen_zoom.is_some_and(|before| (before - zoom_now).abs() > 1e-4) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::InnerSize(ui_layout::REF_SIZE));
            // Baseview ändert das Fenster, ohne den Host zu fragen; Live behielte sonst den alten Rahmen.
            let (width, height) = ui_layout::window_size(zoom_now);
            let scale = ui.ctx().native_pixels_per_point().unwrap_or(1.0) as f64;
            self.host.request_resize(Size::Logical(LogicalSize::new(width as f64, height as f64)), scale);
        }
        self.seen_zoom = Some(zoom_now);

        // Die neueste Meldung gewinnt: ändert sich der Ladezustand der Quelle, verschwinden ältere Meldungen der
        // Preset-Aktionen und des Größenwechsels, sonst verdeckten sie einen Ladefehler dauerhaft.
        let source_status = self.mailbox.status();
        if source_status != self.last_source_status {
            self.last_source_status = source_status;
            self.preset_message.clear();
            self.zoom_message.clear();
        }

        // Hat der Host den Größenwunsch nicht erfüllt, passt der Zoom sich dem tatsächlichen Fenster an.
        let window = ui.ctx().content_rect().size() * ui.ctx().zoom_factor();
        if let Some(fix) = self.zoom.settle(window, now) {
            let wanted = ui.ctx().zoom_factor();
            ui.ctx().set_zoom_factor(fix.zoom);
            self.zoom_message = format!(
                "Das Fenster ließ sich nicht auf {} % ändern, die Größe bleibt {} %.",
                (wanted * 100.0).round(),
                (fix.zoom * 100.0).round()
            );
        }

        let host = UiHost { setter: &setter, open: &self.open };
        let patch = Patch::from_bits(p.patch.load(Ordering::Relaxed));
        let enabled = [p.exc_on.value(), p.osc_on.value(), p.grn_on.value(), p.mem_on.value(), p.res_on.value()];
        chassis(&ui.painter().clone(), ui.ctx().content_rect(), HOUSING);

        let mut source_action = None;
        let mut to_patchbay = false;
        match self.view {
            View::Instrument => {
                exciter(ui, &p, &host, patch);
                oscillator(ui, &p, &host, patch);
                let source = SourceView { choices: &self.choices, current: self.current_choice(), status: self.mailbox.status() };
                source_action = grains(ui, &p, &host, patch, &source);
                memory(ui, &p, &host, patch, &self.clear);
                resonator(ui, &p, &host, patch);
                out(ui, &p, &host);
            }
            View::Patchbay => patchbay_view(ui, &p.patch, &mut self.patchbay, enabled),
        }
        to_patchbay |= signal_matrix(ui, &p.patch, enabled);
        self.scope.show(ui, rect(Region::Monitor), &p);

        let shown = match &self.preset {
            None => "Preset".to_string(),
            Some(PresetChoice::Factory(i)) => FACTORY[*i].name.to_string(),
            Some(PresetChoice::User(name)) => name.clone(),
        };
        let factory: Vec<&'static str> = FACTORY.iter().map(|preset| preset.name).collect();
        let actions = header(
            ui,
            HeaderView {
                preset_label: shown,
                factory: &factory,
                user: &self.user_presets,
                zoom: ui.ctx().zoom_factor(),
                view: self.view,
                name: &mut self.preset_name,
                confirm_overwrite: self.confirm_overwrite.as_deref(),
                just_saved: self.just_saved,
            },
        );
        status_line(ui, rect(Region::Status), &self.status_text());
        self.just_saved = false;

        // Aktionen erst nach dem Zeichnen: der Setter leiht sich den Host-Kontext.
        if to_patchbay {
            self.view = View::Patchbay;
        }
        match source_action {
            Some(SourceAction::Pick(encoded)) => self.select(encoded),
            Some(SourceAction::OpenFolder) => self.open_folder(),
            Some(SourceAction::Refresh) => self.refresh(),
            None => {}
        }
        for action in actions {
            match action {
                HeaderAction::Factory(i) => {
                    let result = self.apply_factory(&setter, i);
                    self.finish_pick(result, PresetChoice::Factory(i));
                }
                HeaderAction::User(name) => {
                    let result = self.apply_user(&setter, &name);
                    self.finish_pick(result, PresetChoice::User(name));
                }
                HeaderAction::Save => self.save_preset(),
                HeaderAction::Overwrite => {
                    if let Some(name) = self.confirm_overwrite.take() {
                        self.write_preset(&name);
                    }
                }
                HeaderAction::CancelOverwrite => self.confirm_overwrite = None,
                HeaderAction::OpenPresetFolder => self.open_presets_folder(),
                HeaderAction::RefreshPresets => self.refresh_presets(),
                HeaderAction::SetSize(zoom) => {
                    self.zoom.request(zoom, now);
                    self.zoom_message.clear();
                    ui.ctx().set_zoom_factor(zoom);
                }
                HeaderAction::SetView(view) => self.view = view,
            }
        }
        end_stale(&self.open, &p, &setter, ui.input(|i| i.pointer.any_down()));
        if self.just_saved {
            ui.ctx().request_repaint();
        }
        // Die Statuszeile ändert sich im Hintergrund; ohne Eingabe würde egui sonst nicht neu zeichnen.
        ui.ctx().request_repaint_after(Duration::from_millis(250));
    }
}
