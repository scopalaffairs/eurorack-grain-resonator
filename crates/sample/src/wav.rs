use crate::{SampleError, MAX_BYTES};

/// Dekodierte Audiodaten: verschachtelt (interleaved), auf [-1, 1] normiert.
#[derive(Clone, Debug, PartialEq)]
pub struct Decoded {
    pub channels: usize,
    pub sample_rate: f32,
    pub samples: Vec<f32>,
}

/// Obergrenze für Float-Samples (24 dB Headroom über Vollaussteuerung).
const FLOAT_LIMIT: f32 = 16.0;

struct Format {
    tag: u16,
    channels: usize,
    sample_rate: u32,
    bits: u16,
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

fn parse_format(body: &[u8]) -> Result<Format, SampleError> {
    if body.len() < 16 {
        return Err(SampleError::UnsupportedFormat("fmt-Chunk zu kurz".into()));
    }
    let mut tag = u16_at(body, 0);
    if tag == 0xFFFE {
        // WAVE_FORMAT_EXTENSIBLE: die ersten zwei Byte der SubFormat-GUID nennen das eigentliche Format.
        if body.len() < 26 {
            return Err(SampleError::UnsupportedFormat("fmt-Chunk (extensible) zu kurz".into()));
        }
        tag = u16_at(body, 24);
    }
    Ok(Format { tag, channels: u16_at(body, 2) as usize, sample_rate: u32_at(body, 4), bits: u16_at(body, 14) })
}

/// Dekodiert eine WAV-Datei (PCM 16/24/32 Bit Integer oder 32 Bit Float, beliebig viele Kanäle).
pub fn decode_wav(bytes: &[u8]) -> Result<Decoded, SampleError> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(SampleError::NotRiffWave);
    }
    let mut format: Option<Format> = None;
    let mut data: Option<(usize, u32)> = None; // Anfang, angegebene Länge
    let mut pos = 12usize;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32_at(bytes, pos + 4);
        let body = pos + 8;
        if id == b"fmt " {
            let end = (body + size as usize).min(bytes.len());
            format = Some(parse_format(&bytes[body..end])?);
        } else if id == b"data" {
            data = Some((body, size));
            break;
        }
        pos = body.saturating_add(size as usize).saturating_add((size & 1) as usize);
    }
    let format = format.ok_or_else(|| SampleError::UnsupportedFormat("fmt-Chunk fehlt".into()))?;
    let (start, claimed) = data.ok_or(SampleError::Truncated)?;

    let bytes_per_sample = match (format.tag, format.bits) {
        (1, 16) => 2usize,
        (1, 24) => 3,
        (1, 32) | (3, 32) => 4,
        (tag, bits) => {
            return Err(SampleError::UnsupportedFormat(format!(
                "Format-Tag {tag} mit {bits} Bit (unterstützt: PCM 16/24/32 Bit, Float 32 Bit)"
            )))
        }
    };
    if format.channels == 0 {
        return Err(SampleError::NoChannels);
    }
    if format.sample_rate == 0 {
        return Err(SampleError::UnsupportedFormat("Samplerate 0".into()));
    }
    let frame_bytes = bytes_per_sample as u64 * format.channels as u64;
    let frames = claimed as u64 / frame_bytes;
    if frames == 0 {
        return Err(SampleError::Empty);
    }
    // Größe aus dem Kopf prüfen, bevor etwas alloziert wird.
    let decoded_bytes = frames * format.channels as u64 * 4;
    if decoded_bytes > MAX_BYTES {
        return Err(SampleError::TooLarge { bytes: decoded_bytes, limit: MAX_BYTES });
    }
    if start as u64 + frames * frame_bytes > bytes.len() as u64 {
        return Err(SampleError::Truncated);
    }

    let count = (frames * format.channels as u64) as usize;
    let raw = &bytes[start..start + count * bytes_per_sample];
    let mut samples = Vec::with_capacity(count);
    for chunk in raw.chunks_exact(bytes_per_sample) {
        let v = match (format.tag, bytes_per_sample) {
            (1, 2) => i16::from_le_bytes([chunk[0], chunk[1]]) as f32 / 32_768.0,
            (1, 3) => {
                let v = ((chunk[2] as i32) << 24 | (chunk[1] as i32) << 16 | (chunk[0] as i32) << 8) >> 8;
                v as f32 / 8_388_608.0
            }
            (1, _) => i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as f32 / 2_147_483_648.0,
            _ => {
                let f = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                // Nicht endlich: Stille. Riesig, aber endlich (beschädigte Datei): auf 24 dB über
                // Vollaussteuerung begrenzen, sonst entstehen beim Mischen inf und beim Wandeln NaN.
                if f.is_finite() { f.clamp(-FLOAT_LIMIT, FLOAT_LIMIT) } else { 0.0 }
            }
        };
        samples.push(v);
    }
    Ok(Decoded { channels: format.channels, sample_rate: format.sample_rate as f32, samples })
}
