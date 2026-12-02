# Klangbewertung Etappe 3 — Granulare Sampleanregung

Stand: 3. Oktober 2026. Rechner: MacBookPro17,1 (Apple M1, 8 GB RAM), macOS 14.7. Build: Release, `rustc 1.99.0`, Branch `etappe-3-grains`.

## Abnahmekriterien (PLAN.md, Etappe 3) und Belege

| Kriterium | Beleg | Status |
|---|---|---|
| WAV-Import mit Größengrenze, Fehler statt Absturz | `crates/sample/tests/wav.rs` (15), `load.rs` (6); Gegenproben 24-Bit-Vorzeichen, Paddingbyte | bestanden, 3. Oktober 2026 |
| Mono-Aufbereitung und Sampleratenkonvertierung festgelegt | `mono.rs` (5), `resample.rs` (6); design.md 15.1 (Mittelwert, gefenstertes Sinc beim Laden) | bestanden, 3. Oktober 2026 |
| Grain-Pool mit Fenster, Position, Dauer, Dichte, Rate | `crates/dsp-core/tests/grain.rs` (15 Tests) | bestanden, 3. Oktober 2026 |
| Leere/ungültige Dateien, sehr kurze Samples, Dateigrenzen, Samplewechsel bei laufender Stimme | `tiny_samples_never_panic_and_stay_finite`, `a_grain_is_shortened_at_the_end_of_the_sample_and_fades_out_without_a_jump`, `a_new_sample_generation_fades_old_grains_out_without_a_jump`, `replacing_the_sample_during_a_note_creates_no_audible_jump`, `crates/sample/tests/wav.rs` | bestanden, 3. Oktober 2026 |
| Samplepitch gegenüber MIDI-Note ausdrücklich definiert (Key Follow, keine Pitcherkennung) | `key_follow_blends_between_a_fixed_rate_and_the_note` (Tonprüfung `assert_tone_at`) | bestanden, 3. Oktober 2026 |
| Keine unbeabsichtigten Klicks an Samplegrenzen | Fenster endet bei 0, Differenzmessungen in den Tests oben; Hörprobe | bestanden, 3. Oktober 2026 (Messung und Hörprobe) |
| Keine unsicheren Speicherzugriffe | `#![forbid(unsafe_code)]`, geklammerte Indizes, `a_shorter_sample_with_the_same_generation_never_panics`, Robustheitsmatrix (9 Tests) | bestanden, 3. Oktober 2026 |
| Dateiarbeit außerhalb der Audioberechnung | Crate-Trennung; `cargo tree -p ergr-dsp-core --edges normal` zeigt ausschließlich `libm v0.2.16` | bestanden, 3. Oktober 2026 |
| Testoberfläche | `ergr-render grains` mit Szenendatei, `scenes/*.txt` (Test `the_example_scenes_parse_render_and_sit_below_the_limiter_knee`) | bestanden, 3. Oktober 2026 |
| Samplefragmente regen den Resonator hörbar sinnvoll an | Hörprobe, Urteil des Nutzers: „Alle drei brauchbar“ | bestanden, 3. Oktober 2026 |

Testlauf: 157 Tests in 30 Testbinaries, keine Warnung (`cargo test --workspace`), Stand nach dem Schlussreview (5 Tests kamen nach dem Review dazu, siehe design.md 15.9, Punkt 8). Alle Gegenproben (Mutationen) aus dem Plan (19) schlugen wie dokumentiert an.

## Messwerte (nur dieser Rechner, kein Hardwarebezug)

Ungünstigster Fall: Material 1, Brightness 1, Decay 10 s, 32 Moden, Rauschanregung, alle 0,25 s neu angeschlagen, 20 s Audio; mit Grains zusätzlich 16 gleichzeitige Grains (Dichte 100/s, 500 ms). Drei Läufe je Variante bei Block 64, 48 kHz lagen innerhalb von 0,5 % (Hintergrundlast: Load Average 4).

| Samplerate | Block | Grains | Rechenzeit | Echtzeitfaktor | ns/Sample | Stimme im Speicher |
|---|---|---|---|---|---|---|
| 48 000 Hz | 64 | aus | 0,389 s | 51,4× | 405 | 2760 Byte |
| 44 100 Hz | 64 | 16 | 0,456 s | 43,8× | 517 | 2760 Byte |
| 48 000 Hz | 32 | 16 | 0,501 s | 40,0× | 521 | 2760 Byte |
| 48 000 Hz | 64 | 16 | 0,499 s | 40,1× | 520 | 2760 Byte |
| 48 000 Hz | 512 | 16 | 0,501 s | 39,9× | 522 | 2760 Byte |
| 96 000 Hz | 64 | 16 | 1,007 s | 19,9× | 524 | 2760 Byte |

Mit 16 gleichzeitigen Grains steigen die Kosten gegenüber Etappe 2 um etwa 28 % (405 → 520 ns pro Sample). Die Stimme belegt 2760 Byte (Etappe 2: 976 Byte; davon 1028 Byte Fenstertabelle). Der Kern allokiert nicht. Gilt nur für diesen Rechner und Build; keine Aussage über Hardware oder Polyphonie.

## Hörprobe

Dateien: `target/audio-grains/{noise_cloud,click_pulse,sine_drone}.wav` (Spitzen 0,498 / 0,079 / 0,134, 48 kHz). Optional ein eigenes Sample über `sample = <Pfad>.wav` in einer Kopie einer Szene.

| Klang | Körnung hörbar sinnvoll? | Tonhöhe vom Resonator (Key Follow 0) bzw. vom Sample (Key Follow 1) wie erwartet? | Knackser, Zischen, Brummen? | Pegel passend? | Musikalisch brauchbar? |
|---|---|---|---|---|---|
| noise_cloud | – | – | – | – | brauchbar (Gesamturteil) |
| click_pulse | – | – | – | – | brauchbar (Gesamturteil) |
| sine_drone | – | – | – | – | brauchbar (Gesamturteil) |

Gesamturteil des Nutzers (3. Oktober 2026): **„Alle drei brauchbar“**. Die Spalten der Tabelle wurden nicht einzeln beantwortet und bleiben deshalb leer; es gibt keinen Freitext.

## Entscheidung nach der Hörprobe (3. Oktober 2026)

Die Pegelnormierung der Grains gilt für rauschartiges Material. Dünnes, stoßhaftes Material (`click_pulse`, Spitze 0,079 bei voller Aussteuerung) klingt leise, ein Ton genau auf einer Mode (`sine_drone` ohne Verstimmung, Spitze 0,99) um ein Vielfaches lauter. **Entscheidung des Nutzers: dokumentiert lassen.** Eine sample-abhängige Lautheitsnormierung ist nicht Teil des nächsten Schritts; der Pegel wird pro Klang über `level` und `grain.level` eingestellt.

## Folgerungen

Etappe 3 ist abgenommen. Keine Aussage zu Einzigartigkeit oder Marktneuheit.
