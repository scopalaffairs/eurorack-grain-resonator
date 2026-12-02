use crate::{SampleError, MAX_BYTES};

/// Halbe Kernbreite in Nulldurchgängen des Sinc.
const HALF_WIDTH: f64 = 16.0;

/// Wandelt `data` von `from_rate` nach `to_rate` mit gefenstertem Sinc (Blackman).
/// Beim Verkleinern der Rate wird der Kern entsprechend tiefpassgefiltert.
pub fn resample(data: &[f32], from_rate: f32, to_rate: f32) -> Result<Vec<f32>, SampleError> {
    for (name, rate) in [("Quellsamplerate", from_rate), ("Zielsamplerate", to_rate)] {
        if !(rate.is_finite() && rate > 0.0) {
            return Err(SampleError::UnsupportedFormat(format!("{name} {rate} Hz")));
        }
    }
    if (from_rate - to_rate).abs() < 1e-3 || data.is_empty() {
        return Ok(data.to_vec());
    }
    let ratio = to_rate as f64 / from_rate as f64;
    let out_len = ((data.len() as f64 * ratio).round() as u64).max(1);
    if out_len * 4 > MAX_BYTES {
        return Err(SampleError::TooLarge { bytes: out_len * 4, limit: MAX_BYTES });
    }
    let cutoff = ratio.min(1.0); // Anteil der Quell-Nyquist-Frequenz
    let reach = (HALF_WIDTH / cutoff).ceil() as i64;
    let mut out = Vec::with_capacity(out_len as usize);
    for i in 0..out_len {
        let t = i as f64 / ratio; // Position in Quellsamples
        let center = t.floor() as i64;
        let mut acc = 0.0f64;
        for n in (center - reach + 1)..=(center + reach) {
            if n < 0 || n >= data.len() as i64 {
                continue;
            }
            let d = t - n as f64;
            let x = d * cutoff;
            let sinc = if x.abs() < 1e-12 { 1.0 } else { (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x) };
            let w = d / reach as f64; // -1..1
            let window = 0.42 + 0.5 * (std::f64::consts::PI * w).cos() + 0.08 * (2.0 * std::f64::consts::PI * w).cos();
            acc += data[n as usize] as f64 * cutoff * sinc * window;
        }
        out.push(acc as f32);
    }
    Ok(out)
}
