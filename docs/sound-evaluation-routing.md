# Messprotokoll Etappe 5a: Routing-Kern

Stand: 5. November 2026. Rechner: MacBookPro17,1 (Apple M1, 8 GB RAM), macOS 14.7. Build: Release, `rustc 1.99.0`. Entwurf: `docs/design.md`, Abschnitt 18; Plan: `docs/superpowers/plans/2026-11-04-etappe-5a-routing.md`. Alle Zahlen gelten nur für diesen Rechner und diesen Build.

**Das Hörurteil steht aus.** Dieses Dokument enthält die technischen Belege; die Hörprobe und die Live-Matrix 25 bis 33 (`docs/validation.md`) macht der Nutzer.

## Tests

| Stand | Tests grün |
|---|---|
| `main` vor Etappe 5a | 264 |
| Zweig `etappe-5a-routing` | 294 (+5 Matrix, +2 Parameter, +5 Oszillator, +12 Routing, +3 Szenen, +3 Plugin) |

Der Standardpatch ist **bitgleich** zu `main`: Alle früheren Tests laufen unverändert grün, darunter der Referenz-Hash in `crates/dsp-core/tests/grains.rs` (`0xa9aa_6005_479d_822b`). Der Renderer-Bench meldet dieselbe Spitze 0,818 wie vorher.

## Kosten (`ergr-render bench --grains --memory`, 16 Grains und Gedächtnis, 48 kHz, Block 64)

| Lauf | vorher (`main`) | nach Umbau | Endstand |
|---|---|---|---|
| 1 | 431 ns/Sample | 445 | 456 |
| 2 | 452 | 443 | 456 |
| 3 | 435 | 440 | 448 |
| Mittel | 439 | 443 (+1 %) | 453 (+3 %) |

Die Spalte „nach Umbau“ liegt vor der Normierung der Eigenrückführung, der Endstand danach (`Resonator::peak_resonance` wird mit jeder Neuberechnung der Moden gebildet). Last beim Messen: Load Average 7,8 vor dem Umbau, 5,5 beim Endstand; die Unterschiede liegen im Rauschen der Messung. Die Grenze aus dem Plan (höchstens +10 %) ist eingehalten. Stimme im Speicher: 4752 Byte (vorher 4608); der Gedächtnisring ist unverändert 480 000 Byte.

## Oszillator

| Messung | Ergebnis |
|---|---|
| Grundfrequenz aller vier Wellen bei A4 | innerhalb 1 Cent |
| Säge, erste Aliasspitze über Nyquist, Abstand zur naiven Säge | 1 kHz: **23,5 dB** (PolyBLEP −47,2 dB, naiv −23,7 dB gegen die Grundwelle); 3951 Hz: **10,6 dB**; 440 Hz: **8,0 dB** |
| Fehler gegen eine bandbegrenzte Säge (RMS) | 440 Hz: 0,026 gegen 0,061 naiv; 1 kHz: 0,047 gegen 0,152; 3951 Hz: 0,081 gegen 0,176 |

Zweipunkt-PolyBLEP dämpft die Spitze direkt unter Nyquist nur mäßig; der Test fordert 12 dB bei 1 kHz. Der Dreieck ist naiv. Beides ist im Code als `shortcut:` vermerkt und wird in 5b im Spektrum sichtbar.

## Eigenrückführung des Resonators (RES → RES)

Der Erstentwurf (feste Verstärkung 0,5) war falsch:

| Beobachtung | Wert |
|---|---|
| Ausgang mit fester Verstärkung 0,5, Impuls, Decay 1 s, Release 0,4 s | RMS 0,997 (Sättigung) dauerhaft |
| nach Note-off, auch mit Release 0,05 s | klingt weiter, Stimme schläft nie ein (hängende Note) |
| Ursache | Ein Modalresonator verstärkt bei Resonanz um etwa Gewicht · T60 · fs / (2 ln 1000), bei Sekunden Abklingzeit um Tausende. Die Rückführung lag Größenordnungen über der Schwelle zur Selbsterregung. |

Jetzt gilt die Verstärkung `amount · 2 ln 1000 / (peak · fs)` mit `peak` = größte Resonanzstärke Gewicht · T60 aller Moden:

| Messung | Ergebnis |
|---|---|
| Verhältnis der Abklingzeiten mit gegen ohne Rückführung bei `amount` 0,5 | 2,00 (Material 0, Helligkeit 0 und 0,5), 1,89 (Helligkeit 1), Erwartung 2 |
| Kombinationen aus Material (0, 0,3, 0,6, 1), Helligkeit (0, 0,5, 1), Decay (0,1, 1, 4 s) und Note (24, 60, 100) | **108**, davon mit hängender Note: **0**; größte Spitze 0,40 (gleich dem Pegel) |
| Ein erster Versuch mit einem geratenen Faktor 4,4 (kalibriert bei Helligkeit 0,5) | hing bei allen 36 Kombinationen mit Helligkeit 0; deshalb die Normierung über `peak_resonance` statt eines Faktors |

## Oszillator durch den Resonator

Der Resonator verstärkt einen Dauerton, der auf seine Moden fällt, um Größenordnungen (siehe oben). Gemessen, Sinus, Decay 2 s, Note 69, `level` 0,5, nach 0,75 s: in der Stimmung RMS 0,998 (am Limiter), 5,5 Halbtöne daneben 0,453; direkt auf den Ausgang 0,106 (bei Oszillatorpegel 0,3). Die Szene `osc_into_res` braucht deshalb `osc.level = 0.002`. **Folge für das Fenster:** Der Standardwert `osc_level` 0,5 sättigt, sobald der Oszillator in den Resonator geroutet wird, und der nutzbare Bereich liegt im ersten Hundertstel des linearen Reglers. Das ist offen und gehört in das Hörurteil (Kandidaten: gekrümmter Regler, Normierung der Quelle wie bei Rauschen und Grains).

## Szenen (`ergr-render grains scenes/<name>.txt <aus.wav>`)

| Szene | Inhalt | Spitze | RMS |
|---|---|---|---|
| `osc_dry` | Säge direkt auf den Ausgang, ohne Resonator | 0,269 | 0,115 |
| `osc_into_res` | Säge durch den Resonator, Oszillatorpegel 0,002 | 0,624 | 0,269 |
| `res_self` | Impuls, RES → RES, Ausklingzeit etwa verdoppelt | 0,335 | 0,013 |

## Plugin

| Prüfung | Ergebnis |
|---|---|
| Parameter | 29 (21 bisher, +5 Modul-Schalter, +3 Oszillator), Matrix als persistiertes `patch` (nicht automatisierbar) |
| `pluginval` 1.0.4, Release, Stufe 5, mit Editor-Tests | SUCCESS |
| `pluginval` 1.0.4, Release, Stufe 10, mit Editor-Tests | SUCCESS |
| `pluginval` 1.0.4, Debug (`assert_process_allocs`), Stufe 10 | SUCCESS, 0 Zeilen mit `alloc`, `abort` oder `panic` |
| Bundle | arm64, Signatur gültig, `GetPluginFactory` vorhanden |
| Nicht geprüft | das Fenster selbst im Betrieb (Layout, Ausgrauen, Matrix-Klicks), Windows, Linux, Rosetta, Live |

# Etappe 5a.1: Pegel des Oszillators und Werkspresets

Stand: 6. November 2026, gleicher Rechner und Build. Entwurf: `docs/design.md`, Abschnitt 19; Plan: `docs/superpowers/plans/2026-11-06-etappe-5a1-pegel-und-presets.md`. **Das Hörurteil steht aus** (Live-Matrix 34 bis 38 in `docs/validation.md`).

## Tests

303 grün (300 nach der Umsetzung plus die 3 Etappe-2-Tests, die ich versehentlich überschrieben und wiederhergestellt habe, siehe 19.6). Der Standardweg ist weiter bitgleich zu `main` (Hash in `tests/grains.rs` unverändert).

## Normierte Einspeisung Oszillator → Resonator

Gemessen mit einem Sinus, Osc Level 0,5, im Fenster 0,75 bis 1,5 s nach dem Anschlag; Verhältnis des RMS durch den Resonator zum RMS direkt auf den Ausgang:

| Decay | Note 45 | Note 69 | Note 93 |
|---|---|---|---|
| 0,2 s | 1,002 | 1,001 | 1,001 |
| 2 s | 0,974 | 0,973 | 0,974 |
| 8 s | 0,618 | 0,618 | 0,618 |

Vorher (ohne Normierung) lag das Verhältnis schon bei Decay 0,2 s und Note 45 bei 5,6, bei längerem Decay in den Hundertern (der Limiter sättigte). Bei Decay 8 s ist der Resonator nach 0,75 s noch nicht eingeschwungen (Zeitkonstante 1,2 s), deshalb 0,62. Der Pegel hängt damit nicht mehr von der Tonhöhe ab und nur noch über das Einschwingen vom Decay.

## Werkspresets (feste Tonfolge C3, G3, Es3, C3, je 1,8 s, Anschlagstärke 0,9, 5 s Nachlauf)

| Preset | Spitze | Anmerkung |
|---|---|---|
| `pluck` | 0,529 | |
| `memory_drone` | 0,503 | |
| `grain_cloud` | 0,498 | Rauschgrains |
| `init` | 0,419 | Standardweg, alle Standardwerte |
| `self_ring` | 0,335 | Eigenrückführung |
| `osc_bowed` | 0,286 | Säge durch den Resonator, Osc Level 1 (Einheitsverstärkung); mit 0,5 waren es 0,143 |
| `osc_dry` | 0,269 | |
| `bell` | 0,249 | |

Alle acht bleiben unter dem Limiter-Knie (0,8) und lassen die Stimme nach der letzten Note einschlafen. Das prüft `crates/render/tests/factory_presets.rs` bei jedem Lauf und wäre bei einem zu lauten neuen Klang rot.

## Kosten (`ergr-render bench --grains --memory`, drei Läufe, nur dieser Rechner)

| Stand | ns/Sample |
|---|---|
| `main` vor 5a | 431, 452, 435 (Mittel 439) |
| Ende 5a | 456, 456, 448 (Mittel 453) |
| 5a.1 mit Kopie der Quellenwerte | 478, 474, 468 (Mittel 473) |
| 5a.1 ohne Kopie (Endstand) | 457, 492, 458 (Median 458; 492 ist ein Ausreißer bei Load Average 5,3) |

Stimme im Speicher 4760 Byte (vorher 4752). Die Grenze aus dem Plan zu 5a (höchstens +10 % gegenüber `main`) ist eingehalten (+4 % im Median).

## Plugin

| Prüfung | Ergebnis |
|---|---|
| `pluginval` 1.0.4, Release, Stufe 5 und 10, mit Editor-Tests | SUCCESS, SUCCESS (auch nach der letzten DSP-Änderung) |
| `pluginval` 1.0.4, Debug (`assert_process_allocs`), Stufe 10 | SUCCESS, 0 Zeilen mit `alloc`, `abort` oder `panic` |
| Bundle | arm64, Signatur gültig, 5,7 MB (unverändert; `ergr-render` als Abhängigkeit des Plugins kostet nichts Messbares) |
| Nicht geprüft | das Fenster im Betrieb (Auswahlbox, Presetwechsel), Live |

# Etappe 5a.2: Preset speichern

Stand: 6. November 2026, gleicher Rechner und Build. Entwurf: `docs/design.md`, Abschnitt 20; Plan: `docs/superpowers/plans/2026-11-06-etappe-5a2-preset-speichern.md`. **Die Live-Prüfung steht aus** (Live-Matrix 39 bis 44 in `docs/validation.md`). Der Klang ändert sich nicht; die Etappe betrifft nur das Fenster und Dateien.

| Prüfung | Ergebnis |
|---|---|
| Tests | 313 grün (303 vorher, +3 `format_sound`, +7 eigene Presets); Summe gegen die Erwartung abgeglichen |
| Rundlauf `parse_sound(format_sound(s)) == s` | alle acht Werkspresets und Extremwerte, bitgleich |
| `pluginval` 1.0.4, Release, Stufe 5 und 10, mit Editor-Tests | SUCCESS, SUCCESS |
| `pluginval` 1.0.4, Debug (`assert_process_allocs`), Stufe 10 | SUCCESS, 0 Zeilen mit `alloc`, `abort` oder `panic` |
| Bundle | arm64, Signatur gültig, 5,8 MB (vorher 5,7 MB) |
| Nicht geprüft | das Fenster im Betrieb, Tippen im Namensfeld in Live, Zugriff auf Dokumente unter macOS |

