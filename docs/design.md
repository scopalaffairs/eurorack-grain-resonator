# Technischer Entwurf — Eurorack Grain Resonator

Stand: 2. Oktober 2026. Bezug: `PLAN.md`. Status: **Entwurf zur Freigabe**, kein Produktcode vorhanden.

Kennzeichnung in diesem Dokument:

- **[Festgelegt]**: vom Nutzer entschieden oder aus PLAN.md übernommen.
- **[Vorschlag]**: begründeter Entwurfswert; wird durch Hörtest oder Messung bestätigt oder geändert.
- **[Offen]**: Entscheidung steht aus; Empfehlung ist angegeben (siehe Abschnitt 12).
- **[Ungeprüft]**: Aussage stammt aus Dokumentation oder Suchergebnissen und wurde noch nicht am Code oder im Host verifiziert.

---

## 1. Entscheidungsstand und Umgebung

### 1.1 Entscheidungen dieser Sitzung [Festgelegt]

| Thema | Entscheidung |
|---|---|
| Reason | **Entfällt als Ziel-DAW.** Installiert ist Reason 11.3.9, ein Upgrade auf 12.5 oder neuer ist nicht geplant. Die Abnahmekriterien beziehen sich bis auf Widerruf nur auf Ableton Live. |
| Ableton | Live 11.3.43 (Standard) ist die einzige Ziel-DAW. |
| Toolchain | `rustc`/`cargo` 1.92.0 (Homebrew). `cargo` wurde am 2. Oktober 2026 per `brew reinstall libgit2` repariert. |
| `rustup` | Am 2. Oktober 2026 installiert (1.29.1, keg-only), weil `egui 0.36` rustc ≥ 1.95 verlangt und Homebrew keine Flasche für `rust` hat. Cross-Targets (Windows, Linux, RP2350, `x86_64-apple-darwin`) sind **nicht** installiert. |
| Plattformen | Der Entwicklungsfokus liegt auf der lokalen Plattform (macOS arm64, 14.7). Windows und Linux bleiben Produktziel, werden aber erst geprüft, wenn Targets oder eine CI zur Verfügung stehen. Bis dahin gibt es keine Aussage zu diesen Plattformen. |

### 1.2 Erfasste Umgebung

| Punkt | Wert |
|---|---|
| Hardware / OS | arm64, macOS 14.7 (23H124) |
| Rust | Homebrew `rustc` 1.92.0 (global, unverändert); `rustup` 1.29.1 installiert, Spike pinnt 1.99.0 per `rust-toolchain.toml` |
| Build-Werkzeuge | `git`, `gh`, `cmake`, `clang`, `xcodebuild` vorhanden |
| DAW | Ableton Live 11.3.43 (2025-10-06). **Läuft hier unter Rosetta (x86-64)**; ein arm64-only-Bundle wird vom Scanner abgelehnt (`docs/framework-decision.md` 8.1). |

Das Plugin muss für arm64 gebaut werden und mindestens ad-hoc signiert sein (`codesign -s -`), sonst verweigert macOS auf Apple-Silicon-Rechnern das Laden. Dieser Punkt wird im Testplugin-Versuch geprüft.

---

## 2. Ziel und Nichtziele

**Ziel:** Ein per MIDI spielbarer Software-Synthesizer, dessen Klang aus einem Resonator besteht, der durch granulare Sampleanregung gespielt wird. Ein dosierbares Klanggedächtnis ist die bevorzugte, noch zu validierende Produktidee (PLAN.md, Abschnitt „Produktidee“).

**Nichtziele für den MVP** (unverändert aus PLAN.md): AU, Rack Extension, CLAP als Pflichtformat, ML, zwei gekoppelte Körper, Effektbaukasten, externe Audioanregung, Cloud-Funktionen, identischer Funktionsumfang auf Hardware.

**Keine Aussage** wird getroffen zu Marktneuheit oder Einzigartigkeit und zu Hardwareleistung (Pico/RP2350 oder anderes Board). Beides erfordert Vergleich beziehungsweise Messung (PLAN.md, Etappen 4 und 7).

---

## 3. Crate-Topologie

```text
crates/dsp-core   no_std, kein Wissen über Plugin, UI, Dateien, OS
crates/render     Offline-Renderer (std): WAV-Ausgabe, Hörvergleiche, Messungen
crates/plugin     Pluginadapter (std): Hostparameter, MIDI, Zustand, Sampleladen
crates/ui         Oberfläche (std): erst nach Hostprototyp
spikes/           Wegwerf-Machbarkeitsprüfungen (Etappe 1), nicht Teil des Workspace
```

Abhängigkeitsrichtung (nur in diese Richtung erlaubt):

```text
plugin → dsp-core        render → dsp-core
ui → (Parameter-/Telemetrietypen aus dsp-core)
dsp-core → nichts außer core (und optional alloc)
```

Abhängigkeiten von `dsp-core`: nur `libm 0.2.16` (Lizenz MIT; ersetzt die in `core` fehlenden Funktionen `tanf`, `expf`, `powf`, `sinf`, `exp2f`, `sqrtf`, `tanhf`). Neue Abhängigkeiten werden hier mit Version und Lizenz festgehalten.

Regeln:

1. `dsp-core` importiert kein Framework, kein `std`, keine Dateitypen.
2. Frameworktypen (Param-Typen, Buffer-Typen des Plugin-Frameworks) enden in `crates/plugin`.
3. `render` und `plugin` rufen denselben `Engine::process` auf. Eine Klangabweichung zwischen Offline-Render und Host ist damit ein Fehler, keine Konfiguration.
4. Die Dateien aus PLAN.md (`lib, params, exciter, resonator, grain, memory, voice`) werden erst angelegt, wenn die jeweilige Etappe sie braucht.

### 3.1 Speicher im `no_std`-Core [Offen, Empfehlung in 12]

Der Core darf im Audiopfad nicht allozieren. Zwei Wege für die Pufferhaltung:

- **(A)** Feature `alloc`: Puffer werden in `Engine::new(config)` einmalig als `Box<[f32]>` angelegt, nie in `process`.
- **(B)** Speicher von außen: Der Core arbeitet auf übergebenen `&mut [f32]`-Slices; der Aufrufer (Plugin: Heap, Firmware: `static`) besitzt sie.

Empfehlung: A für Desktop, mit einer kleinen `Storage`-Abstraktion, die B später ohne Änderung der DSP-Logik erlaubt.

---

## 4. Signalfluss

```text
Sample ─► Grain-Pool ─┐
                      ├─► Anregungsmischung ─► Resonator ─► Ausgang (Stimmenmix)
Memory-Grains ────────┘                           │
      ▲                                           │
      └── Memory-Speicher ◄── Schreibpfad ◄───────┘
```

Alle Blöcke laufen pro Stimme. Der Stimmenmix summiert danach.

### 4.1 Rückführung (Gedächtnis) [vorbehaltlich Hörtest]

*Für Etappe 4 festgelegt und präzisiert in Abschnitt 17 (Schreiben läuft immer, Lesen vor Schreiben, Gedächtnis überlebt Noten).*

Drei getrennte Schritte, jeder mit eigenem Zustand:

1. **Schreiben:** Der Resonatorausgang des *vorigen* Samples wird, skaliert mit `memory`, durch Hochpass (DC-Entfernung) und eine weiche, pegelbegrenzende Kennlinie in den Ringpuffer der Stimme geschrieben.
2. **Lesen:** Memory-Grains lesen aus demselben Ringpuffer. Lesepositionen liegen immer hinter der Schreibposition (Mindestabstand: eine Blockgröße, nie weniger als ein Sample). Es entsteht keine algebraische Schleife.
3. **Mischen:** Beitrag der Memory-Grains und der Sample-Grains werden getrennt gewichtet und dann dem Resonator zugeführt. Die Ausgangsmischung liest den Resonator, nicht den Memory-Puffer.

Stabilitätsanforderung: Die Schleifenverstärkung des Rückwegs bleibt im gesamten Parameterbereich unter 1, *ohne* sich auf den Ausgangslimiter zu verlassen. Der Nachweis erfolgt per Test mit Dauerton und Extremparametern (siehe 10).

*Stand Etappe 2:* `limiter::soft_limit` liegt am Ausgang der Stimme (unter 0,8 transparent, Asymptote 1,0, `NaN` → 0, ±∞ → ±1). Er schützt vor der Summation bei schnellem Neuanschlagen (ohne ihn: Spitze 6,8 bei 200 Anschlägen in 0,4 s mit Decay 10 s) und **belegt keine Stabilität eines Rückwegs**. Der Resonator ist linear und wird getrennt getestet (`resonator.rs::output_stays_bounded_for_a_unit_impulse_over_the_parameter_grid`). Für das Gedächtnis (Etappe 4) gilt weiter die Anforderung oben.

### 4.2 Resonator [Vorschlag]

- Modalbank mit fester Obergrenze `MAX_MODES` pro Stimme (Startwert 32). Jeder Mode ist ein Zweipol-Bandpass in TPT-Struktur (stabil bei schneller Parametermodulation).
- `material` interpoliert zwischen Frequenzverhältnistabellen (harmonisch → Saite/Rohr → Stab/Platte → inharmonisch/metallisch). Die Tabellen sind Daten mit dokumentierter Herkunft; keine Übernahme von Mutable-Code oder Tabellen ohne Lizenzprüfung (PLAN.md: Rechte klären).
- `decay` setzt die Grundausklingzeit. `brightness` verkürzt hohe Moden relativ zu tiefen.
- Moden oberhalb von 0,45 × Samplerate werden abgeschaltet.
- Energiegrenze: Koeffizienten werden so beschränkt, dass jeder Pol innerhalb des Einheitskreises liegt, auch bei `decay` am Maximum.

*Umgesetzt in Etappe 2* (`crates/dsp-core/src/resonator.rs`, `voice.rs`, `exciter.rs`, `modes.rs`), mit Präzisierungen gegenüber dem ersten Entwurf:

- **Normierung:** Die TPT-Impulsantwort erreicht nach zwei Samples die doppelte Anfangsamplitude. Die Modenverstärkung ist `weight / (2 * a2)`, damit `weight` die Spitzenamplitude des Klingens ist (`mode.rs::unit_impulse_rings_with_peak_amplitude_equal_to_weight`).
- **Umstimmen im Betrieb:** `ic1` wird beim Umkonfigurieren mit `a2_neu / a2_alt` skaliert. Ohne das wächst die Lautstärke beim Absenken der Frequenz ungefähr mit 1/f, zwei Oktaven tiefer um den Faktor 4 (`voice.rs::abrupt_parameter_jumps_glide_instead_of_clicking`).
- **Rauschnormierung:** Dauerrauschen in einen Resonator mit Abklingzeit T60 klingt `sqrt(fs · T60 / 27,6)`-mal lauter. Die Stimme skaliert nur das Rauschen mit `sqrt(27,6 / (fs · decay))`, damit `noise = 1` bei Decay 0,05–10 s innerhalb eines Faktors 2 gleich laut bleibt (`voice.rs::sustained_noise_has_similar_loudness_for_short_and_long_decay_times`).
- **Control-Rate:** Die Modalbank wird alle `CONTROL_PERIOD = 32` Samples neu berechnet; Glättung 20 ms (Tune, Material, Brightness, Level) und 10 ms (Decay).
- **Materialtabelle „Platte“:** `n^1,6 + 0,4·sin(2,399·n)`, normiert auf Mode 1. Eine multiplikative Störung verletzte die Monotonie und wurde verworfen (`modes.rs::every_table_starts_at_one_and_rises_strictly`).
- **Stimmenende:** Eine Stimme schaltet sich ab, wenn der Ausgang 0,1 s lang unter 1e‑6 liegt, und schreibt danach exakte Nullen (`voice_switches_itself_off_and_then_writes_exact_zeros`).
- **Dämpfung exakt:** `k = (1+g²)/g · tanh(ln1000/(T60·fs))` aus dem Polradius des TPT-Filters; die einfache Formel `ln1000/(π·f·T60)` ließ hohe Moden bei 12 kHz in 0,4 s nur 15 statt 24 dB fallen (`mode.rs::decay_time_is_accurate_up_to_the_frequency_limit`).
- **Start aus der Stille:** `note_on` rastet die Parameterglätter ein, wenn die Stimme still war; sonst gleiten bei Stille gesetzte Parameter bis ca. 100 ms in die erste Note (`voice.rs::first_note_after_set_params_in_silence_starts_at_the_final_values`).
- **Zufall und Reset:** Pro Stimme läuft ein Pcg32-Strom aus dem Seed (nicht je Note-on-Zähler, wie im ersten Entwurf). `Engine::reset()` setzt ihn, die Glätter und den Control-Zähler zurück; gleiche Ereignisse ergeben danach bitgleiche Ausgabe (`voice.rs::reset_restores_a_fresh_engine_bit_exactly`).
- **Samplerate vom Host:** Werte unter 1000 Hz sowie NaN/∞ werden auf 48 000 Hz gesetzt (`params::sanitize_sample_rate`), damit im Audiopfad nichts panikt (`robustness.rs::invalid_sample_rates_never_panic_and_stay_finite`).
- **Nicht endliche Eingaben:** Parameter, Anschlagstärke und Resonatorform werden bereinigt; der Ausgang ist immer endlich (`params.rs`, `resonator.rs::non_finite_shape_silences_the_resonator_instead_of_poisoning_it`).

### 4.3 Grain-Sampler [Vorschlag; für Etappe 3 in Abschnitt 15 festgelegt]

- Fester Grain-Pool pro Stimme (Startwert 16).
- Grain-Parameter: Startposition im Sample, Dauer, Abspielrate, Fenster (Hann als Standard), Dichte (Grains/s) mit Jitter.
- Interpolation beim Lesen: linear als Start; Kubisch nur bei hörbarem Bedarf.
- Samplepitch und MIDI: `rate = 2^((note − root_note)/12)` gemischt mit der freien Rate über `order` (Abschnitt 4.4). `root_note` ist ein Parameter (Standard 60). Es gibt keine automatische Tonhöhenerkennung.
- Sampleposition außerhalb der Datei wird auf Grenzen geklammert; kurze Samples (< Grain-Dauer) verkürzen die Grain-Dauer.

### 4.4 „Order“ [Vorschlag, laut PLAN.md Etappe 4]

*Für Etappe 4 ersetzt durch Abschnitt 17.1: Order nutzt die gemerkte Aufnahmenote statt `memory_root`, Mischung in Halbtönen.*

`order` ∈ [0, 1] blendet stufenlos die Abspielrate der Memory-Grains:
`rate = lerp(free_rate, pitch_rate, order)`
mit `pitch_rate = 2^((note − memory_root)/12)`. Keine Tonhöhenanalyse. Wird im Hörtest bewertet; Alternativen werden dokumentiert, nicht vorab gebaut.

---

## 5. DSP-Schnittstellen [Vorschlag]

Signaturen sind Skizzen; Typen werden mit der ersten Implementierung festgeschrieben.

*Stand Etappe 2:* Umgesetzt ist die mono-Teilmenge `Engine::process(&mut self, events: &[TimedEvent], out: &mut [f32])` ohne `SampleView`, Telemetrie, Sustain und Pitchbend (`crates/dsp-core/src/engine.rs`). `EventKind` kennt `NoteOn`, `NoteOff { note }` (wirkt nur für die laufende Note) und `AllSoundOff`. Ereignisse jenseits des Blockendes wirken am Blockende, unsortierte Ereignisse in der angegebenen Reihenfolge. Die Ausgabe ist bitgleich für jede Blockgröße (`voice.rs::output_is_bit_identical_for_every_block_size`). Die vollständige Signatur kommt mit Etappe 3 (Sample) und 5 (Stimmen, MIDI).

```rust
// crates/dsp-core/src/lib.rs
pub struct EngineConfig {
    pub sample_rate: f32,
    pub max_block: usize,
    pub voices: usize,        // <= MAX_VOICES
    pub memory_seconds: f32,  // pro Stimme
    pub seed: u64,
}

pub struct Engine { /* Puffer vorab reserviert */ }

impl Engine {
    pub fn new(cfg: EngineConfig) -> Engine;      // darf allozieren
    pub fn reset(&mut self);                      // Stimmen und Gedächtnis leeren
    pub fn set_params(&mut self, p: &ParamSnapshot);
    pub fn process(
        &mut self,
        events: &[TimedEvent],                    // nach Samplepos sortiert
        sample: SampleView<'_>,                   // read-only, vom Aufrufer gehalten
        out_l: &mut [f32],
        out_r: &mut [f32],
        telemetry: &mut Telemetry,                // Schreibziel, wird nur gefüllt
    );                                            // keine Allokation, kein Lock
}

pub struct TimedEvent { pub offset: u32, pub kind: EventKind }
pub enum EventKind {
    NoteOn { note: u8, velocity: f32 },
    NoteOff { note: u8 },
    Sustain(bool),
    PitchBend(f32),            // -1.0 ..= 1.0
    AllNotesOff,
    AllSoundOff,
}

pub struct SampleView<'a> {
    pub data: &'a [f32],       // mono
    pub sample_rate: f32,
    pub generation: u32,       // erhöht sich bei jedem neuen Sample
}
```

Randbedingungen:

- `process` ist wiederholbar: gleiche `EngineConfig`, Events, Parameter und Sample ergeben gleiche Ausgabe.
- Parameter werden pro Block als Snapshot übergeben und im Core pro Sample geglättet (Einpol-Glättung, Zeitkonstante 5–20 ms, parameterabhängig).
- NaN/Inf am Ausgang: im Debug-Build `debug_assert!`, im Release wird der Block auf Stille gesetzt und der Engine-Zustand zurückgesetzt. Das Verhalten wird per Test belegt.
- Zufall: PCG32 (oder gleichwertig), Stream pro Stimme aus `seed`, Stimmenindex und Note-on-Zähler. Damit sind Hörvergleiche reproduzierbar.

---

## 6. Parameter [Vorschlag, Bereiche per Hörtest]

IDs sind **stabil und werden nie wiederverwendet**. Neue Parameter erhalten die nächste freie ID. Gelöschte IDs bleiben reserviert.

| ID | Name | Bereich | Standard | Anmerkung |
|---|---|---|---|---|
| 1 | Material | 0–1 | 0.3 | Modentabelle |
| 2 | Excite | 0–1 | 0.5 | Anteil/Pegel der Anregung |
| 3 | Grain Position | 0–1 | 0.0 | Position im Sample |
| 4 | Grain Size | 5–500 ms | 60 | exponentiell |
| 5 | Grain Density | 1–100 /s | 20 | exponentiell |
| 6 | Memory | 0–1 | 0.0 | 0 = Rückführung aus |
| 7 | Order | 0–1 | 0.5 | siehe 4.4 |
| 8 | Decay | 0.05–10 s | 1.5 | exponentiell |
| 9 | Brightness | 0–1 | 0.6 | |
| 10 | Tune | ±24 Halbtöne | 0 | |
| 11 | Sample Root | 0–127 | 60 | MIDI-Note |
| 12 | Grain Jitter | 0–1 | 0.2 | |
| 13 | Env Attack | 0–2 s | 0.005 | |
| 14 | Env Release | 0.01–5 s | 0.3 | |
| 15 | Level | −inf–0 dB | −6 | |
| 16 | Pitchbend Range | 0–12 Halbtöne | 2 | |
| 17 | Seed | 0–65535 | 0 | wirkt auf Zufall, nicht automatisierbar |
| 18 | Freeze | Aus/An | Aus | hält Schreibzeiger des Gedächtnisses an |

Die Modulationsquelle aus Etappe 5 (eine LFO oder zufällige Quelle) erhält erst dann IDs, wenn sie festgelegt ist.

---

## 7. Stimmen und MIDI

[Vorschlag, Arbeitsziel vier Stimmen, nach Messung anpassen]

- Note-on/off sample-genau über `TimedEvent.offset`.
- Velocity steuert Anregungspegel; Mapping wird im Hörtest festgelegt.
- Sustain (CC64): Note-off wird gemerkt, Stimme läuft bis Pedal-off in den Release.
- Pitchbend wirkt auf Resonatorstimmung aller aktiven Stimmen.
- `AllNotesOff` (CC123) startet Release; `AllSoundOff` (CC120) blendet in ≤ 10 ms aus. Beide lassen keine Stimme hängen.
- **Stimmenklau:** zuerst die älteste Stimme im Release, dann die älteste gehaltene Stimme. Die geklaute Stimme blendet in 5 ms aus, danach werden Resonator und Memory-Puffer *dieser* Stimme zurückgesetzt, dann beginnt die neue Note. Die Fadezeit ist ein Startwert.
- Gleiche Note erneut gespielt: neue Stimme (kein Retrigger der alten).
- Memory ist **pro Stimme** (PLAN.md, Etappe 4). Ein gemeinsames Gedächtnis wird später als getrennter Versuch verglichen.

---

## 8. Samplebesitz und Persistenz

### 8.1 Besitz [Vorschlag]

- Dekodierung und Vorbereitung laufen auf einem Ladethread in `crates/plugin`: PCM-WAV (16/24-bit Integer, 32-bit Float), Mischung nach Mono, Sampleraten-Anpassung vorab auf die Engine-Rate oder Speicherung mit Originalrate und Konvertierung im Grain-Lesepfad (Entscheidung offen, siehe 12).
- Das fertige Sample liegt unveränderlich in einem `Arc<[f32]>`. Übergabe an den Audiothread über einen lock-freien Einzelslot (atomarer Austausch). Der Audiothread hält während eines Blocks einen eigenen Verweis; die Freigabe des alten Samples geschieht auf dem Ladethread, nie im Audiopfad.
- **Beobachtung aus dem Spike (nice-plug 0.4.2):** Persistierte Felder werden nach `setState` direkt in die `Params` geschrieben, ohne anschließendes `reset()`. Der Zustandsladepfad schreibt also *nicht* in unseren Audio-Besitz. Wir deserialisieren das Sample in ein eigenes Feld, bereiten es auf dem Ladethread vor und übergeben es per Einzelslot; die rohen Persistenzdaten werden vom Audiothread nie gelesen. Quelle: `docs/framework-decision.md`, Abschnitt 8.
- Harte Obergrenze: 16 MiB dekodierte Daten (Startwert, per Messung anpassbar). Größere Dateien werden abgelehnt, mit Fehlermeldung in der UI.
- Leere, ungültige oder nicht unterstützte Dateien: bisheriges Sample bleibt aktiv, es gibt eine Fehlermeldung.

### 8.2 Samplewechsel bei laufenden Stimmen

Neue `generation` im `SampleView`. Aktive Sample-Grains werden in 5–10 ms ausgeblendet und nicht fortgesetzt; neue Grains lesen vom neuen Sample. Das Memory-Material bleibt bestehen (es ist Resonatorklang, kein Sampleverweis).

### 8.3 Zustand [Vorschlag]

```text
magic "ERGR" | schema_version u32 | param_count u32
{ param_id u32, value f32 }*       (nicht Vorhandenes wird ignoriert, Fehlendes erhält Standard)
seed u64
sample_present u8
  sample_rate f32 | frame_count u32 | content_hash [u8; 32] | name (UTF-8)
  PCM-Daten f32 (eingebettet)
```

- Das Sample wird **im Projekt eingebettet** (Empfehlung, siehe 12), weil Dateipfade beim Projektumzug brechen. Fehlt es trotzdem (beschädigter Zustand), erscheint ein sichtbarer Fehler; es wird nicht still ein anderes Sample eingesetzt.
- Live-Klanggedächtnis wird **nicht** gespeichert. Recall startet mit `Engine::reset()`.
- Migration: Eine Funktion pro Schemasprung (`v1→v2` …), jeweils mit Test gegen eine eingecheckte Zustandsdatei der alten Version.

---

## 9. Telemetrie und Oberfläche

- Der Core füllt pro Block ein kleines, festes `Telemetry`-Struct: Energie in 16 Frequenzbändern (aus Modenenergie), Zahl aktiver Grains und deren normierte Positionen (max. 32), Füllstand/RMS des Gedächtnisses.
- Das Plugin schreibt Frames in einen begrenzten SPSC-Ringpuffer. Ist er voll, wird verworfen; der Audiopfad wartet nie.
- Die UI liest den neuesten Frame. Das Display zeigt nur diese Messwerte.
- UI-Framework wird erst nach funktionierendem Hostprototyp gewählt (Kriterien: PLAN.md). Kandidaten, die der Hostprototyp berücksichtigt: egui, Iced, Slint [Ungeprüft für Ableton-Fensterlebenszyklus].

---

## 10. Teststrategie des Cores

Alle Tests laufen ohne Host über `crates/render` oder als Rust-Tests in `crates/dsp-core/tests/`.

| Bereich | Prüfung |
|---|---|
| Numerik | Kein NaN/Inf über Parameterextreme; Ausgang beschränkt |
| Resonator | Impulsantwort klingt aus (Energie unter −90 dB nach definierter Zeit bei jedem `decay`); Stimmung auf ±5 Cent |
| Reglerknackser | Parametersprung erzeugt keinen Sprung größer als definierter Schwellwert im Ausgang |
| Sampleraten | 44,1 / 48 / 96 kHz, Blockgrößen 1, 32, 64, 512, 4096 liefern bis auf Rundung dasselbe Ergebnis |
| Grains | Leeres Sample, 1-Sample-Sample, Positionen an den Rändern, Wechsel bei laufenden Stimmen |
| Gedächtnis | Dauerton 60 s bei `memory`, `order`, `decay` am Maximum: Pegel bleibt unter Grenze, kein DC-Drift |
| Stimmen | Schnelle Wiederholungen, Akkorde, Sustain plus Stimmenmangel, `AllNotesOff`: alle Stimmen enden |
| Reproduzierbarkeit | Gleiche Eingabe und Seed liefern bitgleiche Ausgabe |
| Kostenmessung | CPU-Zeit pro Block und Speicherbedarf am Desktop; **keine** Ableitung für Hardware |

---

## 11. Etappe 1: Plan für den Testplugin-Versuch

Ziel: Nachweis, dass ein in Rust gebautes VST3 in Ableton Live 11.3.43 lädt, spielt, automatisierbar ist und Projekt-Recall übersteht. Kein Synthpanel, kein DSP-Core.

### 11.1 Aufbau [Vorschlag]

Zwei isolierte Wegwerf-Crates, getrennt vom zukünftigen Workspace:

```text
spikes/vst3-nice-plug/    Kandidat A: nice-plug
spikes/vst3-vst3-rs/      Kandidat B: direkt vst3-rs (nur wenn A scheitert oder aus Lizenzgründen ausscheidet)
```

Inhalt je Spike: ein Instrument mit einem Sinus, der auf MIDI-Noten reagiert, einem automatisierbaren Parameter (Pegel) und einem Zustandsfeld, das Projekt-Recall prüft. Ein minimales Fenster (egui oder Äquivalent) wird in einem **zweiten** Schritt ergänzt, erst nachdem Laden, Spielen und Automation funktionieren.

### 11.2 Vorabprüfungen (lesend, vor dem ersten Build)

1. **Dependencylizenzen:** `cargo tree` und `cargo deny check licenses` für jeden Kandidaten. Ergebnis (Lizenz je Crate, GPL ja/nein) kommt in `docs/framework-decision.md`.
2. **Bindings-Lizenz festhalten:** *Erledigt am 2. Oktober 2026.* nice-plug nutzt `vst3 0.3.0` (MIT OR Apache-2.0); im aufgelösten Baum (84 Pakete) kein GPL/LGPL/AGPL und kein `vst3-sys`. `BillyDM/nih-plug` und `nice-plug` zeigten am selben Tag denselben Commit `e60b5db`, es ist ein Projekt. Details und Grenzen: `docs/framework-decision.md`, Abschnitt 2.
3. **Revision festschreiben:** Commit-Hash und Datum je Kandidat.
4. **Bundler:** *Erledigt.* `cargo xtask bundle <package> --release`; auf macOS ad-hoc-Signierung (`codesign -f -s -`) eingebaut. Universal-Builds brauchen `rustup` und bleiben zurückgestellt. Ob das Bundle in Live lädt, zeigt erst der Hosttest.
5. **Steinberg-Header:** *Erledigt für die Quelle der Bindings.* `vst3_pluginterfaces` trägt „MIT License, Copyright (c) 2025, Steinberg Media Technologies GmbH“. Die generierten Bindings im Crate enthalten diesen Hinweis nicht; er gehört in ein späteres `THIRD_PARTY_NOTICES`. Marken- und Kennzeichnungspflichten vor Veröffentlichung gegen Steinbergs Hinweise prüfen.
6. **Neu, offen:** `nice-plug` ist laut README auf macOS nur „limited“ getestet und als „experimental“ eingestuft; seit 2026-07-29 erschienen fünf Versionen. Die Revision wird exakt gepinnt (`e60b5db`, v0.4.2).

### 11.3 Hosttest-Matrix (Ableton Live 11.3.43, macOS arm64)

| # | Prüfung | Beobachtung wird protokolliert |
|---|---|---|
| 1 | Bundle in `~/Library/Audio/Plug-Ins/VST3/` ablegen, Live neu scannen | Plugin sichtbar? |
| 2 | Auf MIDI-Spur laden, Noten spielen | Ton hörbar, korrekte Tonhöhe |
| 3 | Pegel-Parameter in Live automatisieren | Automationskurve wird gefahren |
| 4 | Projekt speichern, Live schließen, öffnen | Zustand wiederhergestellt |
| 5 | Plugin duplizieren, löschen, rückgängig | kein Absturz |
| 6 | Fenster mehrfach öffnen und schließen (nach Schritt 2 mit UI) | kein Absturz, kein Hänger |
| 7 | Blockgröße und Samplerate wechseln (44,1/48/96 kHz) | Ton bleibt korrekt |
| 8 | `pluginval` (strict-Stufe wählen und festhalten) | Ergebnis als Zusatzbeleg, kein Ersatz für 1–7 |

### 11.4 Abnahme

Etappe 1 gilt als bestanden, wenn die Matrix 1–7 in Live ohne Absturz und ohne Zustandsverlust läuft und die Dependencylizenzen belegt sind. Reason, Windows und Linux sind nicht Teil dieser Abnahme und werden **nicht** als geprüft ausgewiesen.

Der Befund (nicht der Entscheid) wird vorgelegt, bevor Etappe 2 beginnt (PLAN.md, Arbeitsweise Punkt 3).

---

## 12. Offene Entscheidungen mit Empfehlung

| # | Entscheidung | Empfehlung | Begründung |
|---|---|---|---|
| E1 | Pluginframework | **Festgelegt am 2. Oktober 2026:** nice-plug 0.4.2 (`e60b5db`), Einschränkungen in `framework-decision.md` Abschnitt 11 | Spike in Live bestanden (Laden, MIDI, Automation, Recall, Fenster) |
| E2 | Sprachumfang Core-Speicher (3.1) | `alloc` auf Desktop, `Storage`-Abstraktion für spätere Firmware | Einfach heute, keine Sackgasse für Hardware |
| E3 | Sample im Zustand (8.3) | Einbetten, 16-MiB-Grenze | Projekt-Recall bleibt portabel |
| E4 | Sampleratenkonvertierung (8.1) | **Festgelegt für Etappe 3 (Abschnitt 15):** beim Laden auf Engine-Rate wandeln (gefenstertes Sinc), bei Ratenwechsel neu laden | Einfacherer Grain-Lesepfad |
| E5 | Produktidentität | Nach dem Hörtest in Etappe 4 entscheiden | PLAN.md: Gedächtnis ist Hypothese, nicht gewählt |
| E6 | Windows/Linux-Prüfung | Sobald `rustup` und Targets oder CI vorhanden sind; bis dahin „nicht geprüft“ | Nutzerentscheidung: Targets zunächst nur lokal |
| E7 | After Later Audio (PLAN.md) | Nutzer klärt, welches Modul gemeint ist, bevor es als Referenz zählt | In PLAN.md bereits als offen vermerkt |

---

## 13. Arbeitsteilung Claude / Codex

[Vorschlag, nach Freigabe durch den Nutzer]

| Bereich | Verantwortlich | Prüft |
|---|---|---|
| `docs/design.md`, `docs/framework-decision.md` | Claude | Codex |
| `spikes/vst3-nice-plug/` | Claude | Codex |
| `spikes/vst3-vst3-rs/` | Codex | Claude |
| `crates/dsp-core/` (ab Etappe 2) | Claude | Codex |
| `crates/render/` (ab Etappe 2) | Codex | Claude |

Regeln: Niemand ändert Dateien eines anderen Bereichs ohne Absprache. Vorhandene Änderungen werden erhalten. Neue Dependencies, Architekturwechsel und Klangentscheidungen werden in `docs/` festgehalten, bevor sie in Code landen.

---

## 14. Nächste Schritte

1. ~~Freigabe dieses Entwurfs~~ — erteilt am 2. Oktober 2026.
2. ~~Vorabprüfungen aus 11.2~~ — erledigt, Ergebnis in `docs/framework-decision.md` (Entwurf).
3. ~~`spikes/vst3-nice-plug/` anlegen~~ — angelegt und gebaut, `pluginval` Stufe 5 und 10 bestanden (Abschnitt 8 in `framework-decision.md`). Minimales egui-Fenster gebaut, `pluginval` Stufe 5/10 inkl. Editor-Tests bestanden, Fenster in Live bestanden (Abschnitt 10 in `framework-decision.md`).
4. ~~Hosttest-Matrix in Live 11.3.43~~ — durchgeführt, bestanden (Abschnitte 8.2, 8.3, 10.4 in `framework-decision.md`).
5. ~~Befund vorlegen~~ — erledigt; E1 festgelegt (Abschnitt 11).
6. Etappe 2 (Resonator) — umgesetzt auf Branch `etappe-2-resonator`: 68 Tests grün, Messwerte und Abnahmetabelle in `docs/sound-evaluation.md`. Hörurteil des Nutzers am 2. Oktober 2026: „Alle drei brauchbar“ (Abnahme erfüllt, Einzelurteile liegen nicht vor). Etappe 3 (granulare Sampleanregung): umgesetzt auf Branch `etappe-3-grains`, 157 Tests grün, Messwerte und Abnahmetabelle in `docs/sound-evaluation-grains.md`. Hörurteil des Nutzers am 3. Oktober 2026: „Alle drei brauchbar“ (Abnahme erfüllt); Lautheit bleibt dokumentiert (keine sample-abhängige Normierung).

---

## 15. Etappe 3: Granulare Sampleanregung [umgesetzt; Entwurf am 2. Oktober 2026 bestätigt, Befunde der Umsetzung in 15.9]

Grundlage: PLAN.md, Etappe 3. Der Resonator aus Etappe 2 bleibt unverändert (Hörurteil: „Alle drei brauchbar“). Dieser Abschnitt ergänzt 4.3 und 8.1 und ersetzt dort Skizzen durch festgelegte Schnittstellen. Werte mit [Startwert] werden im Hörtest und per Messung bestätigt oder angepasst.

### 15.1 Entscheidungen

| Thema | Entscheidung |
|---|---|
| Rolle der Grains | **Anregung des Resonators.** Der Grain-Strom wird dort eingespeist, wo bisher Impuls und Rauschen hineingehen. Er ist nicht direkt hörbar. |
| Samplepitch gegenüber MIDI-Note | Parameter `key_follow` 0..1, **Standard 0**. Rate = `2^((rate_semitones + key_follow · (note − root_note)) / 12)`. `root_note` Standard 60. Keine Tonhöhenerkennung; Rauschen und ungestimmte Aufnahmen funktionieren. |
| Testbedienung | **Renderer mit Parameterdatei** (`ergr-render grains`). Eine interaktive Oberfläche (Plugin-Fenster, Dateidialog) folgt erst mit dem Pluginadapter (Etappe 5/6). |
| Kanalbehandlung | Mehrkanal wird per **Mittelwert** zu Mono gemischt [Startwert]. |
| Sampleratenkonvertierung | Beim **Laden** auf die Engine-Rate, mit gefenstertem Sinc [Startwert]. Das legt Entscheidung E4 (Abschnitt 12) fest. |
| Größengrenze | 16 MiB dekodiert und nach der Wandlung, 32 MiB Dateigröße vor dem Einlesen (siehe 15.3) [Startwert]. |
| Pool | 16 Grains pro Stimme, Hann-Fenster aus Tabelle, lineare Interpolation [Startwert]. |
| Pegel | `level`, feste Verstärkung 2,5, Normierung auf Abklingzeit und Überlappung [Startwert]; Grenzen siehe 15.4. |
| Samplewechsel | Aktive Grains halten ihren letzten Wert und blenden ihn in 8 ms aus [Startwert]; siehe 15.4. |
| Testsamples | Synthetisch aus dem Renderer (`synth:noise`, `synth:click`, `synth:sine`); eigene WAV-Dateien über Pfad. Keine fremden Referenzsamples ohne geklärte Nutzungsrechte (PLAN.md, Arbeitsweise 8). |

### 15.2 Teilsysteme und Abhängigkeiten

```text
crates/sample   (std)      WAV lesen, zu Mono mischen, auf Engine-Rate wandeln, Fehler melden
crates/dsp-core (no_std)   SampleView, GrainParams, GrainPool, Einspeisung in die Stimme
crates/render   (std)      Parameterdatei, Synthesesamples, Befehl `grains`
```

Richtung: `render → sample → (nichts aus dsp-core)`, `render → dsp-core`. `ergr-sample` kennt den DSP-Kern nicht und umgekehrt; `render` verbindet beide, indem es `Sample::data` als `SampleView` übergibt. Dateiarbeit bleibt damit außerhalb der Audioberechnung (PLAN.md, Abnahme Etappe 3). `ergr-sample` hat keine Abhängigkeiten.

### 15.3 Sampleimport (`crates/sample`)

```rust
pub struct Sample { pub data: Vec<f32>, pub sample_rate: f32 } // mono, auf Zielrate gewandelt
pub enum SampleError { Io(String), NotRiffWave, UnsupportedFormat(String), NoChannels, Empty,
                       Truncated, TooLarge { bytes: u64, limit: u64 } }
pub const MAX_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_FILE_BYTES: u64 = 2 * MAX_BYTES;                               // Dateigröße vor dem Einlesen

pub fn decode_wav(bytes: &[u8]) -> Result<Decoded, SampleError>;          // interleaved f32 + channels + rate
pub fn mix_to_mono(d: &Decoded) -> Vec<f32>;
pub fn resample(data: &[f32], from_rate: f32, to_rate: f32) -> Result<Vec<f32>, SampleError>;
pub fn load(path: &Path, target_rate: f32) -> Result<Sample, SampleError>;
```

- Formate: PCM 16, 24 und 32 Bit Integer, 32 Bit Float, auch `WAVE_FORMAT_EXTENSIBLE`. Float-Werte werden auf ±16 begrenzt (24 dB über Vollaussteuerung), nicht endliche zu 0: riesige Werte einer beschädigten Datei würden beim Mischen zu `inf` und beim Wandeln zu `NaN`. 8 Bit, ADPCM, A-/µ-Law, 64 Bit und alle anderen Formate ergeben `UnsupportedFormat`.
- Chunks werden mit Paddingbyte gelesen; unbekannte Chunks (`LIST`, `fact`, …) werden übersprungen.
- **Größenprüfung vor der Allokation:** `frames · channels · 4 ≤ MAX_BYTES` aus dem Header; danach nach der Wandlung `Ausgabe · 4 ≤ MAX_BYTES`. Damit kann ein manipulierter Header keinen großen Speicher belegen, und Hochrechnen von 8 kHz auf 96 kHz sprengt die Grenze nicht unbemerkt.
- `data`-Chunk länger als die Datei → `Truncated` (kein stilles Teilladen). Null Frames → `Empty`. Null Kanäle → `NoChannels`.
- Samples mit nur einem Frame sind gültig (siehe 15.4).
- Die Fehlermeldungen sind für Menschen lesbar (`Display`), nennen die Ursache und, wo sinnvoll, die Zahl (z. B. Größe und Grenze).

### 15.4 Grain-Pool (`crates/dsp-core/src/grain.rs`)

```rust
pub struct SampleView<'a> { pub data: &'a [f32], pub sample_rate: f32, pub generation: u32 }
impl SampleView<'static> { pub const EMPTY: SampleView<'static> = /* data: &[], rate 48000, generation 0 */; }

pub struct GrainParams {           // in VoiceParams.grains; Bereiche und sanitized() wie bei den übrigen Parametern
    pub level: f32,                // 0..=1, Standard 0 (aus): Etappe-2-Verhalten bleibt unverändert
    pub position: f32,             // 0..=1, Standard 0
    pub size_ms: f32,              // 5..=500, Standard 60
    pub density: f32,              // 1..=100 Grains/s, Standard 20
    pub jitter: f32,               // 0..=1, Standard 0.2
    pub rate_semitones: f32,       // -24..=24, Standard 0
    pub key_follow: f32,           // 0..=1, Standard 0
    pub root_note: u8,             // 0..=127, Standard 60
}
pub const MAX_GRAINS: usize = 16;
pub struct GrainPool { /* feste Arrays */ }
```

- `Engine::process(events, sample: &SampleView<'_>, out)` — das Sample kommt pro Block vom Aufrufer; bestehende Aufrufe übergeben `&SampleView::EMPTY`.
- **Planung:** Abstand zweier Grains = `fs / density · (1 + jitter · u)`, `u` gleichverteilt in [−0,5; 0,5) aus dem Stimmen-Zufallsstrom. Höchstens ein Grain pro Sample; ist der Pool voll, wird der Grain ausgelassen (kein Überschreiben).
- **Start:** `start = clamp01(position + jitter · 0,1 · u2) · (len − 1)`.
- **Lesen:** Schrittweite `inc = rate · (sample.sample_rate / engine_rate)`; weicht die Samplerate des Samples von der Engine-Rate ab, ändert sich die Tonhöhe, es gibt keinen Fehler. Alle Indizes werden geklammert, Interpolation linear.
- **Länge:** `n = size_ms · fs / 1000`; die Grain-Dauer wird auf das verfügbare Restsample gekürzt (kein Wrap). Ergibt sich Länge < 2 Samples, wird der Grain nicht gestartet. Das Fenster läuft an beiden Enden auf 0, deshalb entsteht an Dateigrenzen kein Klick.
- **Leeres oder 1-Frame-Sample:** keine Grains, Ausgang exakt 0.
- **Sample-Werte:** Der Pool begrenzt gelesene Werte auf `SAMPLE_LIMIT = ±16`; `SampleView` ist öffentliche API und könnte beschädigte Daten tragen. Ohne Begrenzung klingt der Resonator nach 1e30 im Sample minutenlang nach.
- **Level 0:** Setzt der Aufrufer `grains.level` auf 0, verwirft `MonoVoice::set_params` laufende Grains (der Pool läuft bei Level 0 nicht weiter und die Stimme würde sonst nie still).
- **Pegel:** Die Summe der Grains wird mit `level`, einer festen Verstärkung `GRAIN_GAIN = 2,5`, der Anschlagstärke, der Rauschnormierung `sqrt(27,6 / (fs · decay_s))` (wie beim Rauschen, Abschnitt 4.2) und `1 / sqrt(max(Überlappung, 0,05))` mit `Überlappung = density · size_ms / 1000` skaliert [Startwert]. Tests: annähernd gleiche Lautstärke über Abklingzeit 0,1–5 s, Dichte 5–50 und Größe 20–200 ms (Faktor < 2), und `level = 1` klingt bei rauschartigem Material etwa so laut wie die Rauschanregung bei `noise = 1` (Faktor 0,6–1,7).
- **Grenzen der Pegelnormierung:** Sie geht von rauschartigem, unkorreliertem Material aus. Ein Ton, der genau auf einer Mode des Resonators liegt, wird kohärent aufsummiert und klingt um bis zu `sqrt(T60 · fs / 27,6)` lauter (bei T60 = 4 s etwa 80-fach); dann muss `level` sehr klein sein, oder das Sample wird gegen den Resonator verstimmt (`rate_semitones`). Dünnes, stoßhaftes Material (Klickfolge, einzelne Schläge) trägt wenig Energie und klingt sehr leise, auch voll ausgesteuert. Eine sample-abhängige Lautheitsnormierung ist nicht Teil von Etappe 3 und wird nach der Hörprobe entschieden.
- **Samplewechsel:** Ändert sich `generation`, **halten** alle aktiven Grains ihren letzten Wert und blenden ihn linear in 8 ms aus; sie lesen nicht weiter. Der erste Entwurf ließ sie aus dem neuen Sample weiterlesen; dabei springt die Ausgabe um den Unterschied der Inhalte (gemessen: 1,41 bei Rauschen gegen Rauschen). Das alte Sample steht dem Kern nicht mehr zur Verfügung, daher dieser Weg. Neue Grains lesen sofort vom neuen Sample. Ein kürzeres Sample ohne neue `generation` (Fehlverhalten des Aufrufers) ist sicher: alle Lesezugriffe werden geklammert.
- **Zustand:** `clear()` beendet alle Grains, `reseed()` setzt Zufallsstrom und Planungszähler zurück, `retrigger()` startet den nächsten Grain beim Anschlag sofort; `MonoVoice::reset()` ruft `clear` und `reseed` auf (gleiches Verhalten wie `Exciter` nach Etappe 2). Der Stimmen-Seed bestimmt die Folge. `started()`, `active_grains()` und `is_idle()` dienen Tests und der späteren Anzeige.
- **Echtzeit:** keine Allokation, feste Arrays, keine Sperren. Das Fenster ist eine Tabelle (257 Stützstellen) aus `libm::cosf`, einmal beim Erzeugen berechnet.

### 15.5 Testbedienung: `ergr-render grains`

`ergr-render grains <datei.txt> <aus.wav> [--block N]` liest eine Textdatei mit `schlüssel = wert`-Zeilen. Kommentar ab `#`, Leerzeilen erlaubt; ein unbekannter oder doppelter Schlüssel, ein fehlender Wert, eine ungültige oder nicht endliche Zahl oder ein Wert **außerhalb des Parameterbereichs** ergibt einen Fehler mit Zeilennummer (es wird nicht still geklemmt). Bei Fehlern entsteht keine Ausgabedatei.

```text
sample = synth:noise            # synth:noise | synth:click | synth:sine | Pfad zu einer WAV-Datei
seconds = 8
rate = 48000                    # 8000..=384000
seed = 1                        # u64, auch 0
material = 0.3                  # Stimme: Namen wie in VoiceParams (material, brightness, decay_s, release_s, tune_semitones, level)
brightness = 0.6
decay_s = 1.5
excite.impulse = 0              # Anregung: Namen wie in ExciteParams (impulse, noise, noise_decay_ms, noise_sustain)
grain.level = 1.0               # Grains: Namen wie in GrainParams
grain.position = 0.25
grain.size_ms = 60
grain.density = 20
grain.jitter = 0.2
grain.rate_semitones = 0
grain.key_follow = 0
grain.root_note = 60
note = 0.0 2.0 60 0.9           # Start(s) Länge(s) MIDI-Note Velocity; beliebig oft
```

Diese Datei ist zugleich die Dokumentation eines Hörvergleichs: zwei Dateien mit unterschiedlichen Werten ergeben zwei WAVs. Synthesesamples entstehen in der Engine-Rate: `noise` = weißes Rauschen 2 s (fester Seed), `click` = alle 0,25 s ein 5-ms-Rauschburst mit 1 ms Abklingzeit, 2 s, `sine` = 220 Hz, 2 s.

### 15.6 Tests

- **Loader:** gültige Dateien je Format (16/24/32 Int, 32 Float, Stereo, Extensible); kaputter Header, abgeschnitten, 0 Frames, 0 Kanäle, 8 Bit, ADPCM, Größe über dem Limit (nur aus dem Header, ohne Allokation), `data`-Chunk größer als die Datei, ungerade Chunk-Längen mit Padding, 24-Bit-Randwerte (−8388608 und 8388607), Mono-Mischung Stimme/Stereo-Gegenphase, Resampler (Frequenz bleibt erhalten, Länge stimmt, Rate gleich = identisch).
- **Grain-Pool:** Sample mit 0, 1 und 2 Frames, Grain länger als das Sample, Position 0 und 1, Dichte-Extreme, voller Pool, Rate-Extreme (±24 Halbtöne + Key Follow bei Note 0 und 127), Fenster endet bei 0, Pegel über Decay/Dichte/Größe, Reproduzierbarkeit mit Seed.
- **Engine:** Samplewechsel mitten im Ton ohne Sprung (Differenzmessung wie in Etappe 2), `level = 0` ist bitgleich zu Etappe 2, bitgleiche Ausgabe bei jeder Blockgröße, ein Sample mit anderer Samplerate ändert nur die Tonhöhe, kein Panic bei `generation`-Überlauf.
- **Renderer:** Parameterdatei (alle Schlüssel, Fehler mit Zeilennummer, Zahlenbereiche), Synthesesamples, Ende-zu-Ende: gleiche Datei ergibt bitgleiche WAV.
- **Messung:** Kosten mit Grains im Worst Case (16 aktive Grains, 32 Moden) auf diesem Rechner; keine Aussage über Hardware.

### 15.7 Abnahme (aus PLAN.md, Etappe 3)

Samplefragmente regen den Resonator hörbar sinnvoll an (Hörurteil des Nutzers); keine unbeabsichtigten Klicks oder unsicheren Speicherzugriffe an Samplegrenzen (Tests oben); Dateiarbeit bleibt außerhalb der Audioberechnung (Crate-Trennung, `dsp-core` ohne Dateizugriff). Hörproben: je ein Klang mit `synth:noise`, `synth:click` und, wenn gewünscht, einer eigenen WAV-Datei des Nutzers.

### 15.9 Befunde aus der Umsetzung (3. Oktober 2026)

Beim Nachbauen des Entwurfs mit Tests und Mutationsproben sind folgende Punkte entstanden; sie sind oben eingearbeitet.

1. **Samplewechsel:** Weiterlesen aus dem neuen Sample lässt die Ausgabe springen (gemessen 1,41). Lösung: Halten und Ausblenden (15.4).
2. **Pegelnormierung:** Mit der Untergrenze der Überlappung bei 1 schwankte der Pegel bei seltenen, kurzen Grains um den Faktor 5; mit 0,05 beträgt die Spanne 1,7. Die feste Verstärkung 2,5 folgt aus dem gemessenen Verhältnis von Rauschanregung zu Grains (2,0 bis 3,3).
3. **Klicks am Kornrand** werden vom Hann-Fenster verschluckt: Die erste Beispielszene `click_pulse` war stumm. Klickartiges Material muss mittig im Grain liegen.
4. **Resonante Töne und dünnes Material** weichen von der Rauschnormierung stark ab (15.4, Grenzen der Pegelnormierung). Offen bis zur Hörprobe.
5. **Prüfmittel:** `estimate_freq` liefert ohne Energie einen Wert nahe der Vorgabe. Für die Grain-Tests gilt `assert_tone_at`: Die Energie bei der erwarteten Frequenz muss mindestens 10-mal größer sein als bei 0,7× und 1,4×. Mutationsproben haben die Lücke aufgedeckt.
6. **Aus Etappe 2 nachgezogen:** `ergr-render presets` akzeptiert `--seed 0` und volle `u64`-Seeds.
7. **Kosten:** siehe `docs/sound-evaluation-grains.md` (nur dieser Rechner, keine Hardwareaussage).
8. **Schlussreview:** Die Stimme wurde nie still, wenn `grains.level` während laufender Grains auf 0 gesetzt wurde (behoben, Test `switching_the_grain_level_to_zero_during_the_release_still_lets_the_voice_end`). Die Engine-Tests „endlich und ≤ 1,0“ konnten wegen des Limiters nie scheitern; jetzt prüfen `grain_voices_always_end_in_exact_silence_after_note_off` und die Spitze unter dem Knick (bei Überlappung ≥ 1) Eigenschaften, die der Limiter nicht verdeckt. Seltene, kurze Grains bei kurzem Decay erreichen den Knick (Spitze 0,92 bei Überlappung 0,1).

### 15.8 Nicht Teil von Etappe 3

Stereo-Samples, Formate außer WAV, Tonhöhenerkennung, Sample im Projektzustand (Etappe 5), Speicher-Grains aus dem Klanggedächtnis (Etappe 4), interaktive Oberfläche.

---

## 16. Plugin-Update 1: Resonator und Grains spielbar in Ableton [umgesetzt; Entwurf am 3. Oktober 2026 bestätigt, Befunde der Umsetzung in 16.7]

Anlass: Der Nutzer will den Klang aus Etappe 2 und 3 im echten VST3 in Ableton hören, bevor das Klanggedächtnis (Etappe 4) gebaut wird. Bisher existiert nur der Sinus-Spike (`spikes/vst3-nice-plug/`). Dieser Abschnitt zieht den Pluginadapter (Etappe 5/6 in PLAN.md) in verkleinerter Form vor. Festgelegt gemäß E1: nice-plug 0.4.2 mit egui-Adapter, Live nativ (ohne Rosetta).

### 16.1 Entscheidungen

| Thema | Entscheidung |
|---|---|
| Umfang | Monophone Stimme (letzter Anschlag gewinnt), Resonator **und** Grains, 18 automatisierbare Parameter, Fenster mit allen Reglern. |
| Nicht enthalten | Polyphonie, Pitchbend, Sustain, Sample im Projekt, Display, Universal-Bundle, Windows/Linux. |
| Sample-Auswahl | Dropdown: drei Synthesesamples und alle `.wav`-Dateien aus `~/Documents/Eurorack Grain Resonator/Samples/`. Kein Texteingabefeld (Tastatur in Plugin-Fenstern in Live unzuverlässig), kein Dateidialog (Zusatzabhängigkeit). Buttons „Ordner öffnen“ (legt ihn bei Bedarf an) und „Neu einlesen“. |
| Zustand | Gespeichert wird die Auswahl als Text (`synth:noise` oder `file:<Name>`), nicht die Audiodaten. Fehlt die Datei, zeigt das Fenster eine Meldung, das Plugin spielt ohne Grain-Quelle und erzeugt nie still einen anderen Klang. |
| Laden | Beim Aktivieren **synchron** (`ActivateContext::execute`), damit das Sample vor dem ersten Ton bereit ist (auch beim Offline-Export); bei Änderungen im Fenster oder nach einem Zustandsladen als Hintergrundaufgabe (`BackgroundTask`). |
| Neue Dependencies | Keine. Briefkasten über `std::sync::Mutex` mit `try_lock`. Die Synthesesamples ziehen von `ergr-render` nach `ergr-sample` um. |
| Bundle | `Eurorack Grain Resonator.vst3`, VST3-Klassen-ID `ErgrGrainReson01`. Der Spike bleibt Wegwerfcode; der Nutzer entfernt nur sein Bundle aus dem VST3-Ordner. |

### 16.2 Aufbau (`crates/plugin`, Paket `ergr_plugin`)

```text
params.rs    18 Parameter (nice-plug) und ParamValues → VoiceParams (testbar ohne Host); persistierte Auswahl
samples.rs   SampleChoice, Ordner auflisten, Auswahl laden (Synthese oder WAV), Pfadprüfung
mailbox.rs   Briefkasten Hintergrundthread → Audiothread (try_lock, Generationszähler, Status)
loader.rs    Hintergrundaufgabe: Auswahl lesen, laden, im Briefkasten veröffentlichen
core.rs      PluginCore: Engine + Briefkasten, sample-genaue Ereignisse, Stereoausgabe (testbar ohne Host)
editor.rs    egui-Fenster (Gruppen Resonator, Anregung, Grains, Sample-Auswahl, Status)
lib.rs       dünne nice-plug-Schicht: Plugin, Parameter, Aufgaben, Export
crates/xtask  Bundler (cargo xtask bundle ergr_plugin --release), bundler.toml im Wurzelverzeichnis
```

Richtung: `plugin → dsp-core`, `plugin → sample`. `dsp-core` und `sample` kennen das Plugin nicht (design.md, Abschnitt 3, Regel 2: Frameworktypen enden im Pluginadapter).

### 16.3 Parameter

IDs sind Zeichenketten und bleiben stabil. Bereiche und Standardwerte sind die des Kerns; mit Grain-Level 0 klingt das Plugin wie die Etappe-2-Presets.

| ID | Name | Bereich | Standard |
|---|---|---|---|
| `material` | Material | 0–1 | 0,3 |
| `brightness` | Brightness | 0–1 | 0,6 |
| `decay` | Decay | 0,05–10 s | 1,5 |
| `release` | Release | 0,01–5 s | 0,3 |
| `tune` | Tune | ±24 Halbtöne | 0 |
| `level` | Level | 0–1 | 0,5 |
| `impulse` | Impulse | 0–1 | 1,0 |
| `noise` | Noise | 0–1 | 0 |
| `noise_decay` | Noise Decay | 0,1–2000 ms | 5 |
| `noise_sustain` | Noise Sustain | 0–1 | 0 |
| `grain_level` | Grain Level | 0–1 | 0 |
| `grain_position` | Grain Position | 0–1 | 0 |
| `grain_size` | Grain Size | 5–500 ms | 60 |
| `grain_density` | Grain Density | 1–100 /s | 20 |
| `grain_jitter` | Grain Jitter | 0–1 | 0,2 |
| `grain_rate` | Grain Rate | ±24 Halbtöne | 0 |
| `grain_key_follow` | Key Follow | 0–1 | 0 |
| `grain_root` | Root Note | 0–127 | 60 |

### 16.4 Sample sicher in den Audiothread

- Die Hintergrundaufgabe liest die Auswahl, lädt (`ergr_sample::load` oder Synthese), wandelt auf die Host-Samplerate und veröffentlicht das Ergebnis im Briefkasten (`Arc<LoadedSample>` mit Generationszähler ab 1).
- Der Audiothread holt neue Samples zu Beginn jedes Blocks mit `try_lock` (kein Blockieren). Gelingt das Sperren nicht, versucht er es im nächsten Block erneut.
- Der Briefkasten hält die letzten **zwei** Vorgänger am Leben und zusätzlich jedes Sample, das der Audiothread gerade hält oder übernimmt (`protected`, gesetzt in `try_take`). Ersetzt der Audiothread sein Sample, ist sein alter Verweis daher nie der letzte, auch wenn zwischen zwei Blöcken beliebig viele Samples veröffentlicht wurden; die Freigabe findet im Hintergrundthread statt. Tests belegen das über `Weak::upgrade` (`the_core_is_never_the_last_owner_even_when_many_samples_arrive_between_two_blocks`). Der Schutz für ein ersetztes Sample endet mit dem nächsten Block des Audiothreads.
- Wechsel mitten im Ton: Halten-und-Ausblenden aus Etappe 3. Fehlerfall: Ein leeres Sample wird veröffentlicht (Grains verstummen), die Statuszeile nennt die Ursache.
- Nach einem Zustandsladen (Auswahl ändert sich, ohne dass das Fenster beteiligt war) erkennt `process` die Änderung über einen Hash der Auswahl (ohne Allokation) und startet die Hintergrundaufgabe.
- Dateinamen aus dem Zustand dürfen keine Pfadtrenner oder `..` enthalten (Zustandsdateien sind Eingaben von außen).

### 16.5 MIDI und Audio

- `NoteOn`, `NoteOff` sample-genau über je einen Unterblock pro Ereignis (die Ausgabe ist nach Etappe 2/3 unabhängig von der Blockaufteilung); alles andere wird ignoriert. CC-Ereignisse (auch 120 und 123) liefert VST3 nur über `MidiConfig::MidiCCs`, und das legt über 2000 versteckte Parameter an; das Plugin nutzt deshalb `MidiConfig::Basic`. Stattdessen setzt `reset()` (Host-Reset, Neustart der Verarbeitung) die Stimme zurück.
- Mono-Stimme auf beide Kanäle; Parameter werden pro Block als Schnappschuss an den Kern gegeben (Glättung im Kern, `SAMPLE_ACCURATE_AUTOMATION = false`).

### 16.6 Prüfung und Abnahme

- Unit-Tests ohne Host: Parameterabbildung (jedes Feld am richtigen Platz, Bereiche gleich den Kernbereichen, Standard gleich `VoiceParams::default()`), Ordnerliste, Auswahl-Parser und Pfadprüfung, Briefkasten (Generationen, Konflikt beim Sperren, Weiterleben der Vorgänger), Laden (Erfolg, Fehler), `PluginCore` (bitgleich zu `Engine`, blockgrößenunabhängig, Stereo, Samplewechsel).
- `pluginval` Stufe 5 und 10 inklusive Editor-Tests auf dem arm64-Bundle.
- Manuelle Matrix in Ableton Live 11.3.43 (nativ): Scan und Laden, Noten, Automation aller Regler, Sample-Auswahl und -Wechsel im Ton, Speichern und Neuöffnen mit Sample-Auswahl, fehlende Datei, Fenster mehrfach öffnen, Samplerate-Wechsel, Duplizieren und Löschen.
- Keine Aussage zu Windows, Linux, Reason, Rosetta oder Hardware.

### 16.7 Befunde aus der Umsetzung (3. Oktober 2026)

Beim Nachbauen des Entwurfs mit Tests und Mutationsproben sind diese Punkte entstanden; sie sind oben eingearbeitet.

1. **Keine CC-Ereignisse:** siehe 16.5. Ein „Alle Noten aus“ über CC 120/123 gibt es nicht; `reset()` ersetzt es.
2. **Synchrones Laden bei der Aktivierung:** `ActivateContext::execute` führt die Aufgabe auf dem aufrufenden Thread aus. Das gespeicherte Sample ist damit vor dem ersten Ton da (auch beim Offline-Export). Ein großes WAV verzögert die Aktivierung entsprechend (Wandlung ~2,5 s bei 16 MiB Ergebnis, Release-Build).
3. **Parameter nicht von außen setzbar:** nice-plug-Parameter lassen sich in Tests nicht setzen. Die Abbildung steckt deshalb in `ParamValues` und `voice_params`; die Tests prüfen jedes Feld einzeln, die Bereiche gegen die Kernkonstanten und die IDs.
4. **Editor erst in `editor()`:** Der `AsyncExecutor` zum Auslösen von Hintergrundaufgaben steht erst dort zur Verfügung; das Fenster wird dort gebaut.
5. **Doppeltes Laden vermieden:** Fenster und `process` teilen sich einen Hash der Auswahl (`Arc<AtomicU64>`). Wer die Änderung zuerst sieht, stößt das Laden an; der andere sieht denselben Hash.
6. **Nicht testbar ohne Test-Haken:** Dass der Audiothread nie blockiert, folgt aus `try_lock` und ist per Code-Prüfung belegt; ein deterministischer Test bräuchte einen Haken in der Produktionsschnittstelle.
7. **Allokationsprüfung:** Das Debug-Bundle (`assert_process_allocs`) besteht `pluginval` Stufe 10. In den dabei ausgeführten Pfaden allokiert `process` nicht. Das ersetzt keinen Test mit Notenereignissen und Samplewechsel im Host.
8. **Lizenzen:** 150 Pakete im normalen Abhängigkeitsbaum, kein GPL/LGPL/AGPL/MPL. Auffällig wie im Spike: `epaint_default_fonts` (OFL-1.1 und Ubuntu Font License, Texte gehören in ein späteres `THIRD_PARTY_NOTICES`) und `self_cell` (Apache-2.0 OR GPL-2.0-only, wir wählen Apache-2.0).
9. **Schlussreview, Fund 1 (Lücke im Entwurf):** „Zwei Vorgänger“ allein reichte nicht. Veröffentlichen sich mehr als zwei Samples, während `process` nicht läuft (Gerät aus, Fenster offen), wäre der Kern beim nächsten Block der letzte Besitzer des alten Samples gewesen und hätte bis zu 16 MiB im Audiothread freigegeben. Behoben durch `protected` im Briefkasten (siehe 16.4).
10. **Schlussreview, Fund 2:** Der schon gewählte Eintrag ließ sich im Fenster nicht erneut wählen. Das ist genau der Fall „Datei fehlte beim Öffnen des Projekts und liegt jetzt wieder da“. Jetzt lädt jede Auswahl neu (`loader::select_choice`).

---

## 17. Etappe 4: Klanggedächtnis [umgesetzt; Entwurf am 3. Oktober 2026 bestätigt, Befunde der Umsetzung in 17.10; Hörurteil des Nutzers steht aus]

Grundlage: PLAN.md, Etappe 4; ergänzt und präzisiert 4.1 (Rückführung), 4.4 (Order) und 7 (Memory pro Stimme). Der Nutzer will das Gedächtnis zuerst *hören*: im Renderer als A/B und gleich im Plugin in Ableton (Hörumgebung ist das Plugin aus Abschnitt 16). Werte mit [Startwert] werden per Messung und im Hörtest bestätigt oder angepasst. Die Abnahme ist ein Hörurteil des Nutzers; danach fällt Entscheidung E5 (Produktidentität).

### 17.1 Entscheidungen

| Thema | Entscheidung |
|---|---|
| Persistenz | Das Gedächtnis **bleibt über Noten und Pausen erhalten**. Es wird nur durch `reset()`, den Clear-Knopf oder `clear_memory()` geleert, nie von selbst und nie beim Stimmenende. |
| Parameter | `memory` 0–1 (Standard 0), `order` 0–1 (Standard 0,5), `freeze` an/aus (Standard aus), plus Clear-Knopf im Fenster (kein Parameter). Das Plugin hat damit 21 Parameter; Zeichenketten-IDs `memory`, `order`, `freeze`, stabil. Alte Projekte laden mit den Standardwerten. |
| Order | Rate der Gedächtnis-Grains: `semitones = rate_semitones + order · (Note jetzt − Aufnahmenote)`, begrenzt auf ±48 Halbtöne [Startwert]. Order 0: das Gedächtnis klingt mit seiner aufgenommenen Tonhöhe. Order 1: es wird auf die gespielte Note umgestimmt. Keine Tonhöhenanalyse; die Aufnahmenote ist die MIDI-Note der Stimme zur Schreibzeit. Das weicht von 4.4 ab (dort `memory_root`) und ersetzt es. Die Mischung geschieht in Halbtönen, nicht linear auf der Rate. |
| Speicher | Pro Stimme ein Ring `f32` von `MEMORY_SECONDS = 2,0` [Startwert] und ein gleich langer Ring `u8` mit der Aufnahmenote (bei 48 kHz rund 480 KB). Angelegt einmal in `Engine::new`, nie in `process`. Der Kern bekommt dafür `extern crate alloc` (Entscheidung E2, Variante A; kein Cargo-Feature, siehe 17.10). |
| Gemeinsames Gedächtnis | Entfällt in dieser Etappe: Es unterscheidet sich vom Gedächtnis pro Stimme erst bei Mehrstimmigkeit, die Stimme ist monophon. |
| Speicherung | Das Gedächtnis wird **nicht** im Plugin-Zustand gespeichert (PLAN.md, Etappe 5). Nach dem Laden eines Projekts ist es leer. |

### 17.2 Signalweg

Pro Sample, in dieser Reihenfolge (alles in `MonoVoice::render`):

1. **Lesen:** Die Gedächtnis-Grains lesen aus dem Ring (17.3). Ihre Summe, skaliert mit `memory · MEMORY_GAIN · norm · noise_scale · leveler` (`norm` und `noise_scale` wie bei den Sample-Grains; ohne Anschlagstärke, weil der Ring sie schon enthält; `leveler` siehe 17.4), wird zur Anregung addiert. `MEMORY_GAIN = 0,6` [kalibriert, 17.4].
2. **Resonator:** `y = resonator.process(x)` wie bisher, Ausgang `soft_limit(y · level)`.
3. **Schreiben:** `y` (vor `level`, damit der Pegelregler die Rückführung nicht verändert) läuft durch einen Einpol-Hochpass (ca. 20 Hz, entfernt Gleichanteil) und `soft_limit(x / RING_CEILING) · RING_CEILING` mit `RING_CEILING = 0,6` [Startwert], dann in den Ring an die Schreibposition, zusammen mit der aktuellen Note im `u8`-Ring. Das **Schreiben läuft immer**, solange die Stimme aktiv ist und nicht gefroren ist, auch bei `memory = 0`. Wer `memory` aufdreht, hört damit sofort die unmittelbare Vergangenheit.

Gelesen wird vor dem Schreiben desselben Samples. Die Rückführung hat dadurch mindestens ein Sample Verzögerung und keine algebraische Schleife. Bei `memory = 0` ist der Beitrag der Gedächtnis-Grains exakt 0; die Ausgabe ist dann **bitgleich** zu Etappe 3, weil die Gedächtnis-Grains einen eigenen Zufallsstrom haben und der Beitrag `+ 0,0` ist.

### 17.3 Lesen: Gedächtnis-Grains

Eigener Pool (`MemoryGrains`, 16 Grains, Hann-Fenster wie `GrainPool`, lineare Interpolation) in `crates/dsp-core/src/memory.rs`. `GrainPool` bleibt unverändert, damit die Referenz-Hashes aus Etappe 2 und 3 gelten. Die Grains benutzen Size, Density, Jitter und Rate der Sample-Grains mit. **Position** bedeutet hier den Abstand hinter dem Schreibzeiger: 0 = gerade eben, 1 = älteste Stelle des Rings.

- **Abstand** `delay` ist die Zahl der Samples zwischen Lesekopf und dem neuesten geschriebenen Sample. Erlaubt ist `MIN_DELAY ≤ delay ≤ MAX_DELAY` mit `MIN_DELAY = 4` Samples [Startwert, damit die lineare Interpolation nie das Schreibsample berührt] und `MAX_DELAY = Ringlänge − 4`.
- **Bewegung:** Pro Sample gilt `delay += s − inc` mit Lesegeschwindigkeit `inc` (aus der Rate) und Schreibgeschwindigkeit `s = 1` (schreibend) oder `s = 0` (Freeze). Die Differenz `drift = s − inc`.
- **Start:** `delay0 = MIN_DELAY + position' · (MAX_DELAY − MIN_DELAY)` mit Jitter wie bei den Sample-Grains. Die Länge `n` wird auf `(MAX_DELAY − MIN_DELAY) / |drift|` begrenzt (bei `drift ≠ 0`) und `delay0` so geklemmt, dass auch `delay0 + n · drift` im erlaubten Bereich liegt. Damit kreuzt der Lesekopf den Schreibzeiger nie und läuft das Ringende nie über. Die Aufnahmenote wird an der Startposition gelesen.
- **Freeze-Wechsel mitten im Grain:** Würde ein laufender Grain beim nächsten Sample den erlaubten Bereich verlassen, hält er seinen letzten Wert und blendet ihn in 2 ms aus (derselbe Mechanismus wie beim Samplewechsel in 15.4). Die Ausgabe bleibt stetig.
- **Spawn:** Neue Grains nur, solange die Note gehalten wird; laufende klingen immer zu Ende. Die Stimme gilt erst als still, wenn auch die Gedächtnis-Grains ruhen.
- **Leerer Ring** (frisch oder nach Clear) ist Stille; die Grains lesen Nullen. Das ist gewollt und kein Fehlerfall.

### 17.4 Stabilität, Pegel, DC

Die Messung (Kalibrierung am 3. Oktober 2026, Release-Build, nur dieser Rechner) widerlegt die ursprüngliche Zielgröße „Schleifenverstärkung unter 1 bei `memory = 1`“: Die Rückführung ist **kohärent**, der Resonator bekommt seinen eigenen Nachklang zurück. Bei gleicher Tonhöhe (Rate 0) schaukelt sie sich ab einer kritischen Verstärkung selbst auf; diese liegt je nach Decay, Material, Position, Größe und Dichte zwischen etwa 0,09 und 0,5 (typisch 0,2), gemessen als `amount · MEMORY_GAIN` ohne die Begrenzungen unten. Bei transponierten Gedächtnis-Grains (Rate ≠ 0) liegt sie bei 9 bis 24: die Rückführung ist dann verstimmt und trägt sich nie selbst. Ohne Begrenzung sättigte der Rückweg im ersten Aufbau bei `memory = 1` in den meisten Fällen am Ausgangslimiter (RMS ≈ 1).

Festgelegt ist deshalb ein **beschränkter, selbsttragender Rückweg** statt eines nachweislich abklingenden:

- **Garantiert:** Beschränktheit durch drei Stufen. (1) Der Schreibpfad begrenzt den Ringinhalt auf unter `RING_CEILING`. (2) Ein **Pegelfolger** (`Leveler`) verfolgt den Betrag des Resonatorausgangs (Anstieg 5 ms, Abfall 150 ms) und skaliert die Gedächtnis-Grains mit `1 / (1 + (Pegel / LEVELER_THRESHOLD)²)`, `LEVELER_THRESHOLD = 0,18` [kalibriert]. Bei kleinem Pegel ist er transparent; wird der Resonator lauter, schrumpft die Rückführung, und eine selbsttragende Textur hält sich etwa auf Notenlautstärke. (3) Der Ausgangslimiter bleibt als letzte Stufe. Der Resonator ist linear und BIBO-stabil, der Zustand kann nicht divergieren.
- **Gemessen** (60 reproduzierbare Zufallsfälle über die ganzen Parameterbereiche, 12 s gehaltene Note, ein Impuls als einzige Anregung, `level = 0,5`): Bei `memory = 0,1` halten sich 2 von 60, die Ausgangsspitze bleibt unter 0,06. Bei `0,5`: 13 von 60, Spitze unter 0,40, RMS unter 0,15. Bei `1,0`: 19 von 60 (alle mit Rate 0), Spitze unter 0,67, RMS unter 0,22. Die übrigen Fälle klingen mit verlängertem Nachklang aus. `MEMORY_GAIN = 0,6` und `RING_CEILING = 0,6` sind Startwerte aus dieser Messung; der Hörtest bewertet sie.
- **Bedeutung für den Regler:** Unterhalb von etwa 0,1 verlängert `memory` nur den Nachklang. Zwischen etwa 0,1 und 1 beginnt je nach Einstellung die Selbsterregung; darüber trägt sich die Textur bis zum Loslassen der Note. Nach dem Loslassen enden die Gedächtnis-Grains nach höchstens ihrer Länge (500 ms), die Stimme schaltet sich ab (Test `the_voice_ends_after_the_release_even_from_a_self_sustaining_texture`).
- **DC:** Der Hochpass am Schreibpfad hält den Ringinhalt mittelwertfrei; im Test liegt der Mittelwert des Ausgangs nach 5 s unter 0,01.
- **Nicht gemessen:** Mehrstimmigkeit, Sample-Anregung mit sehr hoher Grain-Dichte zusammen mit Memory (die Messung nutzt nur den Impuls als Anregung), andere Samplerates als 48 kHz im Langzeitversuch.
- Nicht endliche Werte: wie überall im Kern (Parameter bereinigt, Ausgabe `NaN → 0`); der Ring bekommt nie `NaN`/∞ (Test `non_finite_and_huge_inputs_never_reach_the_ring`).

### 17.5 Reset, Clear, Freeze

- `Engine::reset()` leert das Gedächtnis (beide Ringe, Schreibposition, Hochpass, Gedächtnis-Grains, Zufallsstrom). Danach ist die Ausgabe bitgleich zu einem frischen Kern (Erweiterung des bestehenden Tests `reset_restores_a_fresh_engine_bit_exactly`).
- `Engine::clear_memory()` und `MonoVoice::clear_memory()` leeren nur das Gedächtnis; Resonator und Sample-Grains laufen weiter. Im Plugin setzt der Clear-Knopf ein `Arc<AtomicBool>`, das `process` einmal pro Block mit `swap` abholt (ohne Allokation, ohne Sperre).
- `freeze` (Parameter) hält den Schreibzeiger an; gelesen wird weiter. Es wird nichts mehr geschrieben und nichts überschrieben, die Rückführung hört auf, neues Material zu bekommen.
- Host-`reset()` leert das Gedächtnis (es geht über `Engine::reset`). Ob Ableton `reset()` beim Transportstart aufruft, ist offen und wird in der Live-Matrix beobachtet.

### 17.6 Renderer und Plugin

- **Renderer:** Szenendatei bekommt `memory`, `order`, `freeze` (Werte wie 15.5, Fehler mit Zeilennummer) und Ereignisse zum Leeren (`clear <sekunden>`); dazu A/B-Szenen für Perkussiv, Stimme und Geräusch (ohne und mit Rückführung, Order 0 und 1, Freeze). `bench --memory` misst die Kosten (Bezug: 520 ns/Sample mit 16 Grains, 3. Oktober 2026).
- **Plugin:** Parameter `memory`, `order`, `freeze` (`BoolParam`), Fenstergruppe „Memory“ mit Clear-Knopf. `ParamValues` und `voice_params` wachsen um die drei Felder. Kein neuer Zustand im Projekt.

### 17.7 Tests (zuerst rot)

- `memory = 0`: bitgleich zu Etappe 3 (Referenz-Hash aus Etappe 2 und die Szenen aus Etappe 3 bleiben unverändert).
- Blockgrößenunabhängigkeit auch mit Memory, Order und Freeze (bitgleich).
- Beschränktheit und Endlichkeit über ein Parametergitter inklusive Extremwerten (Rate ±24 Halbtöne, Order 1, Freeze-Wechsel, lange gehaltene Note).
- Der Lesekopf kreuzt den Schreibzeiger nie und läuft das Ringende nie über (Gitter über Rate, Größe, Position, Freeze).
- Das Gedächtnis überlebt Pause und neue Note bei `memory > 0` und ist nach `clear_memory()` und `reset()` leer.
- `order = 1` stimmt Gedächtnis-Grains auf die neue Note um, `order = 0` nicht (Frequenzprüfung mit `assert_tone_at`).
- Plugin: Parameterabbildung (jedes Feld einzeln), Clear über das Atomic; alte Projekte ohne die neuen Schlüssel sind host-frei nicht testbar (17.10, Punkt 9) und hängen an Live-Matrix 13.

### 17.8 Abnahme (aus PLAN.md, Etappe 4)

Die Funktion erzeugt eine nachvollziehbare, spielbare Veränderung, überzeugt bei sanften wie experimentellen Klängen und bleibt im spezifizierten Parameterbereich stabil. Der Nutzer hört A/B-Renderings (drei Samples: perkussiv, Stimme, Geräusch) und das Plugin in Ableton; Hörbefunde kommen wörtlich in `docs/sound-evaluation-memory.md`. Danach Entscheidung E5. Keine Aussage zur Einzigartigkeit ohne Vergleich: Die Mechanik (Ringpuffer, Grains, Freeze, Rückführung) ist aus Granularprozessoren bekannt; der Unterschied liegt darin, dass der Resonator selbst die Quelle ist und die Gedächtnis-Grains ihn wieder anregen, sowie in der Tonhöhenbindung über `order`.

### 17.9 Nicht Teil von Etappe 4

Gemeinsames Gedächtnis, Mehrstimmigkeit, Speichern des Gedächtnisses im Projekt, Anzeige des Gedächtniszustands (Etappe 5/6), Stereo, Windows, Linux, Universal-Bundle.

### 17.10 Befunde aus der Umsetzung (3. Oktober 2026)

1. **Stabilität (17.4):** Die Rückführung ist selbsterregend, nicht nachweislich abklingend. Statt des geplanten „Verstärkung unter 1“ gilt jetzt: beschränkt durch Ringdeckel, Pegelfolger und Limiter; die Schwelle zur Selbsterregung ist gemessen und hängt von den Einstellungen ab. Der Pegelfolger ist neu gegenüber dem bestätigten Entwurf (dort stand nur der Schreibpfad-Limiter); er folgt aus dem Messergebnis und aus PLAN.md („Pegelabhängige Begrenzung“).
2. **Blockgrößenabhängigkeit (Fehler im ersten Aufbau):** `MonoVoice::render` verarbeitete nach dem Abschalten der Stimme mitten im Block weiter und schrieb Nullen in den Ring; kleine Blöcke taten das nicht. Die Schreibposition des Gedächtnisses hing damit von der Blockgröße des Hosts ab, nur bei 44,1 kHz und mit Memory sichtbar (1 ULP, später hörbar). Behoben: Nach dem Abschalten wird der Rest des Blocks mit Nullen gefüllt und nichts mehr verarbeitet. Test: `the_output_and_the_memory_do_not_depend_on_the_block_size_when_the_voice_switches_itself_off_mid_block`.
3. **Kein Cargo-Feature `alloc`:** Der Kern deklariert `extern crate alloc` unbedingt (E2, Variante A). Ein Feature hätte `cfg`-Zweige in der Stimme erzwungen; eine `Storage`-Abstraktion für die Firmware bleibt Etappe 7. Der Kern bleibt `no_std` und `forbid(unsafe_code)`, und der Ring wird nur in `Engine::new` bzw. `MonoVoice::new` angelegt, nie im Audiopfad.
4. **Rate- und Order-Verhalten:** Gedächtnis-Grains mit Rate ≠ 0 tragen sich nie selbst (kritische Verstärkung 9 bis 24), mit Rate 0 und Order 0 am leichtesten. `order` verändert die kritische Verstärkung kaum (0,216 bei Order 0, 0,220 bei Order 1).
5. **Kosten** (Release, 48 kHz, Block 64, ungünstigster Fall wie 15.9, drei Läufe, Load Average 12 beim Messen; nur dieser Rechner): ohne Grains 278 bis 285 ns/Sample, mit 16 Grains 369 bis 394 ns, mit 16 Grains und Gedächtnis 458 bis 495 ns (rund +80 bis +100 ns, +21 bis +25 %). Stimme im Speicher 4608 Byte (vorher 2760), dazu 480 000 Byte Heap für den Ring bei 48 kHz. Vergleichbar sind nur Zahlen derselben Sitzung.
6. **Ordnung der Gedächtnis-Aufnahme:** Die Aufnahmenote wird an der Startposition des Grains gelesen; Start und Länge werden danach geklemmt, die Note gehört also zur ungeklemmten Position (höchstens eine Grainlänge daneben). Gemessen hat das keinen Einfluss auf die Order-Tests.
7. **Plugin:** 21 Parameter, Fenstergruppe „Memory“ (Regler `Memory` und `Order`, Schalter `Freeze`, Knopf „Gedächtnis leeren“), Fenstergröße 720×580. `pluginval` Stufe 5 und 10 (Release) und 10 (Debug mit Allokationsprüfung) bestehen.
8. **Schlussreview, Fund 1 (Fehler im Aufbau):** Nie beschriebene Ringstellen hatten die Aufnahmenote 0. Im frischen oder geleerten Ring stimmte `order` deshalb die gespielte Note gegen Note 0 um (bei Note 60 und Order 0,5 um 30 Halbtöne, bei Order 1 auf die Grenze von 48), und Grains rutschten mit hoher Rate in den beschriebenen Teil und spielten den Klang stark transponiert ab, obwohl nur eine Note gespielt wurde. Gerade in den ersten Sekunden nach dem Laden, nach „Gedächtnis leeren“ und nach `reset()`. Behoben: nie beschriebene Stellen tragen `NOTE_UNKNOWN` (255), dort gilt kein Retuning. Tests: `an_unwritten_part_of_the_ring_is_never_retuned_by_order`, `order_does_nothing_for_a_single_note_in_a_fresh_ring`.
9. **Alte Projekte ohne die neuen Schlüssel:** Dass sie mit den Standardwerten laden (`memory 0`, `order 0,5`, `freeze aus`), folgt aus nice-plug (fehlende Parameter-IDs bleiben auf dem Standard) und ist host-frei nicht testbar; es gibt dafür keinen automatischen Test. Geprüft wird es in Live-Matrix 13.

---

## 18. Routing und Messen (Etappen 5a bis 5d) [5a umgesetzt am 5. November 2026; Entwurf am 4. November bestätigt, Befunde in 18.8; Hörurteil des Nutzers steht aus, 5b bis 5d sind Skizzen]

Anlass: Der Nutzer will nicht auf ein Alleinstellungsmerkmal warten (`docs/research-identity.md`, Abschnitt 7). Wir orientieren uns an Mutable Elements und Rings und an After Later und dürfen Ideen und Common Sense übernehmen. Das Ziel ist, neue Klangideen schnell zu testen: mit einem funktionalen Fenster, in dem schon einfache Schalter Module ein- und ausschalten und damit den ganzen Signalgang ändern, und mit einem exakten Oszilloskop, das Frequenzgänge zeigt. Rahmen bleibt: das Plugin soll leicht bleiben, und Automation kostet Last.

Etappenbezeichnung: 5a bis 5d sind neu. Die Verweise „Etappe 5/6“ in den Abschnitten 15 bis 17 meinen weiter den Pluginadapter und den Projektzustand aus PLAN.md; der Zustand von Sample und Gedächtnis ist davon unberührt und bleibt offen.

### 18.1 Entscheidungen

| Thema | Entscheidung |
|---|---|
| Routing | **Freie Matrix** zwischen den vorhandenen Modulen. Eine Zelle ist ein reiner Ein/Aus-Schalter; ein Pegel je Zelle ist nicht Teil von 5a. „Frei“ heißt: jede Quelle darf zu jedem Ziel. Wie viel Freiheit das ist, hängt von der Zahl der Module ab (18.7, Punkt 3). |
| Module | Vorhanden: Anreger (Impuls/Rauschen), Sample-Grains, Gedächtnis, Resonator. Neu: Oszillator (5a), Audio-Eingang (5c), LFO und Sample-and-Hold (5d). |
| Automation | Modul-Schalter sind Bool-Parameter und automatisierbar. Matrix-Zellen liegen im Plugin-Zustand: mit dem Projekt gespeichert, nicht automatisierbar. |
| Oszilloskop | Zeitbereich und Spektrum umschaltbar. Messpunkt hinter jedem Modul wählbar (5b). |
| Reihenfolge | 5a Routing, 5b Scope, 5c Eingang, 5d Modulation; nach jeder Etappe ein Hörurteil, das die nächste ändern darf. |

### 18.2 Zerlegung

| Etappe | Inhalt | Abnahme |
|---|---|---|
| 5a | Matrix, Modul-Schalter, Oszillator, Fenster mit Signalweg-Leiste und Matrix | Tests grün, `pluginval`, Hörurteil und Live-Matrix |
| 5b | Messpunkte, Zeitbereich, Spektrum, Ablesung | Messung mit bekanntem Sinus und bekanntem Filter |
| 5c | Live-Spike zum Sidechain-Eingang, danach das Eingangsmodul | Live-Matrix |
| 5d | LFO, Sample-and-Hold, zweite Matrix auf Parameter (mit Pegel je Zelle) | Hörurteil |

### 18.3 Etappe 5a: Routing-Kern

**Ports.** Quellen (Ausgänge): `EXC` Anreger, `OSC` Oszillator, `GRN` Sample-Grains, `MEM` Gedächtnis-Grains, `RES` Resonator. Ziele (Eingänge): `RES` Resonator, `MEM` Aufnahme ins Gedächtnis, `OUT` Ausgang. Das sind 5 × 3 = 15 Zellen. Eine Quelle `IN` ist für 5c reserviert.

**Reihenfolge und Verzögerung.** Pro Sample gilt eine feste Auswertungsreihenfolge: `EXC`, `OSC`, `GRN`, `MEM` lesen, Summe für Ziel `RES`, Resonator, Summe für Ziel `MEM`, Gedächtnis schreiben, Summe für Ziel `OUT`, mit `level` multiplizieren, `soft_limit`. Eine Verbindung wirkt im selben Sample, wenn ihre Quelle in dieser Reihenfolge vor dem Ziel steht. Sonst wirkt sie mit einem Sample Verzögerung. Damit braucht es keine Schleifenerkennung. In 5a gibt es genau eine verzögerte Verbindung: `RES`→`RES` (Eigenrückführung). `MEM`→`MEM` ist durch den Mindestabstand des Lesens (`MIN_DELAY`, 17.3) ohnehin verzögert.

**Standardpatch = heutiger Signalweg:** `EXC`, `GRN`, `MEM` → `RES`; `RES` → `MEM`; `RES` → `OUT`. Die Summen werden in der Reihenfolge der Quellen gebildet, ab dem ersten Beitrag (nicht ab 0,0). Damit ist die Ausgabe des Standardpatches **bitgleich** zu `main`; die Referenz-Hashes aus den Etappen 2 bis 4 bleiben unverändert gültig.

**Zustand.** Die Zellen stehen in einem `u32`, Bit `Ziel · 8 + Quelle` (bis 8 Quellen und 4 Ziele, ohne Umbau erweiterbar). Persistiert als `patch`; fehlt der Schlüssel, gilt der Standardpatch, und alte Projekte klingen wie bisher. Der Audiothread liest ihn atomar ohne Sperre (`AtomicU32` implementiert in nice-plug 0.4.2 `PersistentField`, geprüft in `nice-plug-core-0.4.2/src/params/persist.rs`).

**Modul-Schalter.** Fünf Bool-Parameter: `exc_on`, `osc_on`, `grn_on`, `mem_on`, `res_on`. Standard: an, außer `osc_on` (aus, damit alte Projekte klanggleich bleiben). „Aus“ heißt: der Ausgang des Moduls ist stumm, und das Modul rechnet nicht (spart CPU). Das Ein- und Ausblenden dauert 5 ms (kein Knacken); danach ruht das Modul. Der Resonator wird nach dem Ausblenden zurückgesetzt, damit ein Wiedereinschalten sauber beginnt. Ein ausgeschaltetes Gedächtnis liest und schreibt nicht; sein Ring bleibt erhalten. Die bestehenden Regler (`grain_level`, `memory`) gelten weiter zusätzlich: Ein Modul klingt nur, wenn Schalter und Regler es zulassen.

**Oszillator.** Parameter `osc_wave` (Sinus, Dreieck, Säge, Puls 50 %), `osc_level` (0 bis 1, Standard 0,5), `osc_tune` (±24 Halbtöne). Frequenz: `440 · 2^((Note − 69 + tune + osc_tune) / 12)`; `tune` wirkt also auf Oszillator und Resonator, damit beide gestimmt bleiben. Die Phase startet bei `note_on` bei 0. Hülle: Attack 2 ms, Release `release_s`, skaliert mit der Anschlagstärke. Säge und Puls laufen mit PolyBLEP, weil Aliasing das Spektrum verfälschte, das 5b messen soll. Der Dreieck ist naiv (Obertöne fallen mit 1/n²); `shortcut: Dreieck ohne PolyBLAMP, bei Aliasing im Spektrum nachrüsten`. Nicht Teil von 5a: Pulsbreite, Sync, FM.

**Stabilität.** Die Eigenrückführung `RES`→`RES` hat keine einstellbare Verstärkung (Pegel je Zelle ist nicht Teil von 5a), aber eine **normierte**. Ein Modalresonator verstärkt bei Resonanz um etwa `Gewicht · T60 · fs / (2 · ln 1000)`, bei Sekunden Abklingzeit also um Tausende. Eine feste Verstärkung, wie der erste Entwurf sie mit 0,5 vorsah, schwingt deshalb sofort in die Sättigung und endet nie, auch nicht nach Note-off (gemessen, 18.8). Die Verstärkung ist darum `amount · 2 · ln 1000 / (peak · fs)`, mit `peak` = größte Resonanzstärke `Gewicht · T60` aller Moden (`Resonator::peak_resonance`, ändert die Ausgabe nicht). `amount` ist der Bruchteil der Verstärkung, bei der die Rückführung selbst schwingt; Startwert 0,5 (verdoppelt die Ausklingzeit, gemessen 2,0). Ein Deckel von 0,6 mit weicher Kennlinie bleibt als Sicherung bei sehr lautem Eingang. Mit der Normierung bleibt der Resonator unter der Schwelle, solange die Näherung gilt; der Test prüft Material, Helligkeit, Abklingzeit und Tonhöhe auf hängende Noten. Der Gedächtnisweg (`MEM`) hat weiter seinen eigenen Regler `memory` mit Pegelfolger und Ringdeckel (17.10, Punkt 1).

**Stille.** Die Stimme schläft, wenn Gate aus ist, alle laufenden Quellen leer sind (der Oszillator zählt dazu) und der Ausgang 0,1 s unter 1e‑6 liegt. Wie in 17.10 (Punkt 2) darf das Ergebnis nicht von der Blockgröße abhängen.

**Fenster.** Von 720×580 auf rund 960×700 [Startwert]. Oben die Signalweg-Leiste mit den Modul-Schaltern in Signalreihenfolge (an = gefüllt, aus = Umriss), darunter die Matrix (Zeilen Quellen, Spalten Ziele, Zellen als Schalter), darunter die Parametergruppen wie heute plus die Gruppe „Oszillator“. Gruppen ausgeschalteter Module sind ausgegraut (`add_enabled`). Keine neuen Design-Tokens: egui-Standard wie bisher.

**Renderer.** Neue Szenenschlüssel: `module.<exc|osc|grn|mem|res> = on|off`, `osc.wave`, `osc.level`, `osc.tune` und `patch = exc>res, osc>out, ...` (die Liste ersetzt den Standardpatch). Neue A/B-Szenen: Oszillator direkt auf den Ausgang, Oszillator durch den Resonator, Resonator mit Eigenrückführung.

**Tests (zuerst rot).** Standardpatch bitgleich (die bestehenden Referenztests bleiben unverändert grün); jede Zelle wirkt (Oszillator → Ausgang ohne Resonator zeigt die Grundfrequenz auf ±1 Cent; die Säge hat bei 1 kHz eine Aliasspitze, die mindestens 12 dB unter der einer naiven Säge liegt; gemessen 23,5 dB, bei 3951 Hz nur 10,6 dB und bei 440 Hz 8 dB, siehe 18.8); Modul aus ist stumm und rechnet nicht; Ein/Aus ohne Sprung (größte Änderung von Sample zu Sample unter einer Schwelle); Eigenrückführung verdoppelt die Ausklingzeit und lässt bei keiner Einstellung eine Note hängen, Ausgang bei Extremparametern und allen Zellen endlich und begrenzt; Blockgrößenunabhängigkeit mit nicht-standardmäßigem Patch; `patch`-Bitlayout stabil; fehlender Schlüssel ergibt den Standardpatch; Plugin: 29 Parameter mit stabilen IDs; `pluginval` Stufe 5 und 10 und Debug mit Allokationsprüfung.

**Abnahme.** Du stellst mit Schaltern und Matrix mindestens diese Signalgänge ein und hörst den Unterschied: Oszillator direkt, Oszillator durch den Resonator, Resonator mit Eigenrückführung, Anreger und Grains ohne Resonator. Dazu die Live-Matrix (neue Parameter, Projekt speichern und laden, Matrix bleibt erhalten).

**Nicht Teil von 5a.** Scope, Audio-Eingang, LFO, Sample-and-Hold, Pegel je Zelle, zweiter Resonator, Pulsbreite, ein Bildschirm nach dem Vorbild der Mensla-Vorlage, Stereo, Mehrstimmigkeit.

### 18.4 Etappe 5b: Scope [Skizze, eigener Entwurf vor dem Bau]

- Der Messpunkt (`EXC`, `OSC`, `GRN`, `MEM`, `RES` oder `OUT`) wählt das Fenster; er liegt im Zustand, nicht in den Parametern. Der Audiothread schreibt nur das gewählte Signal in einen lockfreien Ring fester Größe (SPSC, nichts im Audiopfad allokiert); ist er voll, wird verworfen.
- FFT und Zeichnen laufen im GUI-Thread, der Audiopfad trägt keine Last. Neue Abhängigkeit nur dort: `realfft` (das Repo hat weder FFT noch `egui_plot`).
- Zeitbereich: Raster, Trigger auf steigende Flanke mit einstellbarem Pegel, Zeit pro Teilung. Spektrum: FFT mit Fenster, dBFS, logarithmische Frequenzachse von 20 Hz bis Nyquist, Spitzenablesung mit parabolischer Interpolation, Cursor mit Hz und dB.
- Abnahmeziel als Test der Rechenfunktionen ohne Fenster: Sinus 1 kHz bei −6 dBFS wird mit höchstens ±1 Hz und ±0,5 dB abgelesen.
- Offen für den Entwurf: Fensterfunktion für Pegelgenauigkeit (Hann mit Korrektur oder Flat-Top), FFT-Größe, Mittelung.

### 18.5 Etappe 5c: Audio-Eingang [Skizze]

- Ein VST3-Instrument kann einen Audioeingang nur als Sidechain-Bus haben. Ob Live 11.3.43 ihn an ein nice-plug-Instrument liefert, ist unbewiesen.
- Zuerst ein Spike in `spikes/vst3-nice-plug/` mit `aux_input_ports` und einer Live-Prüfung. Ergebnis entscheidet: Quelle `IN` im Instrument, oder eine andere Plugin-Form, oder Verzicht.

### 18.6 Etappe 5d: Modulation [Skizze]

- LFO (Form, Rate) und Sample-and-Hold (Quelle, Rate) als Modulationsquellen auf Control-Rate (`CONTROL_PERIOD`).
- Eine zweite Matrix: Quellen × Zielparameter (Kandidaten: Tune, Material, Brightness, Decay, Grain Position, Size, Density, Rate, Memory, Level). Hier kommt der Pegel je Zelle (bipolar) dazu. Gespeichert wie in 5a, nicht automatisierbar.

### 18.7 Risiken und offene Punkte

1. **Parameterzahl.** 29 Parameter nach 5a; jede weitere Automationsfläche kostet Hostlast (Befund des Nutzers vom 3. Oktober: Parameter ändern sich unter Last, Gegenversuch steht aus).
2. **Eigenrückführung.** Siehe die Stabilitätsüberlegung in 18.3. Der Startwert `amount` 0,5 ist ein Startwert und wird vom Gehör entschieden.
3. **15 Zellen sind weniger frei, als „freie Matrix“ klingt.** Reine Quellen (Anreger, Oszillator, Grains) haben keinen Eingang. Mehr Routing-Spielraum entsteht erst mit weiteren verarbeitenden Modulen, etwa einem zweiten Resonator (seriell oder parallel) oder einem Filter. Das ist ein Kandidat nach dem Hörurteil zu 5a, nicht Teil davon.
4. **Fenstergröße.** 960×700 ist ein Startwert; kleinere Bildschirme und Live-Fensterverhalten sind ungeprüft.
5. **Audio-Eingang** ist bis zum Spike offen (18.5).

### 18.8 Befunde aus der Umsetzung von 5a (5. November 2026)

Messwerte und Belege: `docs/sound-evaluation-routing.md`.

1. **Eigenrückführung (Fehler im Entwurf):** Die feste Verstärkung 0,5 und der Deckel 0,6 aus 18.3 schwangen sofort in die Sättigung und endeten nie, auch nicht nach Note-off. Ursache: Ein Modalresonator verstärkt bei Resonanz um Tausende. Behoben durch eine Verstärkung, die auf die größte Resonanzstärke des Resonators normiert ist (`Resonator::peak_resonance`); `amount` 0,5 verdoppelt die Ausklingzeit (gemessen 2,00), und bei 108 Kombinationen bleibt keine Note hängen. Ein erster Versuch mit einem geratenen Faktor scheiterte bei Helligkeit 0, weil die Modengewichte von `brightness` abhängen. Tests: `the_self_feedback_roughly_doubles_the_ring_time`, `the_self_feedback_never_leaves_a_hanging_note`.
2. **Alias der Säge:** Zweipunkt-PolyBLEP unterdrückt die Aliasspitze direkt unter Nyquist nur mäßig (8,0 dB bei 440 Hz, 10,6 dB bei 3951 Hz, 23,5 dB bei 1 kHz gegenüber der naiven Säge). Der Test misst bei 1 kHz mit 12 dB Schwelle. Vierpunkt-PolyBLEP oder Oversampling bleiben offen, falls 5b das Spektrum stört.
3. **Oszillator durch den Resonator ist sehr laut:** Ein Dauerton in der Stimmung des Resonators wird um Größenordnungen verstärkt. Der Standardwert `osc_level` 0,5 sättigt den Limiter, der nutzbare Bereich liegt im ersten Hundertstel des linearen Reglers. **Behoben in 5a.1 (Abschnitt 19.2): normierte Einspeisung.** Die Live-Rückmeldung vom 6. November bestätigte den Befund.
4. **Unverbundener Oszillator:** Bei eingeschaltetem, aber nicht verbundenem Oszillator schläft die Stimme im Auslauf etwas später ein und rendert dabei Reste unter 1e-6 (größte Abweichung 1e-9 gegenüber exakten Nullen). Hörbar ist das nicht; der Test `an_oscillator_without_a_route_changes_nothing_audible` prüft Bitgleichheit, solange die Stimme klingt, und danach die Schranke 1e-6.
5. **Aufwand der Umstellung auf neue `VoiceParams`-Felder:** Sieben Stellen bauten `VoiceParams` ohne `..Default::default()`; sie nutzen jetzt den Spread, nur die Konstante `BASE` in `tests/voice.rs` nennt die neuen Felder.
6. **Kosten:** +3 % gegenüber `main` (439 auf 453 ns/Sample, Mittel aus je drei Läufen, mit 16 Grains und Gedächtnis); Stimme 4752 statt 4608 Byte. Die Ausgabe des Standardpatches ist bitgleich.
7. **Plugin:** 29 Parameter, `pluginval` Stufe 5 und 10 (Release) und 10 (Debug mit Allokationsprüfung) bestehen. `ParamSlider` funktioniert für `EnumParam` (die Wellenform), die Ausweichlösung mit `ComboBox` war nicht nötig. Nicht geprüft: Ob Live das Projekt als geändert markiert, wenn nur die Matrix verändert wird (Live-Matrix 31).

---

## 19. Pegel des Oszillators im Resonator und Werkspresets (Etappe 5a.1) [umgesetzt am 6. November 2026; Entwurf am 6. November bestätigt, Befunde in 19.6; Hörurteil des Nutzers steht aus]

Anlass: Rückmeldung des Nutzers zur Live-Matrix 25 bis 33 (`docs/validation.md`, 6. November 2026): „osc > res wird zu laut. res > out wird ebenfalls zu laut. sonst ganz cool. wir bräuchten auf jeden fall schon mal pre-patchte sounds, das würde die dev-arbeit und spätere entwicklung vereinfachen“. Auf Nachfrage: Das Zu-laut-Werden tritt nur auf, wenn der Oszillator den Resonator füttert (der Standardweg Exciter → Resonator → Out ist bitgleich zu Etappe 4 und unauffällig).

### 19.1 Entscheidungen

| Thema | Entscheidung |
|---|---|
| Ursache | Ein Dauerton in der Stimmung des Resonators wird um Tausende verstärkt (18.8, Punkt 3): Verstärkung eines Modus bei der Mittenfrequenz ≈ `Gewicht · T60 · fs / (2 · ln 1000)`. |
| Lösung | **Normierte Einspeisung:** Der Anteil des Oszillators, der in den Resonator geht, wird durch diese größte Resonanzverstärkung geteilt (wie bei der Eigenrückführung, 18.3). `osc_level` 1 heißt dann: ein Ton in der Stimmung klingt etwa so laut wie der Oszillator direkt, ein verstimmter leiser. |
| Standardweg | Unverändert und bitgleich: Die Normierung gilt nur für die Zelle `OSC`→`RES`; `OSC`→`OUT` und `OSC`→`MEM` bleiben roh. Exciter-Rauschen und Grains behalten ihre eigene Normierung (4.2). |
| Presets | **Werkspresets im Plugin**, Auswahl im Fenster; keine eigenen Presets, kein Speichern. |
| Format | Textdateien im Repo (`presets/<name>.txt`), dieselben Schlüssel wie die Szenen, aber ohne Noten, `seconds`, `rate`, `seed`, `clear`. Fehlende Schlüssel gelten als Standard, `init.txt` ist also leer. Einkompiliert (`include_str!`); der Renderer und die Tests lesen dieselben Dateien. |
| Auswahl | Init, Osc Dry, Osc Bowed, Pluck, Bell, Grain Cloud, Memory Drone, Self Ring. |

### 19.2 Pegel

- `Resonator::peak_resonance` liefert schon `max(Gewicht · T60)`. Die Stimme bildet daraus bei jeder Neuberechnung der Moden (Control-Rate) `unit = 2 · ln 1000 / (peak · fs)`; die Eigenrückführung nutzt `amount · unit`, die Einspeisung des Oszillators `unit`.
- Der Beitrag `OSC` in der Summe für das Ziel `RES` wird mit `unit` multipliziert, in einer Kopie der Quellenwerte (die Summen für `MEM` und `OUT` sehen den unveränderten Wert). Ohne Zelle `OSC`→`RES` ist die Ausgabe bitgleich zu 5a.
- Tests: Ein Sinus in der Stimmung ist durch den Resonator etwa so laut wie direkt (gemessen 1,00 bei Decay 0,2 s, 0,97 bei 2 s, 0,62 bei 8 s, dort noch nicht eingeschwungen; Prüfbereich 0,5 bis 2,0), unabhängig von der Tonhöhe (Note 45 bis 93); verstimmt ist er leiser als in der Stimmung. Die Szene `osc_into_res` kehrt auf einen normalen `osc.level` zurück.
- Offen für das Hörurteil: Ein Ton, der genau auf einen Modus fällt, bleibt der lauteste Fall; die Normierung deckt nur die Resonanzspitze, nicht jede Obertonkonstellation einer Säge.

### 19.3 Werkspresets

- **Datei:** `presets/<name>.txt`, Kommentar ab `#`. Im Renderer `scene::parse_sound` (neu): derselbe Parser wie `parse_scene`, aber Szenenschlüssel (`note`, `clear`, `seconds`, `rate`, `seed`) sind ein Fehler mit Zeilennummer. Ergebnis: `Sound { sample, voice }`.
- **Plugin:** Eine feste Liste `FACTORY: [(&str, &str)]` (Anzeigename, Text). `params::values_from_voice` (neu, Umkehrung von `voice_params`) macht aus den Kernparametern die Rohwerte aller Plugin-Parameter. Das Fenster setzt sie über den `ParamSetter` (je Parameter `begin`, `set`, `end`), schreibt die Matrix atomar in `patch` und stößt für die Grain-Quelle `select_choice` an. Die Auswahl steht in einer Auswahlbox oben im Fenster. Der zuletzt gewählte Name wird nicht gespeichert; gespeichert sind wie bisher die Parameterwerte.
- **Renderer:** `ergr-render preset <preset.txt> <aus.wav>` spielt einen Klang mit einer festen Tonfolge (C3, G3, Es3, C3 je 1,8 s im Abstand von 2 s) und schreibt WAV; das ist die Hörprobe ohne Live.
- **Klänge (Absicht, Werte aus den vorhandenen Presets und Szenen abgeleitet):**
  1. `init`: Standardweg Exciter → Resonator → Out, alle Standardwerte.
  2. `osc_dry`: Säge direkt auf den Ausgang, Resonator aus (Szene `osc_dry`).
  3. `osc_bowed`: Säge durch den Resonator, Exciter aus, mittlere Abklingzeit.
  4. `pluck`: Impuls und kurzes Rauschen, Material 0, kurzes Decay (Preset `plucked`).
  5. `bell`: Material 1, Helligkeit 1, langes Decay (Preset `metallic`).
  6. `grain_cloud`: Rauschgrains durch den Resonator, kein Impuls (Szene `noise_cloud`).
  7. `memory_drone`: ein Impuls je Note, Memory 1, trägt sich (Szene `memory_impulse_on`).
  8. `self_ring`: Impuls mit Eigenrückführung des Resonators (Szene `res_self`).
- **Tests:** Jede Datei parst; Namen und Dateien der Liste stimmen mit dem Ordner `presets/` überein; `init` ergibt `VoiceParams::default()` mit Standardpatch; Rundlauf `voice_params(values_from_voice(v)) == v` für alle Presets; Lautheitswächter: Jeder Klang, mit der Tonfolge gerendert, ist endlich, hat eine Spitze zwischen 0,05 und 0,8 und lässt die Stimme nach der letzten Note einschlafen. Der Wächter ist die Antwort auf „zu laut“: Ein neuer Klang, der den Limiter reißt, fällt durch.

### 19.4 Nicht Teil von 5a.1

Eigene Presets speichern und laden, Presetordner, Kategorien und Suche, Preset-Name im Projektzustand, Überblenden zwischen Presets, MIDI-Programmwechsel, Pegel je Zelle, ein gekrümmter `osc_level`-Regler (durch die Normierung unnötig, wird nach dem Hörurteil neu bewertet).

### 19.5 Risiken

1. **Presetwechsel setzt 29 Parameter nacheinander.** Live könnte daraus 29 Undo-Schritte oder viele Automationsereignisse machen; ungeprüft, kommt in die Live-Matrix.
2. **Wechsel der Grain-Quelle lädt im Hintergrund.** Ein Preset mit anderem Synthesesample hat kurz das alte Sample; kein Fehler, aber hörbar möglich.
3. **Normierung nur an der Resonanzspitze.** Eine Säge, die mehrere Moden trifft, kann lauter sein als die Spitze allein; der Lautheitswächter und das Hörurteil entscheiden, ob ein weiterer Faktor nötig ist.

### 19.6 Befunde aus der Umsetzung (6. November 2026)

Messwerte: `docs/sound-evaluation-routing.md`, Abschnitt 5a.1.

1. **Normierung:** Der Pegel eines Tons in der Stimmung durch den Resonator liegt bei 0,97 bis 1,00 des direkten Pegels (Decay 0,2 und 2 s), unabhängig von der Tonhöhe; bei Decay 8 s sind es 0,62, weil der Resonator nach 0,75 s noch nicht eingeschwungen ist. Vorher waren es 5,6 und mehr. Der Standardweg ist bitgleich.
2. **`osc_bowed` mit Einheitsverstärkung:** Mit `osc.level` 0,5 lag die Spitze bei 0,143, deutlich unter den anderen Klängen; `osc.level` 1,0 ergibt 0,286. Eine Säge trifft nicht jede Mode, darum liegt sie unter dem direkten Sinus. Der Wert ist ein Startwert fürs Hören.
3. **Lautheitswächter:** `crates/render/tests/factory_presets.rs` rendert jeden Klang in `presets/` mit einer festen Tonfolge und verlangt eine Spitze zwischen 0,05 und 0,8 und dass die Stimme einschläft. Alle acht erfüllen das (Spitze 0,25 bis 0,53).
4. **Fehler von mir, durch die Testzahl entdeckt:** Meine neue Testdatei `crates/render/tests/presets.rs` überschrieb die vorhandene Datei gleichen Namens (drei Tests der Etappe 2 zu `ergr_render::presets`). Aufgefallen, weil die Summe 300 statt der erwarteten 303 war. Wiederhergestellt aus der Historie, der neue Test heißt jetzt `factory_presets.rs`.
5. **Kosten:** Die erste Fassung der Normierung kopierte das Quellenfeld pro Sample (Mittel 473 ns); ohne Kopie liegt der Median bei 458 ns (Ende 5a: 453, `main`: 439).
6. **Plugin:** Die Auswahlbox setzt 29 Parameter nacheinander über den `ParamSetter` und die Matrix atomar, die Grain-Quelle über `select_choice`. Nicht geprüft: Wie viele Undo-Schritte Live daraus macht und ob ein Presetwechsel während der Wiedergabe knackt (Live-Matrix 37). `ergr-render` ist jetzt Abhängigkeit des Plugins; das Bundle bleibt bei 5,7 MB.


---

## 20. Preset speichern (Etappe 5a.2) [umgesetzt am 6. November 2026; Entwurf am 6. November bestätigt, Befunde in 20.7; Hörurteil und Live-Prüfung des Nutzers stehen aus]

Anlass: Der Nutzer will eigene Klänge als Presets speichern, nachdem die Werkspresets (19) im Fenster stehen. Entscheidungen des Nutzers: fester Ordner unter Dokumente und die Presets in der Auswahlbox unter den Werkspresets; bei vorhandenem Namen erst nachfragen; Löschen und Umbenennen im Finder (Knöpfe „Ordner öffnen“ und „Neu einlesen“).

### 20.1 Entscheidungen

| Thema | Entscheidung |
|---|---|
| Ablage | `~/Documents/Eurorack Grain Resonator/Presets/<Name>.txt`, neben dem Sample-Ordner (`Samples`). Fester Ordner, kein frei wählbarer (13/16: vom Nutzer verworfen). |
| Format | Dasselbe Textformat wie die Werkspresets (19.3): ein gespeichertes Preset lässt sich nach `presets/` ins Repo kopieren und wird so ein Werkspreset, und der Renderer spielt es mit `ergr-render preset`. |
| Inhalt | Alle Klangparameter, die Modul-Schalter, die Matrix und die Grain-Quelle. Nicht gespeichert: die Noten, das Gedächtnis, der Fensterzustand. |
| Namen | 1 bis 48 Zeichen, nur Buchstaben, Ziffern, Leerzeichen und `- _ . ( )`; kein Punkt am Anfang oder Ende, keine Leerzeichen am Rand. Namen der Werkspresets (Anzeigename und Dateiname, ohne Beachtung der Schreibweise) sind gesperrt, Werkspresets lassen sich nie überschreiben. |
| Überschreiben | Gibt es den Namen schon, fragt das Fenster „<Name> gibt es schon“ mit „Überschreiben“ und „Abbrechen“. |
| Verwalten | Löschen und Umbenennen im Finder. Das Fenster hat „Ordner öffnen“ und „Neu einlesen“ wie bei den Samples. |

### 20.2 Schreiben und Lesen

- **Schreiben:** `scene::format_sound(&Sound) -> Result<String, String>` (neu, neben `parse_sound`). Eine Kopfzeile als Kommentar, dann alle Schlüssel in fester Reihenfolge, je einer pro Zeile: `sample`, `material`, `brightness`, `decay_s`, `release_s`, `tune_semitones`, `level`, `excite.*`, `grain.*`, `memory.*`, `module.*`, `osc.*`, `patch`. Zahlen mit `{}` (kürzeste Darstellung, die bitgleich zurückgelesen wird). Rundlauf: `parse_sound(format_sound(s)) == s`. Die Grain-Quelle einer Datei steht als Dateiname ohne Pfad; ein Name mit `#` (beginnt für den Parser einen Kommentar) oder mit Steuerzeichen oder mit Leerzeichen am Rand lässt sich nicht speichern und ergibt einen Fehler mit Text.
- **Lesen:** `parse_sound` wie bei den Werkspresets. Eine Datei mit Fehler erscheint in der Liste und meldet beim Wählen den Fehler mit Zeilennummer im Fenster; sie bricht nichts ab. Eine fehlende Sample-Datei meldet der Lader wie bisher in der Statuszeile.
- **Datei schreiben:** Zuerst nach `<Name>.txt.tmp`, dann `rename` auf `<Name>.txt`. Damit liegt nie eine halb geschriebene Datei unter dem Namen.
- **Liste:** Alle `*.txt` direkt im Ordner (keine Unterordner), deren Name die Regeln in 20.1 erfüllt und der kein Werkspresetname ist, ohne Beachtung der Schreibweise sortiert, höchstens 500. Ein fehlender Ordner ergibt eine leere Liste; er wird beim ersten Speichern angelegt.

### 20.3 Fenster

Unter der Überschrift eine Zeile: Auswahlbox „Preset“ (zuerst die acht Werkspresets, dann ein Trenner „Eigene“ und deine Presets), Textfeld für den Namen, „Speichern“, „Ordner öffnen“, „Neu einlesen“ und eine Meldezeile (Erfolg oder Fehler). „Speichern“ ist ohne gültigen Namen gesperrt; die Meldezeile nennt den Grund. Nach dem Speichern steht das Preset in der Liste und ist gewählt. Das Setzen der Werte beim Wählen ist dasselbe wie in 19.3 (`apply`), jetzt für beide Quellen.

### 20.4 Tests

Host-frei: Rundlauf `parse_sound(format_sound(s)) == s` für alle Werkspresets und für Extremwerte (alle Zellen, alle Wellen, Grenzen aller Bereiche, Freeze an); Fehler bei Dateinamen mit `#`, Steuerzeichen und Rändern; Namensregeln (gültig, leer, zu lang, Pfadtrenner, Punkt am Anfang, gesperrte Werkspresetnamen in anderer Schreibweise); Speichern, Auflisten und Wiederlesen in einem Wegwerfordner; das Überschreiben ersetzt den Inhalt, und es bleibt keine `.tmp`-Datei übrig; fremde Dateien (`.wav`, Unterordner, ungültige Namen) erscheinen nicht in der Liste; ein fehlender Ordner ergibt eine leere Liste und wird beim Speichern angelegt. Das Fenster ist ohne automatische Tests (egui, Host); `pluginval` prüft die Editor-Tests, die Live-Matrix den Rest.

### 20.5 Nicht Teil von 5a.2

Löschen und Umbenennen im Fenster, Unterordner, Kategorien, Suche, Favoriten, Import und Export, Vorschau, Anzeige „geändert“, automatisches Speichern, Überschreiben von Werkspresets, Presets mit Noten.

### 20.6 Risiken

1. **Tippen in Live.** Ein Textfeld im Plugin-Fenster braucht Tastaturereignisse. Live könnte Tasten für sich beanspruchen (Leertaste startet die Wiedergabe, Buchstaben spielen über die Computertastatur Noten). Ungeprüft; die Live-Matrix prüft es als Erstes. Weicht Live aus, ist der Fallback ein automatischer Name („Preset“ plus Datum und Uhrzeit) statt des Textfeldes.
2. **Zugriff auf Dokumente.** macOS kann beim ersten Schreiben in `~/Documents` fragen. Der Sample-Ordner liegt schon dort; ungeprüft, ob die Freigabe für Live schon besteht.
3. **Momentaufnahme.** Das Speichern liest die Parameter nacheinander; automatisiert der Host gleichzeitig, kann ein Preset Werte aus zwei Zeitpunkten mischen. Für ein von Hand gestelltes Preset ohne Belang.

### 20.7 Befunde aus der Umsetzung (6. November 2026)

1. **Tests:** 313 grün (303 vorher, +3 `format_sound`, +7 eigene Presets). Die Summe habe ich diesmal gegen die erwartete Zahl abgeglichen (Lehre aus 19.6, Punkt 4); vor dem Anlegen der Testdatei `user_presets.rs` habe ich die Verzeichnisse auf vorhandene Namen geprüft.
2. **Rundlauf:** `parse_sound(format_sound(s)) == s` gilt für alle acht Werkspresets und für Extremwerte (alle Zellen, alle vier Wellen, Grenzen aller Bereiche, Freeze an, Sample-Datei mit Leerzeichen im Namen). Ein Dateiname, den der Parser falsch läse (`#`, Steuerzeichen, Leerzeichen am Rand, Vorsatz `synth:`), wird beim Speichern abgelehnt; der letzte Fall (`synth:`) steht nicht im Entwurf 20.2 und kam bei der Umsetzung dazu.
3. **Fenster:** Das Zeichnen sammelt nur eine `Action` (Auswahl, Speichern, Überschreiben, Ordner, Neu einlesen); sie wird nach dem Closure ausgeführt, weil der `ParamSetter` sich `gui_ctx` leiht und `&mut self` sonst nicht frei wäre. Das Namensfeld wird dafür vor dem Zeichnen aus dem Zustand genommen und danach zurückgeschrieben.
4. **Stillschweigend ignorierte Dateien:** Eine von Hand in den Ordner gelegte Datei mit einem Namen außerhalb der Regeln aus 20.1 (zum Beispiel `klang!.txt`) erscheint nicht in der Liste und meldet nichts. Das ist gewollt (der Ordner kann fremde Dateien enthalten), steht aber nicht im Fenster.
5. **Sample-Dateien in Presets:** Ein eigenes Preset speichert den Dateinamen der Grain-Quelle, nicht das Audio. Fehlt die Datei beim Laden, meldet der Lader das in der Statuszeile unten im Fenster, nicht in der Meldezeile der Presets.
6. **Bundle:** 5,8 MB (vorher 5,7 MB). `pluginval` Release Stufe 5 und 10 sowie Debug Stufe 10 bestehen, ohne Zeile mit `alloc`, `abort` oder `panic`.
7. **Ungeprüft:** das Fenster im Betrieb, Tippen im Namensfeld in Live (Risiko 1 in 20.6), die Freigabe für `~/Documents` unter macOS (Risiko 2). Beides prüft die Live-Matrix 39 bis 44.

---

## 21. Interface-Mängel beheben (Etappe 5a.3) [umgesetzt am 6. November 2026; Hörurteil und Blick des Nutzers im Fenster stehen aus]

Anlass: Der Nutzer nennt das Interface „pragmatisch, aber nicht schön“ (Screenshot, `docs/validation.md`, 6. November 2026) und sagt, Memory ändere nichts Hörbares. Entscheidungen des Nutzers: **nur die Mängel beheben** (keine neue Gestaltung, die kommt nach dem Oszilloskop 5b), und **Memory im DSP unverändert lassen**, nur sichtbar machen und besser zeigen.

### 21.1 Befund zu Memory

Im Screenshot hatte das Preset `patch = exc>res, res>res, res>out`: Grains und Memory waren mit nichts verbunden, ihre Regler konnten nichts ändern (Memory 0 gegen 1: −196 dB). Bei verbundenem Memory misst es sich so (Abweichung vom Signal ohne Memory): Pluck +16 dB (Memory 1) und −0,7 dB (0,3), Bell +8 dB, Memory Drone +12 dB, Grain Cloud −7 dB und −17,5 dB, `dry_drum` mit Standardpatch −3,7 dB. Bei Impulsen trägt sich der Klang hörbar selbst, bei Rauschgrains kaum. Das Fenster zeigte nicht, dass ein Modul ohne Ausgang wirkungslos ist.

### 21.2 Maßnahmen

| Mangel | Maßnahme |
|---|---|
| „→“ und „●“ erschienen als leeres Kästchen | Matrix-Zellen (gefüllter Punkt gegen Ring, mit Hinweistext „Quelle nach Ziel“) und der Pfeil in der Modulleiste werden gezeichnet; die Spaltenköpfe tragen keine Pfeile mehr |
| Modul ohne Ausgang sieht lebendig aus | `Patch::has_output(src)`; Gruppen Anregung, Oscillator, Grains und Memory werden bei fehlendem Ausgang abgedunkelt und tragen „nicht verbunden“ in der Überschrift, bleiben aber bedienbar. Der Resonator zeigt nur „Ausgang nicht verbunden“ und wird nicht abgedunkelt, weil `Level` für alle Quellen gilt. Ausgeschaltete Module sind weiter gesperrt und tragen „aus“. |
| Sample-Auswahl außerhalb des Fensters | Die Gruppe „Grain-Quelle“ steht rechts unter Memory statt unter beiden Spalten; die Fensterhöhe bleibt 700 |
| Zahlen wie `0.092950076 s` | Decay, Release, Noise Decay, Grain Size und Density zeigen etwa drei gültige Stellen (`0.093 s`, `110 ms`, `1.74 /s`); die Eingabe per Tippen bleibt |

### 21.3 Tests

`a_source_is_routed_when_it_has_at_least_one_cell_going_out` (Standardpatch und „Self Ring“) und `every_slider_shows_a_short_number_whatever_its_position` (alle 21 Regler an sechs Positionen: höchstens drei Nachkommastellen und acht Zeichen, rot vor der Änderung mit `0.052311435`). Das Fenster selbst hat keine automatischen Tests; `pluginval` prüft die Editor-Tests (Release Stufe 5 und 10, Debug Stufe 10 bestehen).

### 21.4 Nicht Teil von 5a.3

Neue Gestaltung (Farben je Modul, Schrift, Abstände), Anordnung der Gruppen entlang des Signalwegs, Zusammenführung von Modulleiste und Matrix, Platz für das Oszilloskop, Änderungen an Memory im DSP.

### 21.5 Befunde

1. **Die Ursache der Kästchen habe ich nicht im Code geprüft.** Die Annahme, dass der Standardfont von egui „●“ und „→“ nicht enthält, stammt aus dem Screenshot. Die Maßnahme (selbst zeichnen) hängt nicht davon ab, ob die Annahme stimmt.
2. **Das neue Layout habe ich nicht gesehen.** Das Fenster lässt sich ohne Host nicht rendern; ob die Grain-Quelle rechts sauber unter Memory sitzt, ob die Abdunklung gut lesbar ist und ob die Punkte klar genug sind, zeigt erst Live (Matrix 45 bis 50).
3. **Test vor Code:** Beim Test für `has_output` habe ich Test und Code in einem Schritt geschrieben, ohne den Test erst rot zu sehen. Der Wächtertest für das Zahlenformat war rot (`0.052311435`).
4. **Testzahl:** 315 grün (313 vorher, +1 `has_output`, +1 Formatwächter), gegen die Erwartung abgeglichen. Bundle 5,8 MB.

## 22. Memory hörbar machen (Etappe 5a.4) [umgesetzt am 6. November 2026; Hörurteil des Nutzers steht aus]

Anlass: Der Nutzer meldet nach 5a.3 erneut, dass Freeze, Order, Memory und Leeren nichts ändern, auch nicht bei jedem Modul auf Memory und zusätzlich auf dem Ausgang (`docs/validation.md`, „Rückmeldung des Nutzers zu Etappe 5a.3“). Er wählte aus drei Wegen „eigener Zeit-Regler und Ausgangspegel“.

### 22.1 Befund

1. **Memory → Ausgang war etwa 48 bis 53 dB zu leise.** `src[MEM]` ist auf den Eingang des Resonators skaliert (`MEMORY_GAIN` · `noise_scale` · Pegelfolger, Abschnitt 17.4); derselbe Wert ging unverändert in die Ausgangssumme. Der Resonator ist dort die dominante Quelle, Memory nicht zu hören.
2. **Die Rückblickzeit war der Grain-Regler „Position“** (0 bis 2 s, Abschnitt 17.3). Im Live-Set des Nutzers stand er auf 0,385 (0,77 s) bei 0,32 s Decay: Der Ring ist dort leer, die erste Note kann vom Gedächtnis nie beeinflusst werden. Das Fenster sagte das nirgends.
3. **Gedächtnis-Grains starten nur, solange die Note gehalten wird** (`gate`); die MIDI-Noten im Set sind 0,125 s lang. Das ist **nicht** geändert (22.4).

### 22.2 Maßnahmen

| Mangel | Maßnahme |
|---|---|
| Ausgang 50 dB zu leise | `voice.rs`: `src[MEM]` bleibt für Resonator und Rückführung wie zuvor (gleicher Ausdruck, gleiche Reihenfolge der Faktoren); für die Ausgangssumme wird `src[MEM]` durch `mem_out = Wiedergabe · memory · fade` ersetzt, den Ringpegel (ohne `MEMORY_GAIN`, `noise_scale` und Pegelfolger; der Pegelfolger gehört zur Rückführung). Memory 1 am Ausgang liegt etwa auf dem Pegel der Resonator-Aufnahme. |
| Rückblick hängt an der Grain-Position | Neues Feld `MemoryParams::time_s` (Sekunden, 0 bis 2 = Ringlänge, Standard 0,1 s) und Plugin-Parameter `memory_time` („Memory Time“, Regler „Time“ in der Memory-Gruppe, gekrümmt wie Decay). Die Gedächtnis-Grains lesen bei `time_s`, gestreut um bis zu ±20 % · Jitter (vorher: ±5 % des Rings, also ±0,1 s, was bei kurzen Zeiten die Grenze unterschritten hätte). `grain.position` gilt nur noch für das Sample. Szenen- und Preset-Schlüssel `memory.time`. |

### 22.3 Tests

Neu: `memory_at_the_output_is_about_as_loud_as_the_resonator_it_replays` (vorher rot: −48,2 dB, Soll −12 bis +3 dB) und `memory_at_the_output_scales_with_the_memory_amount` (routing.rs), `the_look_back_time_sets_the_replay_distance_and_the_grain_position_does_not` und `the_jitter_spreads_the_look_back_time_by_at_most_twenty_percent` (memory_grains.rs), `the_look_back_range_ends_where_the_ring_ends` (params.rs). Erweitert: Standardwerte und Grenzen von `MemoryParams`, Parameter-IDs (30), Wertebereiche, Zahlenformat, Abbildung Parameter → Kern, Szenenformat (`memory.time` lesen, prüfen, Rundlauf). Die Hilfsfunktion `steady` in `memory_grains.rs` setzt die Grain-Position auf 0,77, damit die meisten Tests dort zeigen, dass sie für das Gedächtnis nichts mehr bedeutet. Alte Tests, die den Rückblick über die Position setzten, rechnen Zeit = 2 s · alte Position (Szenen `memory_*.txt` tragen `memory.time` entsprechend). Standardpfad bitgleich (Hash in `tests/grains.rs` unverändert).

### 22.4 Nicht Teil von 5a.4

Neue Gedächtnis-Grains auch nach dem Loslassen (solange der Ring Inhalt hat), eine andere Wirkung von Memory (zum Beispiel als Echo oder Looper), Skalierung von Memory → Gedächtnis (bleibt wie zuvor, wegen der Rückkopplungssicherheit), Anzeige der Rückblickzeit im Fenster außer dem Regler.

### 22.5 Befunde

1. **Ich habe „es ändert sich gar nichts“ im Renderer nicht reproduziert.** Mit den Werten aus dem Live-Set (Memory 1, Standardpatch) wirkt Memory ab der zweiten Note messbar. Die beiden Mängel in 22.1 sind belegt, ob sie die Beobachtung in Live vollständig erklären, nicht.
2. **Messung nach der Änderung** (Werte aus dem Live-Set, Standardpatch, vier Noten à 0,125 s): Memory 1 gegen 0 bei Time 0,1 s nur +1,8 dB, Spitze unverändert (0,225); mit zusätzlichem `mem>out` kommt eine Komponente 9,1 dB unter dem Signal dazu (vorher −49 bis −53 dB). Bei 0,5 s langen Noten: +11,5 dB (Time 0,1 s). **Mit Memory nur über den Resonator bleibt der Effekt bei sehr kurzen Noten klein**, weil Gedächtnis-Grains nur während der gehaltenen Note starten (22.1, Punkt 3).
3. **Alte Zustände klingen anders:** Ein gespeichertes Preset oder Projekt mit `memory > 0` liest jetzt bei 0,1 s statt bei `grain.position · 2 s`. Das Werkspreset „Memory Drone“ trägt `memory.time = 0.1` (entspricht der alten Position 0,05).
4. **Testzahl:** 320 grün (315 vorher, +5 neue Tests), gegen die Erwartung abgeglichen.

## 23. Oszilloskop (Etappe 5b) [gebaut am 7. November 2026 nach Entwurf, den der Nutzer in den drei Hauptpunkten bestätigt hat; das Fenster ist ungesehen, Blick und Hörurteil des Nutzers stehen aus]

Dieser Abschnitt ersetzt die Skizze 18.4. Entscheidungen des Nutzers: das Oszilloskop sitzt **rechts im Fenster** (das Fenster wird breiter), es zeigt **eine Kurve** an **einem Messpunkt**, und 5b bringt **nur das Oszilloskop** im heutigen Stil (die neue Gestaltung folgt als eigene Etappe).

### 23.1 Entscheidungen

| Thema | Entscheidung |
|---|---|
| Messpunkte | `EXC`, `OSC`, `GRN`, `MEM`, `RES`, `OUT`; ein Messpunkt zur Zeit, gespeichert im Plugin-Zustand (`probe`, Standard `OUT`), nicht automatisierbar. |
| Ansichten | Zeitbereich und Spektrum, umschaltbar; dazu „Halten“ (Anzeige einfrieren). Ansicht, Zeit pro Teilung und Triggerpegel sind Zustand des Fensters und gehen beim Schließen des Plugins verloren (kein eigener Zustandseintrag). |
| Platz | Rechte Spalte, etwa 440 Pixel; `WINDOW_SIZE` wird 1400 × 700 (vorher 960 × 700). |
| Aufnahme | Der Audiothread schreibt den Messpunkt in einen lockfreien Ring (SPSC) fester Größe: 32 768 Samples (0,68 s bei 48 kHz), `AtomicU32` je Sample, ein Zähler je Block. Nichts wird im Audiopfad allokiert, es gibt keine Sperre und kein `unsafe`. |
| Lesen | Das Fenster kopiert die letzten `n` Samples und prüft danach, dass der Schreiber den ältesten kopierten Wert nicht überschrieben hat (wie ein Seqlock, mit `fence(Acquire)`); sonst Wiederholung, nach drei Fehlversuchen ein Bild ohne Aktualisierung. |
| Messpunktwechsel | Beim Wechsel merkt der Schreiber die Zählerstellung (`epoch`); das Fenster zeigt nur Samples ab dieser Stelle und sonst „sammle …“. Es mischt nie zwei Messpunkte. |
| FFT | **Eigene Radix-2-FFT** (etwa 30 Zeilen, `f64`), nicht `realfft`: Abweichung von 18.4, weil keine neue Abhängigkeit für 30 Zeilen nötig ist. Geprüft gegen eine naive DFT. |
| Fensterfunktion | Hann, Größe 8192 (5,9 Hz je Bin bei 48 kHz), auf Sinus-Spitzenwert normiert (0 dBFS = Sinus mit Amplitude 1). Spitze und Pegel per parabolischer Interpolation auf den dB-Werten. Flat-Top ist verworfen: Er liest Pegel noch genauer, trennt aber dicht liegende Moden schlechter, und der Resonator hat dicht liegende Moden. |
| Mittelung | Keine in 5b. „Halten“ ersetzt sie vorerst. |
| Zeitbereich | Trigger auf steigende Flanke mit einstellbarem Pegel, Zeit pro Teilung 0,5, 1, 2, 5, 10 und 20 ms, zehn Teilungen (der Ring von 0,68 s trägt höchstens die halbe Länge als Bild, die andere Hälfte ist Raum zum Suchen der Flanke; bei hoher Samplerate wird das Bild auf diese Hälfte begrenzt). Zusätzlich eine Höhenstufe (±1 bis ±0,01), damit leise Messpunkte wie Grains oder Memory lesbar sind. Ohne Flanke läuft das Bild frei. |
| Spektrum | Logarithmische Frequenzachse 20 Hz bis Nyquist, Pegelachse −120 bis 0 dBFS, Spitzenablesung (Hz, dB), Cursor mit Hz und dB. |
| Messpunktaufnahme | Die Stimme gibt den Messpunkt Sample für Sample heraus (`Voice::render_tapped`), ohne den Klang zu ändern. |

### 23.2 Was jeder Messpunkt zeigt

| Messpunkt | Signal | Anmerkung |
|---|---|---|
| EXC | Anreger nach dem Modulschalter (`src[EXC]`) | 0, wenn das Modul aus ist |
| OSC | Oszillator nach Pegel und Modulschalter | 0, wenn aus; ohne die Normierung für den Resonator-Eingang |
| GRN | Sample-Grains, wie sie in die Matrix gehen (`src[GRN]`) | 0, wenn aus oder Level 0; enthält die Rauschnormierung (Abschnitt 4.2) und die Anschlagstärke |
| MEM | Gedächtnis auf Ringpegel (`mem_out`, Abschnitt 22.2) | 0, wenn aus oder Memory 0; nicht die auf den Resonator skalierte Rückführung |
| RES | Resonatorausgang (`src[RES]`) | vor `level` und Begrenzer |
| OUT | Ausgang der Stimme nach `level` und `soft_limit` | genau das, was der Host bekommt (Mono, die rechte Seite ist eine Kopie) |

Ist die Stimme still (`!active`), liefert jeder Messpunkt 0.

### 23.3 Aufbau und Verteilung

- `dsp-core`: `Probe` (Aufzählung der sechs Messpunkte) und `Voice::render_tapped`/`Engine::process_tapped`; `render` und `process` bleiben und rufen dieselbe innere Funktion ohne Messpunkt.
- `plugin/src/scope.rs`: `ScopeRing` (Ring, Zähler, `epoch`, Samplerate) und reine Rechenfunktionen (`fft`, `spectrum_db`, `peak`, `find_trigger`), ohne Fenster testbar.
- `PluginCore`: hält den Ring und einen Zwischenpuffer, der in `activate` mit der größten Blockgröße des Hosts angelegt wird (nicht im Audiopfad); größere Blöcke werden in Stücken verarbeitet.
- `ErgrParams`: `#[persist = "probe"] probe: AtomicU32`.
- `ErgrEditor`: rechter Bereich mit Auswahl, Ansicht, Zeichnung und Ablesung (`egui::Painter`, kein `egui_plot`); Neuzeichnen alle 33 ms nur solange das Fenster offen ist.

### 23.4 Abnahme

Als Test der Rechenfunktionen ohne Fenster: ein Sinus mit 1 kHz und −6 dBFS wird auf höchstens ±1 Hz und ±0,5 dB abgelesen, ebenso Sinus bei 440 Hz, 997,3 Hz und 5 kHz in mehreren Pegeln und mit Abständen zwischen den Bins. Dazu: Der Messpunkt ändert den Klang nicht (bitgleich mit und ohne, jede Blockgröße); `OUT` ist gleich dem gerenderten Ausgang; ausgeschaltete Module liefern 0; der Ring liefert das Geschriebene, ohne dass ein Schreiber den Leser zerreißt (Test mit Thread). In Live: Matrix 57 bis 63 in `docs/validation.md`.

### 23.5 Nicht Teil von 5b

Zwei Kurven oder ein Frequenzgang aus Ein- und Ausgang, Mittelung, Wasserfall, Einstellung der FFT-Größe, Zustand der Ansicht im Projekt, Messpunkt hinter dem Pegelregler getrennt vom Begrenzer, neue Gestaltung.

### 23.6 Risiken

1. **Das Fenster ist nicht gesehen.** Es gibt keine Fenstertests; Breite, Zeichnung und Lesbarkeit zeigen erst Live (Matrix 57 bis 63).
2. **Breite 1400.** Auf Bildschirmen unter etwa 1440 Pixel Breite passt das Fenster nicht; der Bildschirm des Nutzers ist nicht belegt.
3. **Abklingende Klänge.** Das Spektrum eines abklingenden Resonators zeigt wegen der Fensterung keinen exakten Pegel; die Abnahme gilt für stationäre Sinus. „Halten“ und ein Impuls am Eingang sind der Weg zum Frequenzgang.
4. **Last.** Ein atomarer Schreibzugriff je Sample im Audiopfad; Messung steht aus und kommt in die Befunde.

### 23.7 Befunde aus der Umsetzung (7. November 2026)

1. **Das Fenster ist nicht gesehen.** Das Zeichnen läuft in Tests ohne Host durch (`tests/scope_view.rs`: leerer Ring, Stille, Sinus bei 48 und 384 kHz, Gleichanteil, Übersteuerung, beide Ansichten, alle Teilungen, mit und ohne „Halten“; ein gefüllter Ring zeichnet mehr Formen als ein leerer). Das beweist, dass nichts abstürzt, nicht dass es gut aussieht. Breite 1400, Lage der Spalte, Lesbarkeit der Beschriftung, Farben und Cursor zeigen erst Live (Matrix 57 bis 63).
2. **Abweichungen vom Plan:** (a) Zeitstufen nur bis 20 Millisekunden je Teilung statt 100: der Ring trägt bei zehn Teilungen plus Suchraum nicht mehr; (b) eine Höhenstufe kam dazu (nicht im Entwurf), weil Grains, Memory und Resonator weit unter Vollaussteuerung liegen; (c) `PluginCore` bekommt den Ring über `with_scope` statt über `new`, damit die bestehenden Aufrufe unverändert bleiben; (d) die Zeichenfläche und die Auswahl liegen in `scope_view.rs`, nicht in `editor.rs`.
3. **Abnahme der Rechnung:** Sinus bei 440, 997,3, 1234,5, 5000 und 15 000 Hz, je −1, −6, −20 und −60 dBFS, je drei Phasen (60 Fälle): größte Abweichung **0,093 Hz und 0,153 dB** (verlangt: 1 Hz und 0,5 dB). Rechteck mit Grundton 1000,5 Hz liest 4/π auf 0,5 dB; ein zweiter Sinus bei −30 dBFS verschiebt die Ablesung eines lauten nicht. Die FFT stimmt mit einer naiven DFT auf 1e-9 überein.
4. **Ring:** Der Test mit Schreiberthread besteht; ich habe ihn per Mutation geprüft (Überhol-Prüfung gegen `claimed` abgeschaltet: der Test schlägt mit „zerrissene Lesung“ fehl). Bei der ersten Fassung war der Test wirkungslos (Lesung zu kurz, der Schreiber überholte nie); erst mit einer Lesung über fast den ganzen Ring und einem gebremsten Schreiber greift er. Ob der Schreiber überholt, hängt von der Last des Rechners ab; deshalb verlangt der Test es nicht, die Mutationsprüfung ist einmalig von Hand gelaufen.
5. **Test vor Code:** Bei den Aufgaben 2, 3 und der Hilfsfunktionen in 5 habe ich Tests und Code zusammen geschrieben, bevor ich die Tests laufen ließ (der Test war nicht erst rot). Bei Aufgabe 1 und 4 war die Schnittstelle neu, der Übersetzungsfehler zählte als rot.
6. **Last:** 30 s Audio durch `PluginCore::process` (Standardpatch, Block 512, Release): kleinster Lauf mit und ohne Messpunkt gleich (916,7 ms), Median +4 % (1036 gegen 1080 ms), Streuung der Läufe 917 bis 1391 ms. Der Aufschlag liegt unter der Messstreuung. Die ganze Stimme braucht etwa 3 % Echtzeit, der Messpunkt also höchstens einen kleinen Bruchteil davon. Ein erster Messlauf zeigte „mit Messpunkt schneller“; das war Rauschen.
7. **Testzahl:** 354 grün (320 vorher; Messpunkt im Kern 8, Ring 6, Rechnung 13, Anbindung 5, Zeichnen 2), gegen die Erwartung abgeglichen.
8. **Nicht getan:** Mittelung, zweite Kurve, Zustand der Ansicht im Projekt (Ansicht, Zeit pro Teilung, Höhe und Trigger gehen beim Schließen des Plugins verloren; der Messpunkt bleibt), Messung des Pegels „Spektrum eines abklingenden Resonators“ (die Abnahme gilt für stehende Sinus).


## 24. Interface-Umbau (Petrol-Entwurf) [gebaut am 7. November 2026 nach dem Entwurf `docs/superpowers/specs/2026-11-07-grain-resonator-interface-design.md`; im Host nicht gesehen, Live-Matrix 64 bis 74 steht aus]

Plan: `docs/superpowers/plans/2026-11-07-interface-umbau.md`. Die Oberfläche ist nativ in Rust und egui (`crates/plugin/src/ui/`), das HTML aus `docs/ui-concept/2026-11-07/` ist nur Referenz. Klang, Parameter-IDs, Presetformat, Routingbits und die Audiothread-Grenzen sind unverändert (`core.rs`, `params.rs`, `presets.rs`, `dsp-core` ohne Änderung; ein Test gegen die Basislinie vor dem Umbau hält Werte, Routing und Quelle aller Werkspresets und eines eigenen Presets fest).

### 24.1 Aufbau

1400 × 840 Punkte (`ui::layout`), Stufen 100 und 90 Prozent über `egui::Context::set_zoom_factor`, Startwert 90 Prozent (1260 × 756). Platten für Exciter, Oscillator, Grains (mit der Quelle), Memory, Resonator und Out; Signalweg als kleine Matrix; Patchbay als zweite Ansicht mit Buchsen, Kabeln und großer Matrix auf demselben `Patch`; Monitor als flacher Streifen; Kopf mit Presetwahl, Speichern-Dialog, Menüs, Größe und Ansicht; Statuszeile. Die Eingabelogik der Regler (`param_edit`) und der Patchbay-Auswahl (`patchbay`) liegt ohne egui und Host und ist einzeln getestet.

### 24.2 Entscheidungen und Abweichungen vom Plan

1. **Gesten werden sicher beendet.** `nice-plug-egui 0.5.1` ruft `NiceEguiApp::editor_closed` nie auf. Darum hängt `open_window` einen `CloseGuard` in den egui-Kontext, dessen `Drop` jede offene Geste mit `end_set_parameter` beendet; zusätzlich beendet jedes Bild Gesten, deren Zeiger nicht mehr gedrückt ist oder deren Regler nicht gezeichnet wurde. Bewiesen ist der Mechanismus (Test: Kontext freigeben, `End` aufgezeichnet); dass der Host das Fenster beim Schließen wirklich freigibt, zeigt erst Live (Nr. 73).
2. **Größenwunsch.** egui-baseview setzt den Zoom vor der Fensteränderung und protokolliert ein Scheitern nur. Der `ZoomTracker` stellt nach einer Sekunde einmal auf die Stufe zurück, die ins Fenster passt, und die Statuszeile nennt es. egui-baseview rechnet bei jeder Zoomänderung „bisherige Punktgröße mal neuer Zoom“ als neue Fenstergröße; das stimmt nach einem erfüllten Wunsch, aber eine Korrektur hätte 1134 × 680 (abgelehntes Wachsen) oder 1555 × 933 (abgelehntes Schrumpfen) angefordert. Darum sendet der Editor in dem Bild, in dem ein neuer Zoom gilt (egui setzt ihn erst am Anfang des nächsten Durchlaufs), `ViewportCommand::InnerSize(1400 × 840)`; egui-baseview rechnet das mit dem neuen Zoom. Dass Live den Wunsch annimmt, ist ungesehen (Nr. 65).
3. **Tastatur.** egui macht aus einer Pfeiltaste ohne Modifikator eine Fokusrichtung und gibt Tasten nur an den Host weiter, solange es keinen Fokus hält. Darum nimmt nur ein reiner Klick (nicht ein Zug) den Fokus, ein fokussierter Regler sperrt die Pfeiltasten gegen die Fokusrichtung (`set_focus_lock_filter`), und der Fokus geht mit dem Zeiger zurück: die Leertaste startet nach dem Drehen eines Reglers weiter den Transport von Live (Nr. 64 prüft es). Tab-Navigation ohne Zeiger über dem Regler gibt es dadurch nicht. Ein offenes Eingabefeld ohne Fokus oder an einem gesperrten Regler wird verworfen.
4. **Meldungen.** Ändert sich der Ladezustand der Quelle, verschwinden ältere Meldungen der Preset-Aktionen und des Größenwechsels: ein Ladefehler bleibt nicht unter „gespeichert“ verborgen. „AN“ und „AUS“ sind 11 Punkte groß.
5. **Meldestreifen.** „NICHT VERBUNDEN“ steht in einem festen 14-Punkte-Streifen unter der Trennlinie der Platte (in der Kopfzeile ist neben dem Schalter kein Platz); Exciter und Oscillator nutzen deshalb kleine Regler.
6. **Wortlaut.** Kabel und Zellen heißen „Exciter nach Resonator“ statt mit Pfeil: dem egui-Standardfont fehlen Pfeil und Chevron (Rückmeldung vom 6. November), der Chevron der Tasten ist gezeichnet. Titel tragen Laufweite über `extra_letter_spacing` (Wert 1,2 geschätzt, nicht aus dem SVG gemessen).
7. **Vom Entwurf nicht übernommen:** „01“, „INTERFACE STUDY 01“, „Entwurf · ohne Audio“ und „BEISPIELKURVE“ (Spec: gehören ausschließlich zum Entwurf). Graphit ist nicht gebaut.
8. **Kleinere Schnittstellenabweichungen:** `KnobSize` hat fünf statt vier Stufen; `HeaderView` trägt Namensfeld, Überschreibabfrage und `just_saved`; `signal_matrix` liefert, ob „Patchbay“ geklickt wurde; `patchbay_view` bekommt `enabled`; `ErgrEditor::ui` ruft `show`, weil ein `Frame` nur im echten Fenster entsteht. Alle Rulings stehen im Ledger der Ausführung und sind in der Abschlussmeldung aufgelistet.
9. **Bekannte Lücken:** Die AN-Leuchte ist amber, im Modell trägt sie die Quellfarbe des Moduls. Der Ladezustand der Quelle steht im Tooltip des Quellenfelds und in der Statuszeile (solange keine Preset-Meldung ihn verdeckt), nicht als eigene Zeile auf der Platte. Die Menüs (Preset, „···“, Größe) nutzen egui-Popups im Standardstil.

### 24.3 Prüfung

- `cargo test --workspace`: **449** Tests grün (354 vorher, 95 neu: Testhost und Basislinie 3, Palette 7, Geometrie und Zoom 9, Regler und Gesten 25, Platten und Tasten 6, die sechs Platten 9, Routing 11, Monitor 2, Kopf 8, ganzer Editor 12, Fokus und Schriftgröße der Widgets 3). Die letzten acht entstanden aus der Prüfung des ganzen Zweigs durch einen frischen Reviewer (Pfeiltasten, Fokus, Eingabefeld, `InnerSize`, Meldungsvorrang, Schriftgröße); jeder war zuerst rot. Die Tests von Gesten, Routing und Editor laufen gegen einen Testhost, der Aufrufe aufzeichnet und Werte wirklich anwendet.
- Test vor Code: Aufgaben 0 bis 9 und der Editor-Test in Aufgabe 10 waren zuerst rot (Übersetzungsfehler zählt als rot; bei Aufgabe 10 stellte ich den fertigen Code per `git stash` zurück, um Rot zu sehen, weil ich ihn vor den Tests geschrieben hatte).
- `pluginval` 1.0.4, Debug-Bundle (`assert_process_allocs`) Stufe 10 und Release-Bundle Stufe 5 und 10: jeweils SUCCESS mit den Editor-Tests; im Debug-Log keine Zeile mit `alloc`, `abort` oder `panic`. Das Release-Bundle ist arm64 mit `GetPluginFactory`. Es liegt in `target/bundled/` und ist nicht installiert.
- **Gesehen (Bilder ohne Host, `egui_kittest` mit wgpu auf Metal):** Instrument, Patchbay, beide Stufen, Komponentenseite, Monitor in Zeit und Spektrum. Dabei fielen zwei Mängel auf und sind behoben (AN/AUS-Schalter berührte die Leuchte; im Spektrum überdeckte „−100“ die Frequenz „20 Hz“).
- `cargo clippy` lief nicht: die Komponente ist für die Toolchain 1.99.0 nicht installiert, und ich installiere keine Toolchainbestandteile ohne Auftrag. `cargo build` und alle Tests sind warnungsfrei.

### 24.4 Nicht gesehen und nicht geprüft

**Befund aus Live (8. November) und Korrektur: Rahmen größer als der Inhalt.** Das oben beschriebene Risiko trat ein: Live legte den Rahmen mit 1400 × 840 an, der Inhalt war 1260 × 756 groß und saß unten links. Zwei Ursachen, beide in den Abhängigkeiten. Erstens meldet `nice-plug-egui` über `getSize` die Layoutgröße in egui-Punkten, auf macOS unabhängig vom Zoom. Zweitens ruft `baseview::Window::resize` (damit auch jeder Zoomwechsel) die Host-Rückrufe nicht, Live bekam einen Größenwechsel also nie mitgeteilt. Korrektur in `crates/plugin/src/host_frame.rs`: `FrameEditor` umhüllt den egui-Editor und meldet auf macOS `window_size(Zoom)`; `HostLink` gibt dem Editor die Host-Rückrufe, damit er in dem Bild, in dem sich der Zoom ändert, `resizeView` auslöst. Die Rückrufe bleiben dem Fensterthread vorbehalten (`GuiOnly`, ein anderer Thread erreicht sie nie). Getestet ohne Host (`tests/host_frame.rs`, `ui_editor.rs`). In Live bestätigt (8. November): beim ersten Öffnen bei 90 Prozent passt der Rahmen zum Inhalt. Größenwechsel im Menü und erneutes Öffnen stehen noch aus (Nr. 65). Bleibt der Rahmen falsch, ist `ui::layout::START_ZOOM = 1.0` die Notlösung für das erste Öffnen. Auf Windows und Linux ungeprüft: dort meldet `nice-plug-egui` die Größe physisch und mit eingerechnetem Zoom, der Wrapper reicht sie unverändert durch.

Live (Ableton): Öffnen, Schließen, Fokus, Größenwechsel, Lesbarkeit im tatsächlichen Fenster, Host-Automation, Beenden von Gesten beim Schließen, Platz auf dem Bildschirm des Nutzers (Bildschirmgröße ist nicht belegt), Last der Zeichnung (Nr. 64 bis 74). Kontrast: gerechnet gegen die hellste und dunkelste Stelle der Platten (Palette-Tests), nicht im Host gemessen. Windows und Linux: weiter ungeprüft.
