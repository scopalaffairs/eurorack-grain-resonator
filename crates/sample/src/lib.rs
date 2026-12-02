//! Sampleimport außerhalb des Audiopfads (docs/design.md, Abschnitt 15.3).
//!
//! Liest WAV-Dateien, mischt zu Mono und wandelt auf die Engine-Rate. Kennt den DSP-Kern nicht;
//! der Aufrufer übergibt `Sample::data` als `SampleView`.

mod error;
mod mix;
mod resample;
pub mod synth;
mod wav;

pub use error::SampleError;
pub use mix::mix_to_mono;
pub use resample::resample;
pub use wav::{decode_wav, Decoded};

use std::path::Path;

/// Obergrenze für dekodierte Daten (f32) und für das Ergebnis nach der Wandlung: 16 MiB.
pub const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// Obergrenze der Dateigröße vor dem Einlesen (großzügig, damit Zusatz-Chunks erlaubt bleiben).
pub const MAX_FILE_BYTES: u64 = 2 * MAX_BYTES;

/// Ein geladenes Sample: mono, auf `sample_rate` gewandelt.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub data: Vec<f32>,
    pub sample_rate: f32,
}

/// Lädt eine WAV-Datei und wandelt sie auf `target_rate`.
pub fn load(path: &Path, target_rate: f32) -> Result<Sample, SampleError> {
    if !(target_rate.is_finite() && target_rate >= 1_000.0) {
        return Err(SampleError::UnsupportedFormat(format!(
            "Zielsamplerate {target_rate} Hz (erlaubt: ab 1000 Hz)"
        )));
    }
    let len = std::fs::metadata(path)
        .map_err(|e| SampleError::Io(format!("{}: {e}", path.display())))?
        .len();
    if len > MAX_FILE_BYTES {
        return Err(SampleError::TooLarge { bytes: len, limit: MAX_FILE_BYTES });
    }
    let bytes = std::fs::read(path).map_err(|e| SampleError::Io(format!("{}: {e}", path.display())))?;
    let decoded = decode_wav(&bytes)?;
    let mono = mix_to_mono(&decoded);
    let data = resample(&mono, decoded.sample_rate, target_rate)?;
    Ok(Sample { data, sample_rate: target_rate })
}
