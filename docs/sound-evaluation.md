# Klangbewertung Etappe 2 — Resonator

Stand: 2. Oktober 2026. Rechner: MacBookPro17,1 (Apple M1, 8 GB RAM), macOS 14.7. Build: Release, `rustc 1.99.0`, Branch `etappe-2-resonator`.

## Abnahmekriterien (PLAN.md, Etappe 2) und Belege

| Kriterium | Beleg | Status |
|---|---|---|
| Keine NaN/Inf im getesteten Bereich | `tests/robustness.rs::all_sample_rates_blocks_notes_and_parameter_corners_stay_finite_and_within_one` (5 Sampleraten × 32 Parameterecken × 5 Block/Note-Kombinationen); Gegenprobe: ohne `soft_limit` scheitern 2 Tests | bestanden, 2. Oktober 2026 |
| Keine ungeplante Dauerschwingung | `no_unplanned_sustain_after_note_off_for_any_release_time` (Release 0,01/0,3/5 s: nach 1,5× Release ≥ 50 dB leiser), `voice_switches_itself_off_and_then_writes_exact_zeros`, `a_long_session_stays_finite_and_ends_in_exact_silence`; Gegenprobe: bei ignoriertem Note-off scheitern 3 Tests | bestanden, 2. Oktober 2026 |
| Keine hörbaren Reglerknackser | `abrupt_parameter_jumps_glide_instead_of_clicking` (Differenz zum ungestörten Lauf ≤ 0,01 in den ersten 32 und ≤ 0,02 in den ersten 64 Samples nach einem abrupten Sprung, Spitze ≤ 1,7× des Referenzwerts); Hörprobe: Gesamturteil „alle drei brauchbar“ (keine Knackser, kein Zischen oder Brummen) | bestanden, 2. Oktober 2026 |
| Sampleraten 44,1/48/96 kHz, Blockgrößen, Stille, Extreme | `robustness.rs`, `voice.rs::output_is_bit_identical_for_every_block_size`, `render/tests/presets.rs::every_preset_is_audible_finite_and_within_range_at_all_rates` | bestanden, 2. Oktober 2026 |
| Stimmung auf ±3 Cent | `mode.rs::rings_at_the_requested_frequency_within_three_cents`, `voice.rs::a4_rings_at_440_hz_within_three_cents`, `tune_parameter_shifts_pitch_by_semitones` | bestanden, 2. Oktober 2026 |
| Bereits ohne Grains und Effekte musikalisch brauchbar | Hörprobe, Urteil des Nutzers: „Alle drei brauchbar“ | bestanden, 2. Oktober 2026 |

Testlauf: 68 Tests in 19 Testbinaries, keine Warnung (`cargo test --workspace`), Stand nach dem Schlussreview (siehe unten).

## Messwerte (nur dieser Rechner, kein Hardwarebezug)

Szenario: ungünstigster Fall des Resonators (Material 1, Brightness 1, Decay 10 s, bis zu 32 Moden, Rauschanregung, alle 0,25 s neu angeschlagen), 20 s Audio, Release-Build.

| Samplerate | Block | Rechenzeit | Echtzeitfaktor | ns/Sample | Stimme im Speicher |
|---|---|---|---|---|---|
| 44 100 Hz | 64 | 0,348 s | 57,5× | 395 | 976 Byte |
| 48 000 Hz | 32 | 0,387 s | 51,7× | 403 | 976 Byte |
| 48 000 Hz | 64 | 0,386 s | 51,9× | 402 | 976 Byte |
| 48 000 Hz | 512 | 0,386 s | 51,8× | 402 | 976 Byte |
| 96 000 Hz | 64 | 0,781 s | 25,6× | 407 | 976 Byte |

Die Kosten pro Sample sind von Blockgröße und Samplerate praktisch unabhängig. Das gilt für eine Stimme auf diesem Rechner und diesem Build. Daraus folgt **keine** Aussage über Polyphonie, den Desktop-Host oder irgendeine Hardware. Der Kern allokiert nicht; die 976 Byte sind die Größe der `MonoVoice`-Struktur.

## Hörprobe

Dateien (Float32, mono, mit `afinfo` geprüft): `target/audio/{soft_tonal,plucked,metallic}_{48000,96000}hz.wav`. Spitzenwerte: soft_tonal 0,459 / 0,526, plucked 0,520 / 0,537, metallic 0,263 / 0,378 (48 / 96 kHz); alle unter dem Limiter-Knick von 0,8.

Der Nutzer hört in Ruhe und beantwortet je Klang:

| Klang | Stimmung wirkt richtig? | Material (Charakter) | Helligkeit | Decay/Release | Knackser, Zischen, Brummen? | Musikalisch brauchbar? |
|---|---|---|---|---|---|---|
| soft_tonal | – | – | – | – | – | brauchbar (Gesamturteil) |
| plucked | – | – | – | – | – | brauchbar (Gesamturteil) |
| metallic | – | – | – | – | – | brauchbar (Gesamturteil) |

Gesamturteil des Nutzers (2. Oktober 2026, nach den Korrekturen des Schlussreviews gerenderte Dateien): **„Alle drei brauchbar“** (Stimmung wirkt richtig, keine Knackser, kein Zischen oder Brummen, Charakter passt zu weich, gezupft und metallisch). Die Spalten der Tabelle oben wurden nicht einzeln beantwortet und bleiben deshalb leer; es gibt keinen Freitext.

## Folgerungen

Der Resonator bleibt für Etappe 3 unverändert. Maschinell belegt ist außerdem, dass sich die drei Klänge in der Helligkeit klar unterscheiden (`presets.rs::the_three_sounds_differ_clearly_in_brightness`). Die Einzelurteile zu Material, Helligkeit und Decay liegen nicht vor; feinere Parameterbereiche werden bei Bedarf in späteren Hörtests festgelegt. Keine Aussage zu Einzigartigkeit oder Marktneuheit.

## Schlussreview und Korrekturen (2. Oktober 2026)

Der Review des gesamten Branches (Opus 5.5; Fable 5.1 war wegen erschöpften Guthabens nicht verfügbar) fand keine kritischen, aber drei wichtige Fehler. Alle wurden test-first behoben, die Presets danach neu gerendert und die Messwerte oben neu erhoben.

1. **Panic bei ungültiger Samplerate** (≤ 2,2 Hz, NaN, ∞): `f32::clamp` mit min > max im Audiopfad. Jetzt bereinigen `MonoVoice`, `Resonator`, `Exciter` und `Mode` die Rate (`params::sanitize_sample_rate`, unter 1000 Hz und bei NaN/∞ gilt 48 000 Hz); das CLI lehnt Raten außerhalb 8000–384 000 Hz mit Fehlermeldung ab. Tests: `robustness.rs::invalid_sample_rates_never_panic_and_stay_finite`, `render/tests/cli.rs`.
2. **Parameter glitten in die erste Note**, wenn sie bei Stille gesetzt wurden (Glätter laufen nur bei aktiver Stimme; bis ca. 100 ms Tonhöhen- und Klangglitch, auch bei der ersten Note jeder Hörprobe-WAV). `note_on` aus der Stille rastet die Glätter jetzt ein. Tests: `voice.rs::first_note_after_set_params_in_silence_starts_at_the_final_values`, `parameters_changed_while_silent_do_not_glide_into_the_next_note`. **Die WAV-Dateien der Hörprobe wurden dadurch neu gerendert; frühere Dateien nicht mehr verwenden.**
3. **`Engine::reset()` stellte den Zufall nicht zurück** (Rauschen setzte fort statt neu zu beginnen). `reset()` setzt jetzt Zufallsstrom, Glätter und Control-Zähler zurück. Test: `voice.rs::reset_restores_a_fresh_engine_bit_exactly`.

Beim Beheben von 2 trat ein weiterer, vom Review nicht gemeldeter Fehler zutage, den der Glitch bisher verdeckt hatte: **Hohe Moden klangen viel zu lange nach.** Die Dämpfungsformel `k = ln1000/(π·f·T60)` gilt nur für kleine `g = tan(π·f/fs)`; beim TPT-Filter ist die Dämpfung pro Sample `g·k/(1+g²)`. Bei 12 kHz (fs = 48 kHz) fiel der Ton in 0,4 s um 15 statt 24 dB, bei 0,44·fs etwa 8-mal zu langsam. Jetzt gilt exakt `k = (1+g²)/g · tanh(ln1000/(T60·fs))`. Test: `mode.rs::decay_time_is_accurate_up_to_the_frequency_limit` (7 Frequenz/Samplerate-Paare, ±3 dB). Der metallische Klang ist dadurch merklich leiser und kürzer in den Höhen (Spitze 0,40 → 0,26 bei 48 kHz).

Als „Minor“ zurückgestellt (Ledger): harter Reset von Moden, die beim Hochstimmen 0,45·fs überschreiten (bei 8 kHz hörbar, ungetestet); CLI nimmt `--seed 0` nicht an; Dokumentation, dass ein Mono-Neuanschlag die klingende Note sofort umstimmt; Rauschnormierung folgt `decay_s` statt der Release-Zeit (relevant erst mit Sustain in Etappe 5).
