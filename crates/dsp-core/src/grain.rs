//! Granulare Sampleanregung: ein fester Pool von Grains liest aus einem Sample und speist den
//! Resonator. docs/design.md, Abschnitt 15.4.

use crate::params::{sanitize_sample_rate, GrainParams};
use crate::rng::Pcg32;

/// Obergrenze gleichzeitiger Grains pro Stimme. Ist der Pool voll, wird ein neuer Grain ausgelassen.
pub const MAX_GRAINS: usize = 16;

/// Feste Verstärkung, damit `level = 1` bei rauschartigem Material ungefähr so laut klingt wie die
/// Rauschanregung der Stimme bei `noise = 1` (gemessen: Verhältnis 2,0 bis 3,3, Mittel 2,6).
pub const GRAIN_GAIN: f32 = 2.5;

/// Obergrenze für Sample-Werte (24 dB über Vollaussteuerung). Riesige, aber endliche Werte aus
/// beschädigten Dateien würden den Resonator sonst minutenlang nachklingen lassen.
pub const SAMPLE_LIMIT: f32 = 16.0;

/// Dauer, in der Grains nach einem Samplewechsel ausgeblendet werden.
pub const FADE_S: f32 = 0.008;

pub(crate) const WINDOW_POINTS: usize = 256;

/// Kleinste Überlappung (Grains gleichzeitig), ab der die Pegelnormierung nicht weiter anhebt.
pub(crate) const MIN_OVERLAP: f32 = 0.05;

/// Hann-Fenster als Tabelle (auch von den Gedächtnis-Grains benutzt).
pub(crate) fn hann_table() -> [f32; WINDOW_POINTS + 1] {
    let mut window = [0.0f32; WINDOW_POINTS + 1];
    for (i, w) in window.iter_mut().enumerate() {
        let x = i as f32 / WINDOW_POINTS as f32;
        *w = 0.5 - 0.5 * libm::cosf(2.0 * core::f32::consts::PI * x);
    }
    window
}

/// Fensterwert bei `x` in 0..=1 (lineare Interpolation in der Tabelle).
#[inline]
pub(crate) fn window_lookup(table: &[f32; WINDOW_POINTS + 1], x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0) * WINDOW_POINTS as f32;
    let i = (t as usize).min(WINDOW_POINTS - 1);
    let frac = t - i as f32;
    table[i] * (1.0 - frac) + table[i + 1] * frac
}

/// Sicht auf ein Sample, vom Aufrufer pro Block übergeben (mono). Der Kern liest nur.
#[derive(Clone, Copy, Debug)]
pub struct SampleView<'a> {
    pub data: &'a [f32],
    /// Samplerate der Daten. Weicht sie von der Engine-Rate ab, ändert sich die Tonhöhe.
    pub sample_rate: f32,
    /// Erhöht sich bei jedem neuen Sample; löst das Ausblenden laufender Grains aus.
    pub generation: u32,
}

impl SampleView<'static> {
    pub const EMPTY: SampleView<'static> = SampleView { data: &[], sample_rate: 48_000.0, generation: 0 };
}

#[derive(Clone, Copy, Debug, Default)]
struct Grain {
    active: bool,
    /// Leseposition im Sample (f64: bei Samples von mehreren Millionen Frames reicht f32 nicht).
    pos: f64,
    inc: f64,
    age: u32,
    len: u32,
    gain: f32,
    /// Letzter Ausgabewert (ohne `gain`); beim Samplewechsel wird er gehalten und ausgeblendet.
    last: f32,
    frozen: bool,
    fade_step: f32,
}

#[derive(Clone, Debug)]
pub struct GrainPool {
    sample_rate: f32,
    seed: u64,
    rng: Pcg32,
    params: GrainParams,
    grains: [Grain; MAX_GRAINS],
    window: [f32; WINDOW_POINTS + 1],
    countdown: f32,
    generation: u32,
    started: u64,
}

fn new_rng(seed: u64) -> Pcg32 {
    Pcg32::new(seed, 0x4752_4149) // Stream "GRAI"
}

impl GrainPool {
    pub fn new(sample_rate: f32, seed: u64) -> Self {
        Self {
            sample_rate: sanitize_sample_rate(sample_rate),
            seed,
            rng: new_rng(seed),
            params: GrainParams::DEFAULT,
            grains: [Grain::default(); MAX_GRAINS],
            window: hann_table(),
            countdown: 0.0,
            generation: 0,
            started: 0,
        }
    }

    pub fn set_params(&mut self, params: &GrainParams) {
        self.params = params.sanitized();
    }

    /// Anzahl gerade klingender Grains.
    pub fn active_grains(&self) -> usize {
        self.grains.iter().filter(|g| g.active).count()
    }

    /// Anzahl insgesamt gestarteter Grains seit dem Erzeugen (für Tests und die spätere Anzeige).
    pub fn started(&self) -> u64 {
        self.started
    }

    pub fn is_idle(&self) -> bool {
        self.active_grains() == 0
    }

    /// Beendet alle Grains sofort (Stimme stumm); der Zufallsstrom läuft weiter.
    pub fn clear(&mut self) {
        for g in &mut self.grains {
            g.active = false;
        }
    }

    /// Setzt den Zufallsstrom auf den Anfang (gleicher Seed, gleiche Folge).
    pub fn reseed(&mut self) {
        self.rng = new_rng(self.seed);
        self.countdown = 0.0;
    }

    /// Neuer Anschlag: der nächste Grain startet sofort.
    pub fn retrigger(&mut self) {
        self.countdown = 0.0;
    }

    #[inline]
    fn window_at(&self, x: f32) -> f32 {
        window_lookup(&self.window, x)
    }

    /// Samplewechsel: Die alten Daten stehen nicht mehr zur Verfügung, und ein Weiterlesen aus dem
    /// neuen Sample würde die Ausgabe springen lassen. Deshalb hält jeder aktive Grain seinen letzten
    /// Wert und blendet ihn in `FADE_S` linear aus. Die Ausgabe bleibt stetig.
    fn start_fade(&mut self) {
        let fade_samples = (FADE_S * self.sample_rate).max(1.0);
        for g in self.grains.iter_mut().filter(|g| g.active) {
            g.frozen = true;
            g.fade_step = g.gain / fade_samples;
        }
    }

    fn spawn(&mut self, sample: &SampleView<'_>, note: u8) {
        let len = sample.data.len();
        let p = self.params;
        let rate_ratio = if sample.sample_rate.is_finite() && sample.sample_rate > 0.0 {
            sample.sample_rate / self.sample_rate
        } else {
            1.0
        };
        let semitones = p.rate_semitones + p.key_follow * (note.min(127) as f32 - p.root_note as f32);
        let inc = libm::exp2f(semitones / 12.0) as f64 * rate_ratio as f64;

        let u = 0.5 * self.rng.next_bipolar();
        let start = (p.position + p.jitter * 0.1 * u).clamp(0.0, 1.0) as f64 * (len - 1) as f64;
        let size = (p.size_ms * 0.001 * self.sample_rate) as f64;
        let available = ((len - 1) as f64 - start) / inc;
        let grain_len = libm::floor(size.min(available));
        if !(grain_len >= 2.0) {
            return;
        }
        if let Some(slot) = self.grains.iter_mut().find(|g| !g.active) {
            *slot = Grain {
                active: true,
                pos: start,
                inc,
                age: 0,
                len: grain_len as u32,
                gain: 1.0,
                last: 0.0,
                frozen: false,
                fade_step: 0.0,
            };
            self.started += 1;
        }
    }

    /// Ein Sample der Grain-Summe (vor Pegel durch die Stimme). `spawn` erlaubt neue Grains
    /// (solange die Note gehalten wird); laufende Grains klingen immer zu Ende.
    #[inline]
    pub fn next(&mut self, sample: &SampleView<'_>, note: u8, spawn: bool) -> f32 {
        if sample.generation != self.generation {
            self.generation = sample.generation;
            self.start_fade();
        }
        let len = sample.data.len();
        if spawn && len >= 2 {
            self.countdown -= 1.0;
            if self.countdown <= 0.0 {
                self.spawn(sample, note);
                let interval = self.sample_rate / self.params.density;
                let u = 0.5 * self.rng.next_bipolar();
                self.countdown += interval * (1.0 + self.params.jitter * u);
            }
        }

        let mut sum = 0.0f32;
        for i in 0..MAX_GRAINS {
            let g = self.grains[i];
            if !g.active {
                continue;
            }
            if g.frozen {
                sum += g.last * g.gain;
                let gr = &mut self.grains[i];
                gr.gain -= gr.fade_step;
                if gr.gain <= 0.0 {
                    gr.active = false;
                }
                continue;
            }
            if len < 2 || g.age >= g.len {
                self.grains[i].active = false;
                continue;
            }
            let idx = libm::floor(g.pos);
            let frac = (g.pos - idx) as f32;
            let i0 = (idx as usize).min(len - 1);
            let i1 = (i0 + 1).min(len - 1);
            let s = sample.data[i0] * (1.0 - frac) + sample.data[i1] * frac;
            let x = g.age as f32 / (g.len - 1) as f32;
            let value = s.clamp(-SAMPLE_LIMIT, SAMPLE_LIMIT) * self.window_at(x);
            sum += value;

            let gr = &mut self.grains[i];
            gr.last = value;
            gr.pos += gr.inc;
            gr.age += 1;
        }
        // Gleich laute Anregung über Dichte und Größe: unkorrelierte Grains addieren sich mit
        // sqrt(Überlappung). Die Untergrenze 0,05 begrenzt die Verstärkung seltener, kurzer Grains
        // auf etwa das 4,5-Fache.
        let overlap = self.params.density * self.params.size_ms * 0.001;
        let norm = 1.0 / libm::sqrtf(overlap.max(MIN_OVERLAP));
        let out = sum * self.params.level * norm * GRAIN_GAIN;
        if out.is_finite() { out } else { 0.0 }
    }
}
