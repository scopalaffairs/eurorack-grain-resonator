//! Offline-Renderer: reproduzierbare Hörvergleiche und Messungen mit dem DSP-Kern.
//! Dieselbe `Engine::process`-Funktion wie später im Plugin (docs/design.md, Abschnitt 3).

pub mod bench;
pub mod presets;
pub mod scene;
pub mod wav;

use ergr_dsp_core::engine::{Engine, EventKind, TimedEvent};
use ergr_dsp_core::grain::SampleView;
use ergr_dsp_core::params::VoiceParams;

/// Ereignis mit Zeit in Sekunden.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SecEvent {
    pub seconds: f32,
    pub kind: EventKind,
}

/// Rendert `seconds` Sekunden in Blöcken der Länge `block` und verteilt die Ereignisse sample-genau.
pub fn render(
    params: &VoiceParams,
    events: &[SecEvent],
    seconds: f32,
    sample_rate: f32,
    block: usize,
    seed: u64,
) -> Vec<f32> {
    render_with_sample(params, events, &SampleView::EMPTY, seconds, sample_rate, block, seed)
}

/// Wie `render`, mit einem Sample für die Grains.
pub fn render_with_sample(
    params: &VoiceParams,
    events: &[SecEvent],
    sample: &SampleView<'_>,
    seconds: f32,
    sample_rate: f32,
    block: usize,
    seed: u64,
) -> Vec<f32> {
    let mut engine = Engine::new(sample_rate, seed);
    engine.set_params(params);
    render_engine(&mut engine, events, sample, seconds, sample_rate, block)
}

/// Rendert mit einer vorhandenen Engine; der Aufrufer kann danach ihren Zustand (etwa `is_silent`) lesen.
pub fn render_engine(
    engine: &mut Engine,
    events: &[SecEvent],
    sample: &SampleView<'_>,
    seconds: f32,
    sample_rate: f32,
    block: usize,
) -> Vec<f32> {
    let block = block.max(1);
    let total = (seconds * sample_rate) as usize;
    let abs: Vec<(usize, EventKind)> = events
        .iter()
        .map(|e| (((e.seconds * sample_rate) as usize), e.kind))
        .collect();
    let mut out = vec![0.0f32; total];
    let mut start = 0;
    while start < total {
        let end = (start + block).min(total);
        let local: Vec<TimedEvent> = abs
            .iter()
            .filter(|(at, _)| *at >= start && *at < end)
            .map(|(at, kind)| TimedEvent { offset: (*at - start) as u32, kind: *kind })
            .collect();
        engine.process(&local, sample, &mut out[start..end]);
        start = end;
    }
    out
}
