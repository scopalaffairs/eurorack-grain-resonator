//! WEGWERF-SPIKE für Etappe 1 (docs/design.md, Abschnitt 11). Kein Klangkern, kein Panel.
//!
//! Geprüft werden: Laden in Live, MIDI, Parameterautomation, Projekt-Recall (Parameter, ein
//! kleines persistiertes Feld und ein 1-MiB-Blob als Stellvertreter für das spätere Sample).
//!
//! Recall-Probe: Schalter "Recall Probe" an -> Dauerton auf der zuletzt gespielten Note. Klingt er
//! nach Neuladen auf der gespielten Note (Standard wäre C2), ist `last_note` wiederhergestellt.
//! Klingt er als Sinus, ist auch der Blob intakt; bei fehlendem/beschädigtem Blob klingt er rau.

use nice_plug::context::gui::GuiContext;
use nice_plug::editor::dpi::LogicalSize;
use nice_plug::midi::Key;
use nice_plug::prelude::*;
use nice_plug_egui::{
    EguiEditor, EguiEditorState, EguiNiceSettings, NiceEguiApp, RepaintNotifier,
    create_egui_editor, widgets,
};
use std::f32::consts::TAU;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

const BLOB_LEN: usize = 262_144; // 1 MiB als f32
const DEFAULT_NOTE: u32 = 48; // C2, bewusst abweichend von üblichen Testnoten
const WINDOW_SIZE: LogicalSize<f32> = LogicalSize::new(320.0, 180.0);

/// Nur Fenster-Zustand. Alles Klangrelevante liegt in `SpikeParams`.
pub struct SpikeEditor {
    params: Arc<SpikeParams>,
    gui_ctx: Option<GuiContext>,
    dragging_probe: bool,
}

impl NiceEguiApp for SpikeEditor {
    fn build(
        &mut self,
        _egui_ctx: egui::Context,
        nice_gui_ctx: GuiContext,
        _frame: &mut nice_plug_egui::Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        self.gui_ctx = Some(nice_gui_ctx);
        Ok(())
    }

    /// Wird bei jedem Schließen aufgerufen. Das Fenster kann mehrfach geöffnet werden.
    fn editor_closed(&mut self) {
        self.gui_ctx = None;
        self.dragging_probe = false;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut nice_plug_egui::Frame) {
        let Some(ctx) = self.gui_ctx.as_ref() else {
            return;
        };
        let setter = ctx.param_setter();

        ui.add_space(6.0);
        ui.heading("ERGR Spike Nice");
        ui.separator();

        ui.label("Gain");
        ui.add(widgets::ParamSlider::for_param(&self.params.gain, &setter));

        let mut probe = self.params.probe.value();
        if ui.checkbox(&mut probe, "Recall Probe").changed() {
            setter.begin_set_parameter(&self.params.probe);
            setter.set_parameter(&self.params.probe, probe);
            setter.end_set_parameter(&self.params.probe);
        }

        ui.label(format!(
            "Letzte Note: {}",
            self.params.last_note.load(Ordering::Relaxed)
        ));
    }
}

/// Zustandsloser, deterministischer Wert für Blob-Index `i`, im Bereich [0, 1).
fn blob_value(i: usize) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B1) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x >> 8) as f32 / 16_777_216.0
}

fn blob_ok(blob: &[f32]) -> bool {
    blob.len() == BLOB_LEN
        && [0, BLOB_LEN / 2, BLOB_LEN - 1]
            .iter()
            .all(|&i| blob[i] == blob_value(i))
}

#[derive(Params)]
struct SpikeParams {
    #[id = "gain"]
    gain: FloatParam,

    #[id = "probe"]
    probe: BoolParam,

    /// Zuletzt gespielte MIDI-Note (persistiert).
    #[persist = "last_note"]
    last_note: AtomicU32,

    /// Stellvertreter für Sampledaten (persistiert, 1 MiB).
    #[persist = "blob"]
    blob: Mutex<Vec<f32>>,
}

impl Default for SpikeParams {
    fn default() -> Self {
        Self {
            gain: FloatParam::new(
                "Gain",
                -12.0,
                FloatRange::Linear {
                    min: -30.0,
                    max: 0.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(3.0))
            .with_step_size(0.01)
            .with_unit(" dB"),
            probe: BoolParam::new("Recall Probe", false),
            last_note: AtomicU32::new(DEFAULT_NOTE),
            blob: Mutex::new(Vec::new()),
        }
    }
}

pub struct SpikeNice {
    params: Arc<SpikeParams>,
    sample_rate: f32,
    note_phase: f32,
    drone_phase: f32,
    key: Option<u8>,
    note_freq: f32,
    note_gain: Smoother<f32>,
    drone_gain: Smoother<f32>,
    blob_good: bool,
    editor_state: Arc<EguiEditorState>,
    repaint_notifier: RepaintNotifier,
    initial_editor: Option<SpikeEditor>,
}

impl Default for SpikeNice {
    fn default() -> Self {
        let params = Arc::new(SpikeParams::default());
        let initial_editor = SpikeEditor {
            params: params.clone(),
            gui_ctx: None,
            dragging_probe: false,
        };
        Self {
            params,
            editor_state: EguiEditorState::from_size(WINDOW_SIZE, 1.0),
            repaint_notifier: RepaintNotifier::new(),
            initial_editor: Some(initial_editor),
            sample_rate: 44_100.0,
            note_phase: 0.0,
            drone_phase: 0.0,
            key: None,
            note_freq: 440.0,
            note_gain: Smoother::new(SmoothingStyle::Linear(5.0)),
            drone_gain: Smoother::new(SmoothingStyle::Linear(20.0)),
            blob_good: false,
        }
    }
}

/// Sinus bei `ok`, sonst deutlich hörbar rau (Rechteck), damit ein defekter Blob auffällt.
fn osc(phase: &mut f32, freq: f32, sample_rate: f32, ok: bool) -> f32 {
    let s = (*phase * TAU).sin();
    *phase += freq / sample_rate;
    if *phase >= 1.0 {
        *phase -= 1.0;
    }
    if ok { s } else { s.signum() * 0.5 }
}

impl Plugin for SpikeNice {
    const NAME: &'static str = "ERGR Spike Nice";
    const VENDOR: &'static str = "Eurorack Grain Resonator (Spike)";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type Editor = EguiEditor<SpikeEditor>;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        create_egui_editor(
            self.editor_state.clone(),
            self.repaint_notifier.clone(),
            EguiNiceSettings::new(),
            self.initial_editor.take()?,
        )
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.sample_rate = buffer_config.sample_rate;

        // Hauptthread: Allokation erlaubt. Nur füllen, wenn der Host noch keinen Zustand geliefert hat.
        let mut blob = self.params.blob.lock().unwrap();
        if blob.is_empty() {
            blob.extend((0..BLOB_LEN).map(blob_value));
        }
        self.blob_good = blob_ok(&blob);
        true
    }

    fn reset(&mut self) {
        self.note_phase = 0.0;
        self.drone_phase = 0.0;
        self.key = None;
        self.note_gain.reset(0.0);
        self.drone_gain.reset(0.0);
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        // Nach einem Zustandsladen schreibt der Wrapper direkt in `blob`; `reset()` wird nicht
        // aufgerufen. Darum hier pro Block prüfen, aber ohne zu blockieren.
        if let Ok(blob) = self.params.blob.try_lock() {
            self.blob_good = blob_ok(&blob);
        }

        let probe_on = self.params.probe.value();
        self.drone_gain
            .set_target(self.sample_rate, if probe_on { 0.4 } else { 0.0 });
        let drone_freq =
            util::midi_key_to_freq(self.params.last_note.load(Ordering::Relaxed) as u8);

        let mut next_event = context.next_event();
        for (sample_id, channel_samples) in buffer.iter_samples().enumerate() {
            while let Some(event) = next_event {
                if event.timing() > sample_id as u32 {
                    break;
                }
                match event {
                    NoteEvent::NoteOn { key, velocity, .. } => {
                        let n = key.number_or_middle_c();
                        self.key = Some(n);
                        self.note_freq = util::midi_key_to_freq(n);
                        self.params.last_note.store(n as u32, Ordering::Relaxed);
                        self.note_gain.set_target(self.sample_rate, velocity);
                    }
                    NoteEvent::NoteOff { key, .. }
                        if self.key.is_some_and(|n| key == Key::Number(n)) =>
                    {
                        self.note_gain.set_target(self.sample_rate, 0.0);
                    }
                    _ => (),
                }
                next_event = context.next_event();
            }

            let gain = util::db_to_gain_fast(self.params.gain.smoothed.next());
            let tone = osc(
                &mut self.note_phase,
                self.note_freq,
                self.sample_rate,
                true,
            ) * self.note_gain.next();
            let drone = osc(
                &mut self.drone_phase,
                drone_freq,
                self.sample_rate,
                self.blob_good,
            ) * self.drone_gain.next();

            for sample in channel_samples {
                *sample = (tone + drone) * gain;
            }
        }

        ProcessStatus::KeepAlive
    }
}

impl Vst3Plugin for SpikeNice {
    const VST3_CLASS_ID: [u8; 16] = *b"ErgSpikeNicePlug";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

nice_export_vst3!(SpikeNice);
