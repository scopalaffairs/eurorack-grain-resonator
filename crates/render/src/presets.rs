//! Drei kontrastierende Klänge für den Hörvergleich (PLAN.md, Etappe 2):
//! weich/tonal, gezupft, metallisch. Die Werte sind Startwerte für das Hören, keine Festlegung.

use crate::SecEvent;
use ergr_dsp_core::engine::EventKind;
use ergr_dsp_core::params::{ExciteParams, GrainParams, MemoryParams, VoiceParams};

pub struct Preset {
    pub name: &'static str,
    pub params: VoiceParams,
    pub events: Vec<SecEvent>,
    pub seconds: f32,
}

fn note(start: f32, length: f32, note: u8, velocity: f32) -> [SecEvent; 2] {
    [
        SecEvent { seconds: start, kind: EventKind::NoteOn { note, velocity } },
        SecEvent { seconds: start + length, kind: EventKind::NoteOff { note } },
    ]
}

pub fn soft_tonal() -> Preset {
    let params = VoiceParams {
        material: 0.15,
        brightness: 0.25,
        decay_s: 3.0,
        release_s: 0.8,
        tune_semitones: 0.0,
        level: 0.8,
        // Leiser Anschlag und ein gehaltener, sanfter Rauschanteil wie ein angestrichener Ton.
        excite: ExciteParams { impulse: 0.2, noise: 1.0, noise_decay_ms: 150.0, noise_sustain: 0.75 },
        grains: GrainParams::DEFAULT,
        memory: MemoryParams::DEFAULT,
        ..VoiceParams::default()
    };
    let mut events = Vec::new();
    for (i, n) in [48u8, 55, 52, 48].iter().enumerate() {
        events.extend(note(i as f32 * 2.0, 1.8, *n, 0.8));
    }
    Preset { name: "soft_tonal", params, events, seconds: 9.5 }
}

pub fn plucked() -> Preset {
    let params = VoiceParams {
        material: 0.0,
        brightness: 0.7,
        decay_s: 1.2,
        release_s: 0.15,
        tune_semitones: 0.0,
        level: 0.6,
        excite: ExciteParams { impulse: 1.0, noise: 0.5, noise_decay_ms: 2.0, noise_sustain: 0.0 },
        grains: GrainParams::DEFAULT,
        memory: MemoryParams::DEFAULT,
        ..VoiceParams::default()
    };
    let mut events = Vec::new();
    for (i, n) in [52u8, 59, 64, 71, 64, 59, 55, 52].iter().enumerate() {
        events.extend(note(i as f32 * 0.35, 0.3, *n, 0.9 - 0.04 * i as f32));
    }
    Preset { name: "plucked", params, events, seconds: 6.0 }
}

pub fn metallic() -> Preset {
    let params = VoiceParams {
        material: 1.0,
        brightness: 1.0,
        decay_s: 6.0,
        release_s: 1.5,
        tune_semitones: 0.0,
        level: 0.5,
        excite: ExciteParams { impulse: 1.0, noise: 0.3, noise_decay_ms: 1.0, noise_sustain: 0.0 },
        grains: GrainParams::DEFAULT,
        memory: MemoryParams::DEFAULT,
        ..VoiceParams::default()
    };
    let mut events = Vec::new();
    for (i, n) in [52u8, 59, 45].iter().enumerate() {
        events.extend(note(i as f32 * 2.5, 2.2, *n, 0.9));
    }
    Preset { name: "metallic", params, events, seconds: 9.0 }
}

pub fn all() -> Vec<Preset> {
    vec![soft_tonal(), plucked(), metallic()]
}
