//! Mono-Engine: Ereignisse sample-genau auf Blöcke verteilen.
//! Teilmenge von `Engine::process` aus docs/design.md, Abschnitt 5 (noch ohne Sample/Telemetrie).

use crate::grain::SampleView;
use crate::params::VoiceParams;
use crate::patch::Probe;
use crate::voice::MonoVoice;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventKind {
    NoteOn { note: u8, velocity: f32 },
    NoteOff { note: u8 },
    AllSoundOff,
    /// Leert das Klanggedächtnis (Resonator und Sample-Grains laufen weiter).
    ClearMemory,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimedEvent {
    /// Sampleposition innerhalb des Blocks. Werte ≥ Blocklänge wirken am Blockende.
    pub offset: u32,
    pub kind: EventKind,
}

#[derive(Clone, Debug)]
pub struct Engine {
    voice: MonoVoice,
}

impl Engine {
    pub fn new(sample_rate: f32, seed: u64) -> Self {
        Self {
            voice: MonoVoice::new(sample_rate, seed),
        }
    }

    pub fn set_params(&mut self, params: &VoiceParams) {
        self.voice.set_params(params);
    }

    pub fn reset(&mut self) {
        self.voice.reset();
    }

    /// Leert das Klanggedächtnis sofort.
    pub fn clear_memory(&mut self) {
        self.voice.clear_memory();
    }

    /// Anzahl der seit dem Anlegen oder dem letzten Leeren aufgenommenen Samples.
    pub fn memory_written(&self) -> u64 {
        self.voice.memory_written()
    }

    pub fn is_silent(&self) -> bool {
        self.voice.is_silent()
    }

    /// Rendert einen Block. `sample` ist das Sample der Grains (leer: `&SampleView::EMPTY`).
    /// `events` gehören zu diesem Block und sind nach `offset` sortiert.
    /// Unsortierte Ereignisse werden in der angegebenen Reihenfolge angewendet, nie früher als
    /// das vorige. Allokiert nicht.
    pub fn process(&mut self, events: &[TimedEvent], sample: &SampleView<'_>, out: &mut [f32]) {
        self.process_inner(events, sample, out, None);
    }

    /// Wie `process`, und `tap` bekommt zusätzlich den Messpunkt `probe` (`Voice::render_tapped`). Der Klang ändert
    /// sich dadurch nicht. `tap` ist mindestens so lang wie `out`. Allokiert nicht.
    pub fn process_tapped(
        &mut self,
        events: &[TimedEvent],
        sample: &SampleView<'_>,
        out: &mut [f32],
        probe: Probe,
        tap: &mut [f32],
    ) {
        assert!(tap.len() >= out.len(), "der Messpunktpuffer ist kürzer als der Block");
        let n = out.len();
        self.process_inner(events, sample, out, Some((probe, &mut tap[..n])));
    }

    fn process_inner(
        &mut self,
        events: &[TimedEvent],
        sample: &SampleView<'_>,
        out: &mut [f32],
        mut tap: Option<(Probe, &mut [f32])>,
    ) {
        let len = out.len();
        let mut pos = 0usize;
        for event in events {
            let at = (event.offset as usize).min(len);
            if at > pos {
                self.render_part(sample, &mut out[pos..at], tap.as_mut(), pos, at);
                pos = at;
            }
            match event.kind {
                EventKind::NoteOn { note, velocity } => self.voice.note_on(note, velocity),
                EventKind::NoteOff { note } => self.voice.note_off(note),
                EventKind::AllSoundOff => self.voice.all_sound_off(),
                EventKind::ClearMemory => self.voice.clear_memory(),
            }
        }
        if pos < len {
            self.render_part(sample, &mut out[pos..], tap.as_mut(), pos, len);
        }
    }

    fn render_part(
        &mut self,
        sample: &SampleView<'_>,
        out: &mut [f32],
        tap: Option<&mut (Probe, &mut [f32])>,
        from: usize,
        to: usize,
    ) {
        match tap {
            Some((probe, t)) => self.voice.render_tapped(sample, out, *probe, &mut t[from..to]),
            None => self.voice.render(sample, out),
        }
    }
}
