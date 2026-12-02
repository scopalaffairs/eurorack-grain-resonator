use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum SampleError {
    Io(String),
    NotRiffWave,
    UnsupportedFormat(String),
    NoChannels,
    Empty,
    Truncated,
    TooLarge { bytes: u64, limit: u64 },
}

impl fmt::Display for SampleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SampleError::Io(msg) => write!(f, "Datei kann nicht gelesen werden: {msg}"),
            SampleError::NotRiffWave => write!(f, "keine WAV-Datei (RIFF/WAVE-Kopf fehlt oder ist beschädigt)"),
            SampleError::UnsupportedFormat(what) => write!(f, "nicht unterstütztes Format: {what}"),
            SampleError::NoChannels => write!(f, "die Datei enthält keine Kanäle"),
            SampleError::Empty => write!(f, "die Datei enthält keine Audiodaten"),
            SampleError::Truncated => write!(f, "die Datei ist abgeschnitten (weniger Daten als im Kopf angegeben)"),
            SampleError::TooLarge { bytes, limit } => write!(
                f,
                "zu groß: {bytes} Byte, erlaubt sind höchstens {limit} Byte ({} MiB)",
                limit / (1024 * 1024)
            ),
        }
    }
}

impl std::error::Error for SampleError {}
