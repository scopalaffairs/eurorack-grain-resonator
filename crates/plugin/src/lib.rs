//! Eurorack Grain Resonator: VST3-Plugin. Die Logik liegt in host-unabhängigen Modulen; diese Datei ist
//! nur die dünne nice-plug-Schicht (docs/design.md, Abschnitt 16.2).

pub mod core;
pub mod editor;
pub mod host_frame;
pub mod loader;
pub mod mailbox;
pub mod params;
pub mod presets;
pub mod samples;
pub mod scope;
pub mod scope_view;
pub mod ui;

use crate::core::{ClearFlag, HostEvent, HostEventKind, PluginCore};
use crate::editor::{ErgrEditor, WINDOW_SIZE};
use crate::host_frame::{FrameEditor, HostLink};
use crate::mailbox::Mailbox;
use crate::params::ErgrParams;
use crate::scope::ScopeRing;
use ergr_dsp_core::patch::Probe;
use nice_plug::prelude::*;
use nice_plug_egui::{create_egui_editor, EguiEditorState, EguiNiceSettings, RepaintNotifier};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, PoisonError};

/// Fester Seed für den Zufallsstrom der Stimme.
const SEED: u64 = 1;

/// Hintergrundaufgaben des Plugins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// Die gespeicherte Auswahl laden und im Briefkasten veröffentlichen.
    LoadChoice,
}

pub struct ErgrPlugin {
    params: Arc<ErgrParams>,
    mailbox: Arc<Mailbox>,
    core: Option<PluginCore>,
    /// Samplerate als Bits eines `f32`, für den Hintergrundthread.
    sample_rate: Arc<AtomicU32>,
    sample_dir: Option<PathBuf>,
    /// Hash der zuletzt zum Laden angestoßenen Auswahl (gemeinsam mit dem Fenster).
    choice_hash: Arc<AtomicU64>,
    /// „Gedächtnis leeren“ aus dem Fenster (siehe `ClearFlag`).
    clear: ClearFlag,
    /// Messpunkt zum Fenster (siehe `scope`).
    scope: Arc<ScopeRing>,
    editor_state: Arc<EguiEditorState>,
    repaint_notifier: RepaintNotifier,
}

impl Default for ErgrPlugin {
    fn default() -> Self {
        Self {
            params: Arc::new(ErgrParams::default()),
            mailbox: Arc::new(Mailbox::new()),
            core: None,
            sample_rate: Arc::new(AtomicU32::new(48_000.0f32.to_bits())),
            sample_dir: samples::samples_dir(),
            choice_hash: Arc::new(AtomicU64::new(0)),
            clear: ClearFlag::default(),
            scope: Arc::new(ScopeRing::new()),
            editor_state: EguiEditorState::from_size(WINDOW_SIZE, ui::layout::START_ZOOM),
            repaint_notifier: RepaintNotifier::new(),
        }
    }
}

fn map_event(event: PluginNoteEvent<ErgrPlugin>) -> Option<HostEvent> {
    match event {
        NoteEvent::NoteOn { timing, key, velocity, .. } => {
            Some(HostEvent { timing, kind: HostEventKind::NoteOn { note: key.number_or_middle_c(), velocity } })
        }
        NoteEvent::NoteOff { timing, key, .. } => {
            Some(HostEvent { timing, kind: HostEventKind::NoteOff { note: key.number_or_middle_c() } })
        }
        _ => None,
    }
}

impl Plugin for ErgrPlugin {
    const NAME: &'static str = "Eurorack Grain Resonator";
    const VENDOR: &'static str = "Eurorack Grain Resonator";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    // VST3 liefert CC-Ereignisse nur über `MidiCCs` und legt dafür über 2000 versteckte Parameter an;
    // das Plugin braucht nur Noten (docs/design.md, Abschnitt 16.5).
    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type Editor = FrameEditor;
    type SysExMessage = ();
    type BackgroundTask = Task;

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        let mut editor = ErgrEditor::new(
            self.params.clone(),
            self.mailbox.clone(),
            self.sample_dir.clone(),
            self.choice_hash.clone(),
            async_executor,
            self.clear.clone(),
            self.scope.clone(),
        );
        let link = HostLink::default();
        editor.set_host_link(link.clone());
        let inner = create_egui_editor(self.editor_state.clone(), self.repaint_notifier.clone(), EguiNiceSettings::new(), editor)?;
        Some(FrameEditor::new(inner, self.editor_state.clone(), link))
    }

    fn task_executor(&mut self) -> TaskExecutor<Self> {
        let params = self.params.clone();
        let mailbox = self.mailbox.clone();
        let rate = self.sample_rate.clone();
        let dir = self.sample_dir.clone();
        Box::new(move |task| match task {
            Task::LoadChoice => {
                let rate = f32::from_bits(rate.load(Ordering::Relaxed));
                loader::load_into_mailbox(&params, dir.as_deref(), rate, &mailbox);
            }
        })
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        let rate = buffer_config.sample_rate;
        self.sample_rate.store(rate.to_bits(), Ordering::Relaxed);
        self.core = Some(PluginCore::new(rate, SEED, self.mailbox.clone()).with_scope(self.scope.clone(), buffer_config.max_buffer_size as usize));
        // Das gespeicherte Sample ist vor dem ersten Ton bereit (synchron, auch beim Offline-Export).
        let choice = self.params.sample_choice.lock().unwrap_or_else(PoisonError::into_inner).clone();
        self.choice_hash.store(samples::choice_hash(&choice), Ordering::Relaxed);
        context.execute(Task::LoadChoice);
        true
    }

    fn deactivate(&mut self) {
        self.core = None;
    }

    fn reset(&mut self) {
        if let Some(core) = self.core.as_mut() {
            core.reset();
        }
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        // Hat ein geladener Zustand die Auswahl geändert, ohne dass das Fenster beteiligt war?
        if let Ok(choice) = self.params.sample_choice.try_lock() {
            let hash = samples::choice_hash(&choice);
            if self.choice_hash.swap(hash, Ordering::Relaxed) != hash {
                context.execute_background(Task::LoadChoice);
            }
        }
        let Some(core) = self.core.as_mut() else {
            return ProcessStatus::Normal;
        };
        core.set_params(&self.params.voice_params());
        core.set_probe(Probe::from_index(self.params.probe.load(Ordering::Relaxed)));
        core.apply_clear(&self.clear);

        let channels = buffer.as_slice();
        if channels.len() < 2 {
            return ProcessStatus::Normal;
        }
        let (first, rest) = channels.split_at_mut(1);
        let events = std::iter::from_fn(|| loop {
            let event = context.next_event()?;
            if let Some(mapped) = map_event(event) {
                return Some(mapped);
            }
        });
        core.process(events, &mut *first[0], &mut *rest[0]);
        ProcessStatus::KeepAlive
    }
}

impl Vst3Plugin for ErgrPlugin {
    const VST3_CLASS_ID: [u8; 16] = *b"ErgrGrainReson01";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

nice_export_vst3!(ErgrPlugin);
