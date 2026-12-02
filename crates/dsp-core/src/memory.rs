//! Klanggedächtnis (docs/design.md, Abschnitt 17): Ring mit Schreibpfad und die Gedächtnis-Grains.

use crate::grain::{hann_table, window_lookup, MAX_GRAINS, MIN_OVERLAP, WINDOW_POINTS};
use crate::limiter::soft_limit;
use crate::params::{sanitize_sample_rate, GrainParams, MemoryParams};
use crate::rng::Pcg32;
use alloc::vec;
use alloc::vec::Vec;

/// Länge des Rings in Sekunden [Startwert].
pub const MEMORY_SECONDS: f32 = 2.0;

/// Kleinster Abstand zwischen Lesekopf und neuestem Sample, damit die lineare Interpolation nie das
/// Schreibsample berührt (das neueste Sample hat den Abstand 1).
pub const MIN_DELAY: usize = 4;

/// Aufnahmenote einer nie beschriebenen Stelle. Dort gibt es nichts umzustimmen: `order` ändert die Rate
/// der Grains nur, wo wirklich eine Note aufgenommen wurde (sonst würde ein frischer oder geleerter Ring
/// die gespielte Note gegen Note 0 umstimmen).
pub const NOTE_UNKNOWN: u8 = 255;

/// Eckfrequenz des Hochpasses am Schreibpfad (entfernt Gleichanteil).
const HP_HZ: f32 = 20.0;

/// Dauer, in der ein Grain ausgeblendet wird, wenn er den erlaubten Abstandsbereich verlassen würde
/// (nur nach einem Wechsel von `freeze`).
pub const FADE_S: f32 = 0.002;

/// Die Rate der Gedächtnis-Grains wird auf diesen Betrag (in Halbtönen) begrenzt.
pub const MAX_RATE_SEMITONES: f32 = 48.0;

/// Feste Verstärkung der Gedächtnis-Grains vor dem Resonator [Startwert; Kalibrierung in
/// docs/design.md, Abschnitt 17.4]. `memory = 1` entspricht dieser Verstärkung.
pub const MEMORY_GAIN: f32 = 0.6;

/// Pegel des Resonatorausgangs, ab dem die Rückführung zurückgenommen wird [Startwert]. Der Pegelfolger
/// (`Leveler`) hält eine sich selbst tragende Textur etwa auf Notenlautstärke.
pub const LEVELER_THRESHOLD: f32 = 0.18;
const LEVELER_ATTACK_S: f32 = 0.005;
const LEVELER_RELEASE_S: f32 = 0.150;

/// Obergrenze des Ringinhalts (Asymptote der Begrenzung). Bis 0,8 · `RING_CEILING` bleibt der Schreibpfad
/// transparent; darüber sättigt er weich. Damit ist der Rückweg beschränkt, auch wenn er sich selbst anregt.
pub const RING_CEILING: f32 = 0.6;

/// Eingänge des Schreibpfads werden auf diesen Betrag begrenzt, bevor der Hochpass sie sieht.
const INPUT_LIMIT: f32 = 16.0;

/// Ring aus Audio und Aufnahmenoten. Allokiert nur in `new`.
#[derive(Clone, Debug)]
pub struct MemoryBuffer {
    data: Vec<f32>,
    notes: Vec<u8>,
    /// Index, an den das nächste Sample geschrieben wird (das älteste liegt dort).
    write: usize,
    written: u64,
    hp_r: f32,
    hp_x1: f32,
    hp_y1: f32,
}

impl MemoryBuffer {
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = sanitize_sample_rate(sample_rate);
        let len = ((sample_rate * MEMORY_SECONDS) as usize).max(MIN_DELAY * 4);
        Self {
            data: vec![0.0; len],
            notes: vec![NOTE_UNKNOWN; len],
            write: 0,
            written: 0,
            hp_r: 1.0 - 2.0 * core::f32::consts::PI * HP_HZ / sample_rate,
            hp_x1: 0.0,
            hp_y1: 0.0,
        }
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Größter lesbarer Abstand: das Sample an der Schreibposition (das älteste) wird als Nächstes
    /// überschrieben und bleibt unberührt.
    pub fn max_delay(&self) -> f64 {
        (self.data.len() - MIN_DELAY) as f64
    }

    /// Größe des Rings auf dem Heap in Bytes (Audio und Aufnahmenoten).
    pub fn heap_bytes(&self) -> usize {
        self.data.len() * core::mem::size_of::<f32>() + self.notes.len()
    }

    /// Anzahl der seit dem Anlegen oder `clear` geschriebenen Samples (für Tests und Anzeige).
    pub fn written(&self) -> u64 {
        self.written
    }

    fn clamp_delay(&self, delay: f64) -> f64 {
        if delay.is_nan() {
            MIN_DELAY as f64
        } else {
            delay.clamp(MIN_DELAY as f64, self.max_delay())
        }
    }

    fn floor_index(&self, delay: f64) -> (usize, f32) {
        let p = self.write as f64 - self.clamp_delay(delay);
        let base = libm::floor(p);
        let index = (base as i64).rem_euclid(self.data.len() as i64) as usize;
        (index, (p - base) as f32)
    }

    /// Wert beim Abstand `delay` (in Samples, linear interpoliert). Abstände außerhalb von
    /// `MIN_DELAY..=max_delay()` werden geklemmt.
    #[inline]
    pub fn read(&self, delay: f64) -> f32 {
        let (i0, frac) = self.floor_index(delay);
        let i1 = if i0 + 1 == self.data.len() { 0 } else { i0 + 1 };
        self.data[i0] * (1.0 - frac) + self.data[i1] * frac
    }

    /// MIDI-Note, die beim Schreiben der Stelle `delay` galt.
    #[inline]
    pub fn note_at(&self, delay: f64) -> u8 {
        self.notes[self.floor_index(delay).0]
    }

    /// Schreibt ohne Filter (für Tests und als letzter Schritt von `write`).
    pub fn write_raw(&mut self, value: f32, note: u8) {
        self.data[self.write] = value;
        self.notes[self.write] = note;
        self.write += 1;
        if self.write == self.data.len() {
            self.write = 0;
        }
        self.written += 1;
    }

    /// Schreibpfad: Eingang bereinigen, Hochpass (Gleichanteil), weiche Begrenzung unter 1, in den Ring.
    #[inline]
    pub fn write(&mut self, y: f32, note: u8) {
        let x = if y.is_finite() { y.clamp(-INPUT_LIMIT, INPUT_LIMIT) } else { 0.0 };
        let hp = x - self.hp_x1 + self.hp_r * self.hp_y1;
        self.hp_x1 = x;
        self.hp_y1 = if hp.abs() < 1e-18 { 0.0 } else { hp };
        self.write_raw(soft_limit(hp / RING_CEILING) * RING_CEILING, note);
    }

    /// Leert den Ring, die Noten, die Schreibposition und den Hochpass. Allokiert nicht.
    pub fn clear(&mut self) {
        self.data.fill(0.0);
        self.notes.fill(NOTE_UNKNOWN);
        self.write = 0;
        self.written = 0;
        self.hp_x1 = 0.0;
        self.hp_y1 = 0.0;
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct MemoryGrain {
    active: bool,
    /// Abstand des Lesekopfs zum neuesten Sample (f64: der Abstand ändert sich um Bruchteile).
    delay: f64,
    inc: f64,
    age: u32,
    len: u32,
    /// Letzter Ausgabewert (ohne `gain`), wird beim Ausblenden gehalten.
    last: f32,
    gain: f32,
    fade_step: f32,
    fading: bool,
}

/// Pool von Grains, die aus dem Gedächtnisring lesen (docs/design.md, Abschnitt 17.3). Benutzt Size,
/// Density, Jitter und Rate der Sample-Grains; der Abstand hinter dem Schreibzeiger ist `MemoryParams::time_s`
/// (nicht die Grain-Position, 22.1).
#[derive(Clone, Debug)]
pub struct MemoryGrains {
    sample_rate: f32,
    seed: u64,
    rng: Pcg32,
    params: GrainParams,
    order: f32,
    time_s: f32,
    grains: [MemoryGrain; MAX_GRAINS],
    window: [f32; WINDOW_POINTS + 1],
    countdown: f32,
    started: u64,
}

fn new_rng(seed: u64) -> Pcg32 {
    Pcg32::new(seed, 0x4d45_4d4f) // Stream "MEMO"
}

impl MemoryGrains {
    pub fn new(sample_rate: f32, seed: u64) -> Self {
        Self {
            sample_rate: sanitize_sample_rate(sample_rate),
            seed,
            rng: new_rng(seed),
            params: GrainParams::DEFAULT,
            order: MemoryParams::DEFAULT.order,
            time_s: MemoryParams::DEFAULT.time_s,
            grains: [MemoryGrain::default(); MAX_GRAINS],
            window: hann_table(),
            countdown: 0.0,
            started: 0,
        }
    }

    pub fn set_params(&mut self, grains: &GrainParams, memory: &MemoryParams) {
        self.params = grains.sanitized();
        let memory = memory.sanitized();
        self.order = memory.order;
        self.time_s = memory.time_s;
    }

    pub fn active_grains(&self) -> usize {
        self.grains.iter().filter(|g| g.active).count()
    }

    pub fn started(&self) -> u64 {
        self.started
    }

    pub fn is_idle(&self) -> bool {
        self.active_grains() == 0
    }

    /// Beendet alle Grains sofort; der Zufallsstrom läuft weiter.
    pub fn clear(&mut self) {
        for g in &mut self.grains {
            g.active = false;
        }
    }

    pub fn reseed(&mut self) {
        self.rng = new_rng(self.seed);
        self.countdown = 0.0;
    }

    /// Neuer Anschlag: der nächste Grain startet sofort.
    pub fn retrigger(&mut self) {
        self.countdown = 0.0;
    }

    fn spawn(&mut self, ring: &MemoryBuffer, note: u8, write_step: f64) {
        let p = self.params;
        // Spawn-Grenzen mit einem Sample Reserve gegenüber den Lesegrenzen (Rundungsfehler).
        let min = MIN_DELAY as f64 + 1.0;
        let max = ring.max_delay() - 1.0;

        // Rückblick `time_s`, gestreut um bis zu ±20 % · Jitter (docs/design.md, 22.1).
        let u = 0.5 * self.rng.next_bipolar();
        let spread = 1.0 + 0.4 * p.jitter * u;
        let mut delay = (self.time_s * spread * self.sample_rate) as f64;
        delay = delay.clamp(min, max);

        let recorded = match ring.note_at(delay) {
            NOTE_UNKNOWN => note.min(127), // nie beschrieben: kein Retuning
            known => known,
        };
        let semitones =
            (p.rate_semitones + self.order * (note.min(127) as f32 - recorded as f32)).clamp(-MAX_RATE_SEMITONES, MAX_RATE_SEMITONES);
        let inc = libm::exp2f(semitones / 12.0) as f64;

        // Lesekopf und Schreibzeiger laufen mit `inc` und `write_step`; der Abstand ändert sich pro
        // Sample um `drift`. Länge und Start so wählen, dass er im ganzen Grain im erlaubten Bereich bleibt.
        let drift = write_step - inc;
        let mut len = p.size_ms as f64 * 0.001 * self.sample_rate as f64;
        if drift != 0.0 {
            len = len.min((max - min) / drift.abs());
        }
        let len = libm::floor(len);
        if !(len >= 2.0) {
            return;
        }
        let lo = min + (-len * drift).max(0.0);
        let hi = max - (len * drift).max(0.0);
        delay = delay.clamp(lo, hi);

        if let Some(slot) = self.grains.iter_mut().find(|g| !g.active) {
            *slot = MemoryGrain { active: true, delay, inc, age: 0, len: len as u32, last: 0.0, gain: 1.0, fade_step: 0.0, fading: false };
            self.started += 1;
        }
    }

    /// Ein Sample der Gedächtnis-Grain-Summe, normiert auf die Überlappung (ohne `memory` und ohne
    /// feste Verstärkung; beides setzt die Stimme). `spawn` erlaubt neue Grains (solange die Note
    /// gehalten wird); laufende klingen immer zu Ende. `writing` sagt, ob der Schreibzeiger läuft.
    #[inline]
    pub fn next(&mut self, ring: &MemoryBuffer, note: u8, spawn: bool, writing: bool) -> f32 {
        let write_step = if writing { 1.0 } else { 0.0 };
        if spawn {
            self.countdown -= 1.0;
            if self.countdown <= 0.0 {
                self.spawn(ring, note, write_step);
                let interval = self.sample_rate / self.params.density;
                let u = 0.5 * self.rng.next_bipolar();
                self.countdown += interval * (1.0 + self.params.jitter * u);
            }
        }

        let min = MIN_DELAY as f64;
        let max = ring.max_delay();
        let fade_samples = (FADE_S * self.sample_rate).max(1.0);
        let mut sum = 0.0f32;
        for i in 0..MAX_GRAINS {
            let g = self.grains[i];
            if !g.active {
                continue;
            }
            if g.fading {
                sum += g.last * g.gain;
                let gr = &mut self.grains[i];
                gr.gain -= gr.fade_step;
                if gr.gain <= 0.0 {
                    gr.active = false;
                }
                continue;
            }
            if g.age >= g.len {
                self.grains[i].active = false;
                continue;
            }
            debug_assert!(g.delay >= min && g.delay <= max, "Lesekopf außerhalb des erlaubten Bereichs: {}", g.delay);
            let x = g.age as f32 / (g.len - 1) as f32;
            let value = ring.read(g.delay) * window_lookup(&self.window, x);
            sum += value;

            let gr = &mut self.grains[i];
            gr.last = value;
            let next = g.delay + (write_step - g.inc);
            if next < min || next > max {
                // Nach einem Wechsel von `freeze` würde der Grain den Bereich verlassen: halten und ausblenden.
                gr.fading = true;
                gr.gain = 1.0;
                gr.fade_step = 1.0 / fade_samples;
            } else {
                gr.delay = next;
                gr.age += 1;
            }
        }
        let overlap = self.params.density * self.params.size_ms * 0.001;
        let out = sum / libm::sqrtf(overlap.max(MIN_OVERLAP));
        if out.is_finite() { out } else { 0.0 }
    }
}

/// Pegelfolger in der Rückführung (docs/design.md, Abschnitt 17.4): verfolgt den Betrag des
/// Resonatorausgangs und liefert eine Verstärkung `1 / (1 + (Pegel / LEVELER_THRESHOLD)²)` für die
/// Gedächtnis-Grains. Bei kleinen Pegeln ist sie 1; wird der Resonator lauter, schrumpft die Rückführung,
/// sodass auch eine weit über die Eigenanregung hinaus aufgedrehte Rückführung etwa Notenlautstärke hält.
#[derive(Clone, Debug)]
pub struct Leveler {
    env: f32,
    attack: f32,
    release: f32,
}

impl Leveler {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate);
        Self {
            env: 0.0,
            attack: 1.0 - libm::expf(-1.0 / (LEVELER_ATTACK_S * sr)),
            release: 1.0 - libm::expf(-1.0 / (LEVELER_RELEASE_S * sr)),
        }
    }

    /// Verstärkung für das nächste Sample (aus dem Pegel der vorigen).
    #[inline]
    pub fn gain(&self) -> f32 {
        let r = self.env / LEVELER_THRESHOLD;
        1.0 / (1.0 + r * r)
    }

    /// Pegel mit dem aktuellen Resonatorausgang nachführen. Nicht endliche Werte zählen als 0.
    #[inline]
    pub fn update(&mut self, raw: f32) {
        let a = if raw.is_finite() { raw.abs() } else { 0.0 };
        let k = if a > self.env { self.attack } else { self.release };
        self.env += (a - self.env) * k;
        if self.env < 1e-18 {
            self.env = 0.0;
        }
    }

    pub fn reset(&mut self) {
        self.env = 0.0;
    }
}
