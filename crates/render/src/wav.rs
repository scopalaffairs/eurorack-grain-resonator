//! Minimaler WAV-Schreiber: 32-bit-Float, mono (Format-Tag 3). Keine externe Abhängigkeit.

use std::io;
use std::path::Path;

pub fn encode_f32_mono(sample_rate: u32, samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 4) as u32;
    let mut b = Vec::with_capacity(44 + samples.len() * 4);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVE");
    b.extend_from_slice(b"fmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
    b.extend_from_slice(&1u16.to_le_bytes()); // Kanäle
    b.extend_from_slice(&sample_rate.to_le_bytes());
    b.extend_from_slice(&(sample_rate * 4).to_le_bytes()); // Bytes pro Sekunde
    b.extend_from_slice(&4u16.to_le_bytes()); // Blockausrichtung
    b.extend_from_slice(&32u16.to_le_bytes()); // Bits pro Sample
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    b
}

pub fn write_f32_mono(path: &Path, sample_rate: u32, samples: &[f32]) -> io::Result<()> {
    std::fs::write(path, encode_f32_mono(sample_rate, samples))
}
