//! Kostenmessung auf dem Desktop. Aus den Zahlen folgt KEINE Aussage über Hardware
//! (docs/design.md, Abschnitt 2): sie gelten nur für diesen Rechner und diesen Build.

use crate::render_with_sample;
use crate::SecEvent;
use ergr_dsp_core::engine::EventKind;
use ergr_dsp_core::grain::SampleView;
use ergr_dsp_core::params::{ExciteParams, GrainParams, MemoryParams, VoiceParams};
use ergr_dsp_core::voice::MonoVoice;
use std::time::Instant;

#[derive(Clone, Copy, Debug)]
pub struct BenchResult {
    pub sample_rate: f32,
    pub block: usize,
    pub audio_seconds: f32,
    /// Mit aktiven Grains gemessen (16 gleichzeitige Grains).
    pub grains: bool,
    /// Mit Gedächtnis gemessen (Rückführung auf voller Stärke).
    pub memory: bool,
    pub wall_seconds: f64,
    /// Audiodauer geteilt durch Rechenzeit; größer 1 heißt schneller als Echtzeit.
    pub realtime_factor: f64,
    pub ns_per_sample: f64,
    /// Größe der Stimme im Speicher (Stack/Struct), ohne Heap. Der DSP-Kern allokiert nicht.
    pub voice_bytes: usize,
    /// Größe des Gedächtnisrings auf dem Heap (wird einmal beim Anlegen reserviert).
    pub memory_heap_bytes: usize,
    /// Größter Betrag des gerenderten Signals (deterministisch; zeigt, dass die Messung wirklich klingt).
    pub peak: f32,
}

/// Schlechtester Fall des Resonators: 32 Moden, Rauschanregung, ständiges Neuanschlagen.
/// Mit `grains` zusätzlich 16 gleichzeitig klingende Grains (Dichte 100/s, 500 ms). Mit `memory` läuft die
/// Rückführung auf voller Stärke, ebenfalls mit 16 Gedächtnis-Grains (gleiche Grain-Parameter).
pub fn run(sample_rate: f32, block: usize, audio_seconds: f32, grains: bool, memory: bool) -> BenchResult {
    let params = VoiceParams {
        material: 1.0,
        brightness: 1.0,
        decay_s: 10.0,
        release_s: 5.0,
        level: 0.5,
        excite: ExciteParams { impulse: 1.0, noise: 1.0, noise_decay_ms: 500.0, noise_sustain: 0.5 },
        grains: if grains {
            GrainParams { level: 1.0, density: 100.0, size_ms: 500.0, jitter: 0.5, ..GrainParams::DEFAULT }
        } else {
            GrainParams { density: 100.0, size_ms: 500.0, jitter: 0.5, ..GrainParams::DEFAULT }
        },
        memory: MemoryParams { amount: if memory { 1.0 } else { 0.0 }, order: 0.5, ..MemoryParams::DEFAULT },
        ..VoiceParams::default()
    };
    let data: Vec<f32> = (0..(sample_rate as usize * 2)).map(|i| ((i * 7919) % 2001) as f32 / 1000.0 - 1.0).collect();
    let view = SampleView { data: &data, sample_rate, generation: 1 };
    let mut events = Vec::new();
    let mut t = 0.0f32;
    let mut n = 0u32;
    while t < audio_seconds {
        events.push(SecEvent { seconds: t, kind: EventKind::NoteOn { note: 36 + (n % 12) as u8, velocity: 1.0 } });
        t += 0.25;
        n += 1;
    }
    let start = Instant::now();
    let out = render_with_sample(&params, &events, &view, audio_seconds, sample_rate, block, 1);
    let wall = start.elapsed().as_secs_f64();
    std::hint::black_box(&out);
    let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let samples = out.len() as f64;
    BenchResult {
        sample_rate,
        block,
        audio_seconds,
        grains,
        memory,
        wall_seconds: wall,
        realtime_factor: audio_seconds as f64 / wall,
        ns_per_sample: wall * 1e9 / samples,
        voice_bytes: std::mem::size_of::<MonoVoice>(),
        memory_heap_bytes: MonoVoice::new(sample_rate, 1).memory_heap_bytes(),
        peak,
    }
}
