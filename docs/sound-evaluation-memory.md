# Klangbewertung Etappe 4 — Klanggedächtnis

Stand: 3. Oktober 2026. Rechner: MacBookPro17,1 (Apple M1, 8 GB RAM), macOS 14.7. Build: Release, `rustc 1.99.0`. Entwurf: `docs/design.md`, Abschnitt 17.

**Das Hörurteil steht aus.** Dieses Dokument enthält die technischen Belege und die Hörliste; die Spalte „Urteil“ füllt der Nutzer. Entscheidung E5 (Produktidentität) fällt erst danach.

## Abnahmekriterien (PLAN.md, Etappe 4) und Belege

| Kriterium | Beleg | Status |
|---|---|---|
| A/B mit und ohne Rückführung gerendert | `scenes/memory_*_off.txt` und `*_on.txt` (Impuls, Rauschen, Klick), `memory_order0/1.txt` | bereit, Hörprobe offen |
| Memory pro Stimme; Verhalten beim Stimmenwechsel | Ring in `MonoVoice`; das Gedächtnis überlebt Noten und Pausen (`the_memory_survives_a_pause_and_feeds_the_next_note`); gemeinsames Gedächtnis entfällt (monophon) | bestanden (Tests), Hörprobe offen |
| „Order“ konkret definiert | Rate in Halbtönen aus gemerkter Aufnahmenote (`order_retunes_the_replay_to_the_played_note_in_semitones`, `the_note_recorded_where_the_grain_starts_decides_the_retuning`) | bestanden (Tests), Hörprobe offen |
| Pegelabhängige Begrenzung, DC, stabile Rückführung bei langem Halten | `memory_stability.rs` (6 Tests), `memory.rs` (Pegelfolger, Ringdeckel, DC); Messung in design.md 17.4 | bestanden, 3. Oktober 2026 |
| Freeze, Reset, Clear | `freeze_stops_the_recording_*`, `reset_empties_the_memory_*`, `clear_memory_*`; Plugin: `the_clear_flag_*` | bestanden (Tests); Transportstart in Live offen (Matrix 20) |
| Drei Samples vergleichen (perkussiv, Stimme, Geräusch) | Synthetisch: Impuls/Klick (perkussiv), Rauschen; „Stimme“ nur mit eigener WAV-Datei des Nutzers (keine fremden Aufnahmen ohne geklärte Rechte) | teilweise: Stimme offen |
| Hörbefunde dokumentieren, mit Nutzer entscheiden (E5) | Tabelle unten | offen |

Gegenproben: Alle Mutationen aus dem Plan schlagen an (siehe Plan, jeweils am Ende der Tasks).

## Hörliste

Rendern: `cargo run --release -p ergr-render -- grains scenes/<name>.txt <name>.wav` (Float32-WAV, 48 kHz). Je Paar zuerst „off“, dann „on“ hören.

| Szene (A → B) | Worauf achten | Urteil |
|---|---|---|
| `memory_impulse_off` → `memory_impulse_on` | Ohne Gedächtnis verklingt jeder Impuls. Mit: Trägt sich eine Textur bis zum Loslassen? Wirkt sie musikalisch oder wie Rückkopplung? | offen |
| `memory_noise_off` → `memory_noise_on` | Rauschgrains plus Gedächtnis: Wird der Klang dichter, körniger, instabil? | offen |
| `memory_click_off` → `memory_click_on` | Metallisches Klingen mit Gedächtnis: Nachhall aus sich selbst? Übersteuern? | offen |
| `memory_order0` → `memory_order1` | Tonsprünge 48 → 60 → 53: Folgt die Textur bei Order 1 der gespielten Note? | offen |
| eigene WAV (Stimme) | Szenendatei kopieren, `sample = <Pfad>` setzen | offen |

Im Plugin (Live-Matrix 13 bis 24 in `docs/validation.md`): Memory, Order, Freeze, Gedächtnis leeren.

## Messwerte (nur dieser Rechner, kein Hardwarebezug)

Ungünstigster Fall wie in `sound-evaluation-grains.md`; Release-Build, 48 kHz, Block 64, 20 s Audio, drei Läufe je Variante in derselben Sitzung (Load Average 12 beim Messen, deshalb nur untereinander vergleichbar).

| Variante | ns/Sample | Echtzeitfaktor | Ausgangsspitze | Stimme im Speicher | Heap |
|---|---|---|---|---|---|
| ohne Grains, ohne Gedächtnis | 278 bis 285 | 73 bis 75× | 0,638 | 4608 Byte | 480 000 Byte |
| 16 Grains | 369 bis 394 | 53 bis 57× | 0,740 | 4608 Byte | 480 000 Byte |
| 16 Grains und Gedächtnis (Memory 1) | 458 bis 495 | 42 bis 46× | 0,819 | 4608 Byte | 480 000 Byte |
| 44,1 kHz, 16 Grains und Gedächtnis | 454 | 49,9× | 0,789 | 4608 Byte | 441 000 Byte |
| Block 32, 16 Grains und Gedächtnis | 459 | 45,4× | 0,819 | 4608 Byte | 480 000 Byte |

Das Gedächtnis kostet rund 80 bis 100 ns/Sample (+21 bis +25 %). Der Ring (2 s) liegt auf dem Heap und wird einmal beim Anlegen reserviert.

## Kalibrierung der Rückführung (3. Oktober 2026)

Siehe design.md 17.4 und 17.10. Kurz: kritische Verstärkung der Selbsterregung (ohne Begrenzungen, Rate 0): Basis 0,22; Decay 0,05 s: 0,36; Decay 10 s: 0,36; Material 1: 0,18; Größe 10 ms: 0,48; Größe 300 ms: 0,17; Position 1: 0,09; Rate −12/7/24: 9,5/14/24. Endwerte: `MEMORY_GAIN = 0,6`, `RING_CEILING = 0,6`, `LEVELER_THRESHOLD = 0,18`.
