//! Oszilloskop: der lockfreie Ring zwischen Audiothread und Fenster (docs/design.md, Abschnitt 23.1).

use std::sync::atomic::{fence, AtomicU32, AtomicU64, Ordering};

/// Größe des Rings in Samples (Zweierpotenz): 0,68 s bei 48 kHz.
pub const CAPACITY: usize = 32_768;
const MASK: u64 = CAPACITY as u64 - 1;

/// Ein Schreiber (Audiothread), ein Leser (Fenster), alles über `&self`. Der Schreiber allokiert nie, sperrt nie.
pub struct ScopeRing {
    /// Samples als `f32`-Bits.
    data: Box<[AtomicU32]>,
    /// Samples insgesamt, je Block nach dem Schreiben veröffentlicht.
    written: AtomicU64,
    /// Samples insgesamt, je Block vor dem Schreiben angekündigt; der Leser prüft damit, dass nichts überschrieben wurde.
    claimed: AtomicU64,
    /// Zählerstand beim letzten Wechsel des Messpunkts: ältere Samples stammen von einem anderen.
    epoch: AtomicU64,
    /// Zuletzt vom Schreiber gesehener Messpunkt.
    probe: AtomicU32,
    /// Samplerate als Bits eines `f32`.
    rate: AtomicU32,
}

impl Default for ScopeRing {
    fn default() -> Self {
        Self::new()
    }
}

impl ScopeRing {
    pub fn new() -> Self {
        Self {
            data: (0..CAPACITY).map(|_| AtomicU32::new(0)).collect(),
            written: AtomicU64::new(0),
            claimed: AtomicU64::new(0),
            epoch: AtomicU64::new(0),
            probe: AtomicU32::new(u32::MAX),
            rate: AtomicU32::new(48_000.0f32.to_bits()),
        }
    }

    /// Hängt einen Block an (nur der Audiothread). Wechselt `probe`, beginnt eine neue Epoche.
    pub fn push(&self, probe: u32, block: &[f32]) {
        let w = self.written.load(Ordering::Relaxed);
        if self.probe.load(Ordering::Relaxed) != probe {
            self.probe.store(probe, Ordering::Relaxed);
            self.epoch.store(w, Ordering::Release);
        }
        self.claimed.store(w + block.len() as u64, Ordering::Relaxed);
        fence(Ordering::Release);
        for (k, v) in block.iter().enumerate() {
            self.data[((w + k as u64) & MASK) as usize].store(v.to_bits(), Ordering::Relaxed);
        }
        self.written.store(w + block.len() as u64, Ordering::Release);
    }

    /// Kopiert die letzten `n` Samples nach `out` (Fenster). Liefert den Zählerstand am Ende (eine Bildkennung)
    /// oder `None`, wenn zu wenig Samples vorliegen (seit dem Start oder dem letzten Wechsel des Messpunkts), `n`
    /// größer als der Ring ist oder der Schreiber die Kopie dreimal überholt hat.
    pub fn read_last(&self, n: usize, out: &mut Vec<f32>) -> Option<u64> {
        if n == 0 || n > CAPACITY {
            return None;
        }
        for _ in 0..3 {
            let end = self.written.load(Ordering::Acquire);
            let start = end.checked_sub(n as u64)?;
            if start < self.epoch.load(Ordering::Acquire) {
                return None;
            }
            out.clear();
            out.extend((0..n as u64).map(|k| f32::from_bits(self.data[((start + k) & MASK) as usize].load(Ordering::Relaxed))));
            fence(Ordering::Acquire);
            if self.claimed.load(Ordering::Relaxed) - start <= CAPACITY as u64 {
                return Some(end);
            }
        }
        None
    }

    /// Samples seit dem Start.
    pub fn written(&self) -> u64 {
        self.written.load(Ordering::Acquire)
    }

    pub fn probe(&self) -> u32 {
        self.probe.load(Ordering::Relaxed)
    }

    pub fn set_rate(&self, rate: f32) {
        self.rate.store(rate.to_bits(), Ordering::Relaxed);
    }

    pub fn rate(&self) -> f32 {
        f32::from_bits(self.rate.load(Ordering::Relaxed))
    }
}

/// Länge der FFT für das Spektrum (5,9 Hz je Bin bei 48 kHz).
pub const FFT_SIZE: usize = 8_192;
/// Pegel, den das Spektrum nach unten zeigt und für Stille liefert.
pub const FLOOR_DB: f32 = -120.0;
/// Tiefste Frequenz der Anzeige und der Spitzensuche.
pub const MIN_HZ: f32 = 20.0;

/// Komplexe FFT in place (iterativ, Radix-2); die Länge muss eine Zweierpotenz sein.
pub fn fft_in_place(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    assert!(n.is_power_of_two() && im.len() == n, "die FFT-Länge muss eine Zweierpotenz sein");
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f64::consts::PI / len as f64;
        let (wr, wi) = (ang.cos(), ang.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f64, 0.0f64);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
        }
        len <<= 1;
    }
}

/// Spektrum in dBFS: Hann-Fenster, normiert auf den Spitzenwert eines Sinus (0 dBFS = Amplitude 1), `n / 2 + 1`
/// Werte, nach unten bei `FLOOR_DB` begrenzt. `samples.len()` ist eine Zweierpotenz. Der Gleichanteil (Bin 0) liest
/// doppelt so hoch; die Spitzensuche beginnt erst bei `MIN_HZ`.
pub fn spectrum_db(samples: &[f32], out: &mut Vec<f32>) {
    let n = samples.len();
    let mut re: Vec<f64> = samples
        .iter()
        .enumerate()
        .map(|(i, s)| *s as f64 * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos()))
        .collect();
    let mut im = vec![0.0f64; n];
    fft_in_place(&mut re, &mut im);
    // Die Summe des Hann-Fensters ist n / 2; ein Sinus der Amplitude A ergibt |X| = A · n / 4.
    let scale = 4.0 / n as f64;
    out.clear();
    out.extend((0..=n / 2).map(|k| {
        let a = (re[k] * re[k] + im[k] * im[k]).sqrt() * scale;
        (20.0 * a.max(1e-12).log10()).max(FLOOR_DB as f64) as f32
    }));
}

/// Größte Spitze des Spektrums ab `MIN_HZ` als (Frequenz in Hz, Pegel in dBFS), per parabolischer Interpolation auf den
/// dB-Werten. `None`, wenn nichts über dem Boden liegt.
pub fn peak(spec: &[f32], rate: f32) -> Option<(f32, f32)> {
    if spec.len() < 4 {
        return None;
    }
    let bin_hz = rate / ((spec.len() - 1) * 2) as f32;
    let first = ((MIN_HZ / bin_hz).ceil() as usize).max(1);
    let (mut k, mut best) = (0usize, f32::MIN);
    for i in first..spec.len() - 1 {
        if spec[i] > best {
            best = spec[i];
            k = i;
        }
    }
    if k == 0 || best <= FLOOR_DB {
        return None;
    }
    let (a, b, c) = (spec[k - 1], spec[k], spec[k + 1]);
    let denom = a - 2.0 * b + c;
    let p = if denom < 0.0 { (0.5 * (a - c) / denom).clamp(-0.5, 0.5) } else { 0.0 };
    Some(((k as f32 + p) * bin_hz, b - 0.25 * (a - c) * p))
}

/// Erste steigende Flanke durch `level` ab dem Index `from` (Index des ersten Samples auf oder über dem Pegel, das
/// Vorgänger liegt darunter).
pub fn find_trigger(samples: &[f32], level: f32, from: usize) -> Option<usize> {
    (from.max(1)..samples.len()).find(|&i| samples[i - 1] < level && samples[i] >= level)
}

/// Lage einer Frequenz auf der logarithmischen Achse von `MIN_HZ` bis Nyquist (0 bis 1, geklemmt).
pub fn freq_to_x(freq: f32, rate: f32) -> f32 {
    let top = rate / 2.0;
    ((freq.max(MIN_HZ) / MIN_HZ).ln() / (top / MIN_HZ).ln()).clamp(0.0, 1.0)
}

pub fn x_to_freq(x: f32, rate: f32) -> f32 {
    let top = rate / 2.0;
    MIN_HZ * (top / MIN_HZ).powf(x.clamp(0.0, 1.0))
}

/// Zeit pro Teilung im Zeitbereich in Millisekunden (feste Stufen); das Bild hat `DIVISIONS` Teilungen.
pub const TIME_DIVS_MS: [f32; 6] = [0.5, 1.0, 2.0, 5.0, 10.0, 20.0];
pub const DIVISIONS: usize = 10;
/// Pegel am oberen und unteren Rand des Zeitbereichs (Spitzenwert, 1 = Vollaussteuerung).
pub const AMPLITUDE_RANGES: [f32; 7] = [1.0, 0.5, 0.2, 0.1, 0.05, 0.02, 0.01];

/// Länge des Zeitbildes in Samples: `DIVISIONS` Teilungen, mindestens 16 und höchstens der halbe Ring (die andere
/// Hälfte ist Raum zum Suchen der Flanke).
pub fn time_span_samples(div_ms: f32, rate: f32) -> usize {
    ((div_ms * 0.001 * rate * DIVISIONS as f32) as usize).clamp(16, CAPACITY / 2)
}

/// Wählt den Ausschnitt `[start, start + span)` aus `samples`: ab der ersten steigenden Flanke durch `level` in der
/// ersten Hälfte, sonst die letzten `span` Samples (frei laufend). Der zweite Wert sagt, ob getriggert wurde.
pub fn pick_time_window(samples: &[f32], span: usize, level: f32) -> (usize, bool) {
    let free = samples.len().saturating_sub(span);
    match find_trigger(&samples[..(free + 1).min(samples.len())], level, 1) {
        Some(i) => (i, true),
        None => (free, false),
    }
}

/// Effektivwert in dBFS (Stille und leere Eingabe: `FLOOR_DB`).
pub fn rms_db(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return FLOOR_DB;
    }
    let mean = samples.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / samples.len() as f64;
    (10.0 * mean.max(1e-24).log10()).max(FLOOR_DB as f64) as f32
}

/// Beschriftung der Frequenzachse: `20 Hz`, `997 Hz`, `1 kHz`, `2.5 kHz`.
pub fn freq_label(freq: f32) -> String {
    if freq >= 1_000.0 {
        let k = freq / 1_000.0;
        if (k - k.round()).abs() < 0.05 { format!("{k:.0} kHz") } else { format!("{k:.1} kHz") }
    } else {
        format!("{freq:.0} Hz")
    }
}

/// Beschriftung der Pegelachse in ganzen dB.
pub fn level_label(db: f32) -> String {
    format!("{db:.0}")
}
