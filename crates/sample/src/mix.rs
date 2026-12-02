use crate::wav::Decoded;

/// Mischt alle Kanäle pro Frame per Mittelwert zu Mono.
pub fn mix_to_mono(decoded: &Decoded) -> Vec<f32> {
    let n = decoded.channels.max(1);
    if n == 1 {
        return decoded.samples.clone();
    }
    let scale = 1.0 / n as f32;
    decoded
        .samples
        .chunks_exact(n)
        .map(|frame| frame.iter().sum::<f32>() * scale)
        .collect()
}
