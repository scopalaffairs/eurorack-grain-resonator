//! Host-unabhängiger Kern des Plugins: Engine, Briefkasten, sample-genaue Ereignisse, Stereoausgabe
//! (docs/design.md, Abschnitte 16.4 und 16.5).

use crate::mailbox::{LoadedSample, Mailbox};
use crate::scope::ScopeRing;
use ergr_dsp_core::engine::{Engine, EventKind, TimedEvent};
use ergr_dsp_core::grain::SampleView;
use ergr_dsp_core::params::VoiceParams;
use ergr_dsp_core::patch::Probe;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HostEventKind {
    NoteOn { note: u8, velocity: f32 },
    NoteOff { note: u8 },
    AllSoundOff,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HostEvent {
    /// Sampleposition im Block.
    pub timing: u32,
    pub kind: HostEventKind,
}

/// Schalter „Gedächtnis leeren“: das Fenster setzt ihn, der Audiothread holt ihn einmal pro Block ab
/// (`swap`, ohne Sperre und ohne Allokation). Kopien teilen sich denselben Zustand.
#[derive(Clone, Debug, Default)]
pub struct ClearFlag(Arc<AtomicBool>);

impl ClearFlag {
    pub fn request(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Liefert `true`, wenn seit dem letzten Abholen angefordert wurde, und setzt zurück.
    pub fn take(&self) -> bool {
        self.0.swap(false, Ordering::Relaxed)
    }
}

/// Messpunkt und Weg zum Fenster (docs/design.md, Abschnitt 23.3).
struct ScopeTap {
    ring: Arc<ScopeRing>,
    probe: Probe,
    /// Zwischenpuffer, in `with_scope` angelegt; längere Blöcke werden in Stücken dieser Länge verarbeitet.
    scratch: Vec<f32>,
}

pub struct PluginCore {
    engine: Engine,
    mailbox: Arc<Mailbox>,
    sample: Option<Arc<LoadedSample>>,
    sample_rate: f32,
    scope: Option<ScopeTap>,
}

/// Rendert `out`; mit Messpunkt in Stücken des Zwischenpuffers und danach in den Ring.
fn render_span(engine: &mut Engine, scope: &mut Option<ScopeTap>, view: &SampleView<'_>, out: &mut [f32]) {
    match scope {
        None => engine.process(&[], view, out),
        Some(tap) => {
            for chunk in out.chunks_mut(tap.scratch.len()) {
                let n = chunk.len();
                engine.process_tapped(&[], view, chunk, tap.probe, &mut tap.scratch[..n]);
                tap.ring.push(tap.probe.index(), &tap.scratch[..n]);
            }
        }
    }
}

impl PluginCore {
    pub fn new(sample_rate: f32, seed: u64, mailbox: Arc<Mailbox>) -> Self {
        Self { engine: Engine::new(sample_rate, seed), mailbox, sample: None, sample_rate, scope: None }
    }

    /// Schaltet den Messpunkt zum Fenster ein. `max_block` ist die größte Blockgröße des Hosts (der Zwischenpuffer
    /// wird hier angelegt, nie im Audiopfad); größere Blöcke werden in Stücken verarbeitet.
    pub fn with_scope(mut self, ring: Arc<ScopeRing>, max_block: usize) -> Self {
        ring.set_rate(self.sample_rate);
        self.scope = Some(ScopeTap { ring, probe: Probe::Out, scratch: vec![0.0; max_block.max(1)] });
        self
    }

    /// Wählt den Messpunkt (einmal pro Block aufrufen).
    pub fn set_probe(&mut self, probe: Probe) {
        if let Some(tap) = self.scope.as_mut() {
            tap.probe = probe;
        }
    }

    pub fn set_params(&mut self, params: &VoiceParams) {
        self.engine.set_params(params);
    }

    /// Leert das Klanggedächtnis; Resonator und Sample-Grains laufen weiter.
    pub fn clear_memory(&mut self) {
        self.engine.clear_memory();
    }

    /// Leert das Gedächtnis, wenn das Fenster es angefordert hat. Einmal pro Block aufrufen.
    pub fn apply_clear(&mut self, flag: &ClearFlag) {
        if flag.take() {
            self.engine.clear_memory();
        }
    }

    /// Anzahl der seit dem Leeren aufgenommenen Samples (für Tests und eine spätere Anzeige).
    pub fn memory_written(&self) -> u64 {
        self.engine.memory_written()
    }

    /// Stimme, Zufallsstrom und Gedächtnis zurücksetzen (Host-Reset, Deaktivierung).
    pub fn reset(&mut self) {
        self.engine.reset();
    }

    /// Rendert einen Block in `left` und kopiert ihn nach `right`. Allokiert nicht und blockiert nicht.
    /// `events` sollen nach `timing` sortiert sein; Ereignisse außerhalb des Blocks wirken am Blockende,
    /// unsortierte nie vor der aktuellen Position.
    pub fn process(&mut self, events: impl Iterator<Item = HostEvent>, left: &mut [f32], right: &mut [f32]) {
        let len = left.len().min(right.len());
        let have = self.sample.as_ref().map_or(0, |s| s.generation);
        if let Some(newer) = self.mailbox.try_take(have) {
            // Der alte Verweis ist hier nie der letzte: der Briefkasten behält die Vorgänger.
            self.sample = Some(newer);
        }
        let (data, generation): (&[f32], u32) = match &self.sample {
            Some(s) => (&s.data, s.generation),
            None => (&[], 0),
        };
        let view = SampleView { data, sample_rate: self.sample_rate, generation };

        let mut pos = 0usize;
        for event in events {
            // Liegt ein Ereignis vor `pos` (unsortiert), wirkt es sofort an der aktuellen Position.
            let at = (event.timing as usize).min(len);
            if at > pos {
                render_span(&mut self.engine, &mut self.scope, &view, &mut left[pos..at]);
                pos = at;
            }
            let kind = match event.kind {
                HostEventKind::NoteOn { note, velocity } => EventKind::NoteOn { note, velocity },
                HostEventKind::NoteOff { note } => EventKind::NoteOff { note },
                HostEventKind::AllSoundOff => EventKind::AllSoundOff,
            };
            // Ein Ereignis auf einem leeren Stück wirkt sofort; gerendert wird danach weiter.
            self.engine.process(&[TimedEvent { offset: 0, kind }], &view, &mut left[pos..pos]);
        }
        if pos < len {
            render_span(&mut self.engine, &mut self.scope, &view, &mut left[pos..len]);
        }
        right[..len].copy_from_slice(&left[..len]);
    }
}
