//! Synthetische Testsamples für Hörvergleiche ohne Nutzungsrechte-Fragen (docs/design.md, 15.5).

/// Art des Synthesesamples; Name wie in der Szenendatei (`synth:<name>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SynthKind {
    /// Weißes Rauschen, 2 s, fester Seed.
    Noise,
    /// Klickfolge: alle 0,25 s ein 5-ms-Burst aus Rauschen mit 1 ms Abklingzeit, 2 s.
    Click,
    /// Sinus 220 Hz, Amplitude 0,8, 2 s.
    Sine,
}

impl SynthKind {
    /// Name wie in `synth:<name>` (Szenendatei und gespeicherte Plugin-Auswahl).
    pub fn name(&self) -> &'static str {
        match self {
            Self::Noise => "noise",
            Self::Click => "click",
            Self::Sine => "sine",
        }
    }

    /// Alle Arten in fester Reihenfolge.
    pub const ALL: [SynthKind; 3] = [SynthKind::Noise, SynthKind::Click, SynthKind::Sine];

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "noise" => Some(Self::Noise),
            "click" => Some(Self::Click),
            "sine" => Some(Self::Sine),
            _ => None,
        }
    }
}

/// Erzeugt das Sample in der Samplerate `rate` (mono, 2 Sekunden).
pub fn synth_sample(kind: SynthKind, rate: f32) -> Vec<f32> {
    let len = (rate * 2.0) as usize;
    match kind {
        SynthKind::Noise => {
            let mut x = 0x2545_f491u32;
            (0..len)
                .map(|_| {
                    x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    ((x >> 8) as f32 / 8_388_608.0 - 1.0) * 0.8
                })
                .collect()
        }
        SynthKind::Click => {
            let every = (rate / 4.0) as usize;
            let burst = (rate * 0.005) as usize;
            let tau = rate * 0.001;
            let mut x = 0x1357_9bdfu32;
            (0..len)
                .map(|i| {
                    let k = i % every;
                    if k >= burst {
                        return 0.0;
                    }
                    x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    ((x >> 8) as f32 / 8_388_608.0 - 1.0) * (-(k as f32) / tau).exp()
                })
                .collect()
        }
        SynthKind::Sine => (0..len)
            .map(|i| 0.8 * (2.0 * std::f32::consts::PI * 220.0 * i as f32 / rate).sin())
            .collect(),
    }
}
