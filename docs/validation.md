# Prüfprotokoll Plugin-Update 1 — Eurorack Grain Resonator

Stand: 3. Oktober 2026. Rechner: MacBookPro17,1 (Apple M1, 8 GB), macOS 14.7. Build: Release, `rustc 1.99.0`, Branch `plugin-update-1`, Bundle `target/bundled/Eurorack Grain Resonator.vst3` (arm64, ad-hoc signiert).

## Automatische Prüfung (Task 7)

| Prüfung | Ergebnis |
|---|---|
| `cargo test --workspace` | 202 Tests bestanden (38 Ergebniszeilen von `cargo test`, inklusive Doctests), keine Warnung |
| Bundle: Architektur, Signatur, Einsprungpunkt | arm64 / valid on disk / GetPluginFactory vorhanden |
| `pluginval` 1.0.4, Stufe 5 und 10, Release-Bundle, inkl. Editor-Tests | SUCCESS / SUCCESS (jeweils mit den Editor-Tests `Editor`, `Open editor whilst processing`, `Editor Automation`) |
| `pluginval` Stufe 10, Debug-Bundle (`assert_process_allocs` aktiv) | SUCCESS, keine Zeile mit `alloc`, `abort` oder `panic` im Log |
| Lizenzbaum (`cargo metadata`) | 150 Pakete, kein GPL/LGPL/AGPL/MPL; auffällig: `epaint_default_fonts` (OFL/Ubuntu), `self_cell` (Apache-2.0 gewählt) |

Nicht geprüft: Windows, Linux, Reason, Rosetta (arm64-only), Steinbergs `vst3 validator`, Last mit Notenereignissen und Samplewechsel im Host (siehe Live-Matrix).

## Installation für den Test in Ableton Live 11.3.43 (nativ, ohne Rosetta)

1. Live beenden. Den Sinus-Spike entfernen: `rm -rf ~/Library/Audio/Plug-Ins/VST3/"ERGR Spike Nice.vst3"`.
2. Das neue Bundle als **Ordner** kopieren: `cp -R "target/bundled/Eurorack Grain Resonator.vst3" ~/Library/Audio/Plug-Ins/VST3/`.
3. Optional Samples ablegen: `~/Documents/Eurorack Grain Resonator/Samples/` (die Schaltfläche „Ordner öffnen“ legt ihn an).
4. Live nativ starten (Rosetta-Haken in „Informationen“ der App aus), Plugin-Ordner neu scannen.

## Live-Matrix (vom Nutzer auszufüllen)

| # | Prüfung | Ergebnis |
|---|---|---|
| 1 | Plugin erscheint nach dem Scan als Instrument „Eurorack Grain Resonator“ | offen |
| 2 | Auf MIDI-Spur laden, Noten spielen: Resonator klingt (Grain Level 0), Tonhöhe folgt der Note | offen |
| 3 | Grain Level hochziehen, Quelle `Synthese: noise`, `click`, `sine` wählen: Klang ändert sich hörbar | offen |
| 4 | Eigene WAV-Datei in den Samples-Ordner legen, „Neu einlesen“, auswählen, Klang ändert sich | offen |
| 5 | Sample wählen, während eine Note klingt: kein Knacken, kein Absturz | offen |
| 6 | Alle 18 Regler per Automation fahren (mindestens Material, Decay, Tune, Grain Position, Grain Density) | offen |
| 7 | Projekt speichern, Live schließen, öffnen: Reglerstände und Sample-Auswahl sind wiederhergestellt, Klang gleich | offen |
| 8 | Sample-Datei umbenennen, Projekt öffnen: Statuszeile nennt den Fehler, Grains stumm, kein anderer Klang, kein Absturz. Datei zurücklegen, im Fenster denselben Eintrag erneut wählen: Statuszeile „Geladen“, Grains klingen | offen |
| 9 | Fenster mehrfach öffnen und schließen, auch während Noten klingen | offen |
| 10 | Samplerate wechseln (44,1/48/96 kHz): Klang bleibt, Sample wird neu geladen | offen |
| 11 | Plugin duplizieren, löschen, Rückgängig | offen |
| 12 | Gesamteindruck, Auffälligkeiten (Aussetzer, Verzerrung, CPU-Last) | offen |

Auffälligkeiten des Nutzers (wörtlich übernehmen): offen.

## Rückmeldung des Nutzers, erste Live-Minuten (3. Oktober 2026)

Wörtlich: „wow - es reagiert schnell und akkurat - zumindest auf die ersten eindrucks-minuten. wir müssen jedoch tatsächlich die grain-samples in den vorgegebenen ordner einfügen, sonst streikt das plugin. wenn im hintergrund ram/cpu belastung passiert, verändern sich die parameter. ich habe momentan alle parameter automatiert. das ist noch schnell, du kannst auslastung akut prüfen. geiler synth bis jetzt.“

Die zwölf Punkte der Matrix sind damit noch nicht einzeln beantwortet; sie bleiben `offen`, bis der Nutzer sie meldet.

Befunde, noch nicht behoben und noch nicht ursächlich geklärt:

1. **Ohne Samples im Ordner „streikt“ das Plugin.** Unklar, was genau passiert (Standardauswahl `synth:noise` lädt laut Code ohne Datei). Der Ordner `~/Documents/Eurorack Grain Resonator/Samples/` existiert und war zum Messzeitpunkt leer. Offene Fragen an den Nutzer: Was ist zu sehen oder zu hören (Statuszeile, Stille, Absturz)? Welche Auswahl war aktiv?
2. **Parameter ändern sich bei RAM-/CPU-Last im Hintergrund, mit allen 18 Parametern automatisiert.** Ursache offen. Der Kern ist von der Blockgröße unabhängig (Test `the_output_does_not_depend_on_the_host_block_size`), das Plugin ändert Parameter nie von selbst; der Verdacht liegt damit zuerst bei der Automation im Host (Live-Automationsspuren, Aufnahme-/Overdub-Modus, Automation-Arm) und muss mit einem Gegenversuch ohne Automation eingegrenzt werden.

Messung zum Zeitpunkt der Rückmeldung (nur dieser Rechner, Momentaufnahme):

| Größe | Wert |
|---|---|
| Live-Prozess | 52,3 % CPU eines Kerns, 268 MB RSS |
| Gesamtsystem | 25 % user, 33 % sys, 42 % idle; Load Average 4,26 / 3,82 / 3,67 |
| Arbeitsspeicher | 7440 MB belegt, davon 3244 MB komprimiert, 194 MB frei (8-GB-Rechner: starker Speicherdruck) |
| DSP-Kern (`ergr-render bench --grains`, Release) | 401 ns/Sample, 16 Grains, 52,0-fach Echtzeit bei 48 kHz, Block 64 (Benchmark ohne Host, nur Kern) |

Der Kern kostet rund 2 % eines Kerns je Stimme; die Auslastung kommt nicht aus dem Kern. Der Rechner steht unter deutlichem Speicherdruck (viel komprimierter Speicher).

## Entscheidung des Nutzers, 3. Oktober 2026

Der Nutzer wollte erst einen frei wählbaren Sample-Ordner im Fenster (der Button „Ordner öffnen“ öffnet nur den festen Ordner `~/Documents/Eurorack Grain Resonator/Samples/`). Wörtlich: „egal eigentlich - ich kann auch zu documents/eurorack.../samples kopieren, was ich da haben will.. lassen wir es... lieber weiter mit dem gedächtnis-feature“. Der Wunsch entfällt; der Entwurf dazu (Feld `sample_folder`, Ordnerdialog über `osascript`) wurde nicht umgesetzt. Der erste Befund („ohne Samples im Ordner streikt das Plugin“) war damit ein Missverständnis; der zweite Befund (Parameter ändern sich unter Last) bleibt offen.

## Etappe 4: Prüfung des Klanggedächtnisses im Plugin

Automatisch (Stand der Umsetzung, Release-Build, `rustc 1.99.0`): Tests siehe `docs/sound-evaluation-memory.md`; `pluginval` 1.0.4 Stufe 5 und 10 (Release, je mit den drei Editor-Tests) und Stufe 10 (Debug, `assert_process_allocs` aktiv, keine Zeile mit `alloc`, `abort` oder `panic`) bestanden; Bundle arm64, signiert, `GetPluginFactory` vorhanden; Abhängigkeiten unverändert (150 Pakete, `epaint_default_fonts` und `self_cell` auffällig wie bisher).

### Live-Matrix Etappe 4 (vom Nutzer auszufüllen)

| # | Prüfung | Ergebnis |
|---|---|---|
| 13 | Das Fenster zeigt die Gruppe „Memory“ (Memory, Order, Freeze, Gedächtnis leeren); alte Projekte öffnen mit Memory 0 | offen |
| 14 | Memory 0, eine Note anschlagen, Memory langsam aufdrehen: der Nachklang wird länger, danach trägt sich die Textur | offen |
| 15 | Memory auf 1, Note lange halten: kein Übersteuern, kein Aufschaukeln über Notenlautstärke, nach dem Loslassen endet der Klang | offen |
| 16 | Order 0 gegen Order 1 bei Tonsprüngen: Order 1 stimmt die Textur auf die neue Note um | offen |
| 17 | Freeze an: die Textur bleibt, wird nicht mehr überschrieben; Freeze aus: es nimmt wieder auf | offen |
| 18 | „Gedächtnis leeren“ während die Textur klingt: Rückführung endet, Resonator klingt weiter, kein Knacken | offen |
| 19 | Neue Note nach einer Pause: Reste der vorigen Note kommen zurück (Gedächtnis bleibt über Noten) | offen |
| 20 | Transport stoppen und starten: Wird das Gedächtnis geleert? (Live ruft `reset()` eventuell nicht auf; beobachten und eintragen) | offen |
| 21 | Memory und Order automatisieren, Projekt speichern und öffnen: Regler stimmen, Gedächtnis ist leer | offen |
| 22 | Samplerate wechseln (44,1/48/96 kHz): Gedächtnis arbeitet weiter, kein Absturz | offen |
| 23 | CPU-Last mit Memory 1 gegenüber Memory 0 (Live-Anzeige) | offen |
| 24 | Hörurteil: trägt das Gedächtnis den Klang (E5)? | offen |

Auffälligkeiten des Nutzers (wörtlich übernehmen): offen.

## Rückmeldung des Nutzers zu Etappe 4 und zum Plugin, 4. Oktober 2026

Wörtlich: „ok: feedback - der slider material ist crazy, er ändert das gesamte timbre gewaltig - fast ein bisschen zu viel. während die grain samples trotz ihrer verschiedenheit als sample im mischmodus sich kaum unterscheiden. auch macht position wenig. die slider jitter, rate sind toll, man spürt richtig das grain. bei den samples kann ich akustisch auch nicht zwischen 48000 und 96000 unterscheiden. memory und order machen für mich keinen spürbaren unterschied, auch freeze hat keinen einfluss. momentan sind wir in einer noch sehr rudimentären version eines synth, keine säge, triangle, kein lfo, kein sample and hold - kein in-out, nur out. wir wünschen uns einen screen, wie in der mensla vorlage, auf dem wir etwa ein oscillator haben. das kann auch später kommen - ja, wir haben ja auch contraints wegen performance und automation aller parameter,... zieht natürlich - das plugin soll nicht zu schwer werden“

Die Live-Matrix 13 bis 24 ist damit nicht einzeln beantwortet und bleibt `offen`. Einordnung (Messung mit dem Renderer, 4. Oktober 2026, nur dieser Rechner; Szenen in `scratchpad`, nicht im Repository):

- **Memory und Order bei Impulsanregung:** Die Ausgabe weicht bei Memory 1 gegenüber Memory 0 um etwa 0 dB (also so stark wie das Signal selbst) ab; bei Order 0 gegen 1 mit Tonfolge um −5 dB.
- **Memory und Order mit Rauschgrains:** Abweichung nur −3 bis −15 dB gegenüber dem Signal (Memory 0,3: −10 bis −15 dB, 0,6: −5 bis −10 dB, 1,0: −3 bis −6 dB); Order 0 gegen 1: −3,4 dB. Die Rückführung klingt dann wie noch mehr vom selben Rauschen.
- **Freeze** wirkt nur bei Memory über 0 und beim Umschalten während des Spielens (gefroren von Anfang an wird nichts aufgenommen).
- Ob das Fenster die Parameter richtig an den Kern gibt, deckt `the_memory_parameters_reach_the_engine` ab; ein Hörtest mit Impulsanregung ohne Grains (Grain Level 0, Impulse 1, Memory 1, Note lange halten) steht noch aus.

### Live-Matrix Etappe 5a (vom Nutzer auszufüllen)

Bundle: `target/bundled/Eurorack Grain Resonator.vst3` (Release, arm64). Installation wie oben: `cp -R "target/bundled/Eurorack Grain Resonator.vst3" ~/Library/Audio/Plug-Ins/VST3/`, Live nativ starten. Messprotokoll: `docs/sound-evaluation-routing.md`.

| Nr | Prüfung | Ergebnis |
|---|---|---|
| 25 | Das Fenster zeigt Signalweg-Leiste, Matrix und Gruppe „Oscillator“; alte Projekte öffnen klanggleich (Oszillator aus, Standardpatch) | offen |
| 26 | Oscillator an, in der Matrix nur Oscillator → Out: die Säge klingt, nach dem Loslassen endet sie | offen |
| 27 | Oscillator → Resonator (ohne Exciter): der Resonator klingt mit. Achtung: Osc Level weit zurücknehmen (siehe 18.8, Punkt 3), sonst sättigt es | offen |
| 28 | Modul-Schalter beim Spielen umlegen: kein Knacken, ausgeschaltete Gruppen sind ausgegraut | offen |
| 29 | Resonator → Resonator: Nachklang etwa doppelt so lang, kein Übersteuern, endet nach dem Loslassen | offen |
| 30 | Modul-Schalter automatisieren, Projekt speichern und öffnen: Schalter stimmen | offen |
| 31 | Matrix ändern, Projekt speichern und öffnen: Matrix bleibt erhalten; markiert Live das Projekt als geändert, wenn nur die Matrix geändert wurde? (beobachten und eintragen) | offen |
| 32 | CPU-Last (Live-Anzeige): Resonator an gegen aus, Standardpatch gegen Matrix mit allen Zellen | offen |
| 33 | Hörurteil: lassen sich mindestens drei hörbar verschiedene Signalgänge einstellen (Abnahme 5a)? | offen |

Auffälligkeiten des Nutzers (wörtlich übernehmen): offen.

## Rückmeldung des Nutzers zu Etappe 5a, 6. November 2026

Der Nutzer hat die Live-Matrix 25 bis 33 nach eigener Angabe durchgespielt. Wörtlich: „osc > res wird zu laut. res > out wird ebenfalls zu laut. sonst ganz cool. wir bräuchten auf jeden fall schon mal pre-patchte sounds, das würde die dev-arbeit und spätere entwicklung vereinfachen“

Einzelurteile zu den Zeilen 25 bis 33 liegen nicht vor; die Tabelle bleibt `offen`, bis der Nutzer sie einzeln meldet. Einordnung: Die Lautheit von Oszillator → Resonator war vorab als Befund bekannt (`docs/design.md`, 18.8, Punkt 3). Wunsch: vorgepatchte Klänge (Presets).

### Live-Matrix Etappe 5a.1 (vom Nutzer auszufüllen)

Bundle: `target/bundled/Eurorack Grain Resonator.vst3` (Release, arm64), Installation wie oben. Messprotokoll: `docs/sound-evaluation-routing.md`, Abschnitt 5a.1.

| Nr | Prüfung | Ergebnis |
|---|---|---|
| 34 | Osc Bowed (Oscillator → Resonator, Exciter aus): bei Osc Level 1 nicht mehr zu laut; Osc Level lässt sich sinnvoll einstellen; lauter oder leiser als Osc Dry? | offen |
| 35 | Auswahlbox „Preset“ oben im Fenster: alle acht Presets laden, Regler, Schalter, Matrix und Wellenform springen mit | offen |
| 36 | Jeder Preset klingt nach seiner Absicht (Init, Osc Dry, Osc Bowed, Pluck, Bell, Grain Cloud, Memory Drone, Self Ring) und ist nicht zu laut | offen |
| 37 | Presetwechsel während der Wiedergabe: kein Knacken, kein Hängenbleiben; wie viele Rückgängig-Schritte entstehen in Live? (beobachten und eintragen) | offen |
| 38 | Presetwechsel, Projekt speichern und öffnen: Werte stimmen, Matrix bleibt | offen |

Auffälligkeiten des Nutzers (wörtlich übernehmen): offen.

### Live-Matrix Etappe 5a.2 (vom Nutzer auszufüllen)

Bundle: `target/bundled/Eurorack Grain Resonator.vst3` (Release, arm64), Installation wie oben. Eigene Presets liegen in `~/Documents/Eurorack Grain Resonator/Presets/`.

| Nr | Prüfung | Ergebnis |
|---|---|---|
| 39 | Einen Namen ins Feld tippen: Die Leertaste startet Live nicht, Buchstaben spielen keine Noten, der Text erscheint im Feld. **Zuerst prüfen**; geht es nicht, kommt der Fallback mit automatischem Namen (20.6) | bestanden (Namensfeld nimmt Text, Screenshot vom 6. November 2026 zeigt „dry_drum“) |
| 40 | Einen Klang einstellen, Namen eingeben, „Speichern“: Das Preset erscheint in der Auswahlbox unter „Eigene“ und ist gewählt; die Meldezeile bestätigt | bestanden laut Nutzer („preset lädt und speichert super“) |
| 41 | Unter demselben Namen noch einmal speichern: Das Fenster fragt „… gibt es schon“ mit „Überschreiben“ und „Abbrechen“; beides tut, was es sagt | offen |
| 42 | Ein Werkspreset laden, dann das eigene: Regler, Schalter, Matrix, Wellenform und Grain-Quelle springen auf deine Werte. Ein Name wie „Init“ wird abgelehnt (Werkspreset) | bestanden laut Nutzer (Laden) |
| 43 | „Ordner öffnen“: Der Finder zeigt den Ordner mit `<Name>.txt`; die Datei lässt sich in `presets/` im Repo kopieren (gleiches Format wie die Werkspresets) | offen |
| 44 | Live beenden und neu starten: Das eigene Preset ist noch in der Liste. Eine Datei im Finder löschen, „Neu einlesen“: Sie verschwindet. Beim ersten Speichern fragt macOS eventuell nach dem Zugriff auf Dokumente (beobachten und eintragen) | bestanden laut Nutzer („auch nach neustart“) |

Auffälligkeiten des Nutzers (wörtlich übernehmen): offen.

## Rückmeldung des Nutzers zu Etappe 5a.2, 6. November 2026

Wörtlich (mit Screenshot des Fensters, nicht im Repository): „preset lädt und speichert super, auch nach neustart. schau dir das interface an und bewerte es mit mir. sagen wir, es sei pragmatisch, aber nicht schön. und weiterhin ist memory nicht wirklich ausschlaggebend. es ändert sich nichts hörbares.“

Die Zeilen 41 und 43 und die älteren 34 bis 38 sind nicht einzeln beantwortet und bleiben `offen`.

Einordnung (Messung mit dem Renderer, 6. November 2026, nur dieser Rechner):

- **Im Screenshot ist Memory nicht verbunden.** Das gespeicherte Preset `dry_drum` hat `patch = exc>res, res>res, res>out`; die Zeilen Grains und Memory der Matrix sind leer. Damit können weder `Grain Level` noch `Memory` etwas ändern: Memory 0 gegen 1 weicht um −196 dB ab (bitgleich im Sinne der Hörbarkeit). Die Matrix stammt vermutlich vom Werkspreset „Self Ring“, das beide Zellen nicht setzt.
- **Mit verbundenem Memory** (Standardpatch) wirkt es bei Impulsklängen stark: Pluck +16 dB (Memory 1) und −0,7 dB (Memory 0,3) gegen das Signal ohne Memory, Bell +8 dB, Memory Drone +12 dB; bei Rauschgrains nur −17,5 dB (Memory 0,3) und −7 dB (Memory 1); `dry_drum` mit Standardpatch −3,7 dB. Das deckt sich mit der Messung vom 4. Oktober (Rauschgrains −3 bis −15 dB).

### Live-Matrix Etappe 5a.3 (vom Nutzer auszufüllen)

Bundle: `target/bundled/Eurorack Grain Resonator.vst3` (Release, arm64). Entwurf: `docs/design.md`, Abschnitt 21.

| Nr | Prüfung | Ergebnis |
|---|---|---|
| 45 | Matrix: gesetzte Zellen sind gefüllte Punkte, leere sind Ringe; der Pfeil zwischen Memory und Resonator ist ein Pfeil (kein Kästchen); die Spaltenköpfe lesen sich; ein Hinweis erscheint beim Darüberfahren | offen |
| 46 | Preset „Self Ring“ laden: Grains und Memory sind abgedunkelt mit „nicht verbunden“ und bleiben bedienbar; eine Zelle in ihrer Zeile setzen, und die Gruppe wird normal | offen |
| 47 | Bei „Self Ring“ Memory aufdrehen: nichts passiert; Zelle Memory → Resonator setzen: jetzt ist es hörbar (das war der Eindruck „Memory ändert nichts“) | offen |
| 48 | Die Auswahl der Grain-Quelle ist ohne Scrollen sichtbar (rechts unter Memory) und funktioniert | offen |
| 49 | Decay, Release, Noise Decay, Size und Density zeigen kurze Zahlen; ein Wert lässt sich weiter durch Tippen eintragen | offen |
| 50 | Urteil: Ist das Fenster klarer? Was stört jetzt am meisten? | offen |

Auffälligkeiten des Nutzers (wörtlich übernehmen): offen.

## Rückmeldung des Nutzers zu Etappe 5a.3, 6. November 2026

Wörtlich: „memory [freeze|order|memory|leeren] macht immer noch keinen unterschied - auch nicht innerhalb der matrix - egal welches modul auf memory on - es ändert nichts. auch nicht, wenn das signal zusätzlich auf out (alle ein/aus probiert)“

Die Zeilen 45 bis 50 sind damit nicht einzeln beantwortet und bleiben `offen`.

Einordnung (Messung mit dem Renderer, 6. November 2026, nur dieser Rechner). Grundlage ist der Plugin-Zustand im Live-Set `erster_geiler_loop.als` (gespeichert 20:18, aus `ProcessorState` gelesen): `memory = 0.0`, `patch = exc>res, res>res, res>out`, `grain_position = 0.385`, `decay = 0.32 s`, `grain_jitter = 0.79`; die MIDI-Noten im Set dauern 0,25 Schläge, bei 120 BPM also **0,125 s**. Ob der Zustand dem beim Ausprobieren entspricht, ist nicht belegt.

- **Mem → Out ist unhörbar.** Mit Standardpatch plus `mem>out` ändert sich die Ausgabe gegenüber dem Standardpatch um nur −49 bis −53 dB (Memory 1). Die Memory-Quelle ist auf den Eingang des Resonators skaliert (`MEMORY_GAIN` · `noise_scale` ≈ 0,6 · 0,024), nicht auf den Ausgang. Das ist derselbe Fehler wie bei Oszillator → Resonator in 5a.1, nur in der anderen Richtung.
- **Die Rückblickzeit des Gedächtnisses ist der Regler „Position“ der Grains** (0 bis 2 s). Bei 0,385 sind das 0,77 s; bei 0,32 s Decay ist der Ring dort leer (etwa −140 dB). Die erste Note kann deshalb nie vom Gedächtnis beeinflusst werden. Das Fenster sagt nirgends, dass Position für Memory „wie weit zurück“ heißt.
- **Neue Gedächtnis-Grains starten nur, solange die Note gehalten wird** (`gate`). Bei 0,125 s Notenlänge sind es ein bis drei Grains je Note.
- **Messung** (Standardpatch, Memory 1 gegen 0, vier Noten im Abstand 1,5 s): Notenlänge 0,125 s und Position 0,385: Differenz +1,1 dB gegen das Signal, Spitze unverändert (0,225), erste Note bitgleich; Position 0,02: +7,4 dB, Spitze 0,225 → 0,296. Notenlänge 0,5 s: −2,9 dB (Position 0,385) und +13,7 dB (0,02). Notenlänge 1,8 s: +15,2 dB und +20,3 dB. Je kürzer die Note und je größer die Position, desto weniger bewirkt Memory.
- **Nicht reproduziert:** „es ändert sich gar nichts“. Mit diesen Werten wirkt Memory 1 ab der zweiten Note im Renderer messbar (Nachklang der vierten Note bei 4,6 s: −23 dB mit gegen −52 dB ohne Memory). Der Pfad Regler → Stimme ist durch `crates/plugin/tests/params.rs` abgedeckt. Offen ist, ob das im Plugin in Live ebenso ankommt.

### Live-Matrix Etappe 5a.4 (vom Nutzer auszufüllen)

Bundle: `target/bundled/Eurorack Grain Resonator.vst3` (Release, arm64). Entwurf: `docs/design.md`, Abschnitt 22.

| Nr | Prüfung | Ergebnis |
|---|---|---|
| 51 | Memory-Gruppe: der neue Regler „Time“ steht über „Order“ (Standard 0,1 s). Die Grain-Position ändert Memory nicht mehr | offen |
| 52 | Preset „Memory Drone“ laden, Note halten: die Textur trägt sich; Memory 0 gegen 1 ist hörbar | offen |
| 53 | Eigener Weg: Exc → Resonator, Resonator → Memory, Memory → Ausgang (kein Resonator → Ausgang). Memory 1: der Resonator klingt verzögert und körnig aus dem Gedächtnis; Memory 0: still. Time von 0,02 bis 1 s ändert Echo und Körnung | offen |
| 54 | Kurze Noten (0,125 s): Memory 0 gegen 1 mit Memory → Ausgang an, dann mit Memory nur → Resonator. Eindruck eintragen | offen |
| 55 | Beim Weg aus 53: Freeze hält das Gedächtnis fest, Order stimmt um, „Gedächtnis leeren“ macht es still | offen |
| 56 | Ein früher gespeichertes Preset mit Memory laden (zum Beispiel `dry_drum`): klingt anders als früher? (Rückblick hing an der Grain-Position, jetzt an Time) | offen |

Auffälligkeiten des Nutzers (wörtlich übernehmen): offen.

## Rückmeldung des Nutzers zu Etappe 5a.4, 7. November 2026

Wörtlich: „das ist ok. ich habe gelauscht. ist ok. memory nun viel besser!“

Die Zeilen 51 bis 56 sind nicht einzeln beantwortet und bleiben `offen`; das Gesamturteil ist „Memory viel besser“. Welche Zeilen der Nutzer gehört hat und mit welchen Reglerständen, ist nicht belegt.

### Live-Matrix Etappe 5b (vom Nutzer auszufüllen)

Bundle: `target/bundled/Eurorack Grain Resonator.vst3` (Release, arm64). Entwurf: `docs/design.md`, Abschnitt 23.

| Nr | Prüfung | Ergebnis |
|---|---|---|
| 57 | Das Fenster ist 1400 Pixel breit, das Oszilloskop sitzt rechts, die Regler links sind unverändert bedienbar und nichts ist abgeschnitten | offen |
| 58 | Messpunkt „Out“, Zeitbereich: eine gehaltene Note zeigt eine stehende Schwingung; der Trigger stabilisiert sie, „Zeit pro Teilung“ ändert die Breite, „Höhe“ ändert die Größe | offen |
| 59 | Messpunkt „Res“ bei Preset „Init“ (Impuls auf den Resonator), Spektrum, „Halten“ kurz nach dem Anschlag: die Spitzen der Moden sind zu sehen, die Ablesung nennt Frequenz und Pegel, der Cursor folgt der Maus | offen |
| 60 | Alle sechs Messpunkte durchschalten: jeder zeigt etwas Sinnvolles; ein ausgeschaltetes Modul zeigt Null (gerade Linie in der Mitte, Spektrum am Boden mit „Spitze: keine“) | offen |
| 61 | Oszillator an, Messpunkt „Osc“, Spektrum: der Grundton liegt bei der gespielten Note; die Ablesung stimmt auf wenige Hertz mit der Note überein (zum Beispiel A3 = 220 Hz bei Tune 0) | offen |
| 62 | Projekt speichern und neu laden, Fenster schließen und öffnen: der Messpunkt bleibt | offen |
| 63 | Last: die CPU-Anzeige von Live bei geöffnetem und bei geschlossenem Plugin-Fenster; Werte eintragen | offen |

Auffälligkeiten des Nutzers (wörtlich übernehmen): offen.


### Live-Matrix Interface-Umbau (vom Nutzer auszufüllen)

Bundle: `target/bundled/Eurorack Grain Resonator.vst3` (Release, arm64, **nicht installiert**: das Kopieren nach `~/Library/Audio/Plug-Ins/VST3/` ist Entscheidung des Nutzers). Entwurf: `docs/superpowers/specs/2026-11-07-grain-resonator-interface-design.md`, Plan: `docs/superpowers/plans/2026-11-07-interface-umbau.md`, Befunde: `docs/design.md`, Abschnitt 24. Das Fenster ist bisher nur in Bildern ohne Host gesehen (`ERGR_PREVIEW_DIR=… cargo test -p ergr_plugin --test preview -- --ignored`), nicht in Live.

| Nr | Prüfung | Ergebnis |
|---|---|---|
| 64 | Fenster öffnen, schließen, erneut öffnen (mehrmals, auch bei laufender Note); ein Klick auf einen Regler fokussiert ihn, Pfeiltasten ändern den Wert mehrfach hintereinander (der Fokus springt nicht zu einem Nachbarn), Home und End setzen Minimum und Maximum. Nach dem Drehen eines Reglers mit der Maus startet die Leertaste weiter den Transport von Live; nach einem Klick auf den Regler gilt das, sobald der Zeiger ihn verlassen hat | offen |
| 65 | Größe: Menü „Größe“ von 90 auf 100 Prozent und zurück. Das erste Öffnen bei 90 Prozent: der Host-Rahmen passt zum Inhalt, kein Rand rechts oder unten (Live-Befund vom 8. November, Korrektur in `docs/design.md` 24.4: zuvor stand der Inhalt mit 1260 × 756 in einem Rahmen von 1400 × 840; nach dem Zoomwechsel muss der Rahmen mitgehen, auch beim erneuten Öffnen). Das Live-Fenster ändert seine Größe (1260 × 756 und 1400 × 840 plus Titelleiste), ohne doppelte Skalierung und ohne abgeschnittene Inhalte. Nimmt Live den Größenwunsch nicht an: die Statuszeile nennt es nach etwa einer Sekunde und die Stufe springt zurück | offen |
| 66 | Lesbarkeit bei beiden Stufen: Beschriftungen, Werte, abgeschaltete Module, Skalen, Zeiger. Nichts ist zu klein oder zu blass | offen |
| 67 | Zahleneingabe: Doppelklick auf Regler oder Wertfeld öffnet das Feld mit markiertem Wert; Enter übernimmt (zum Beispiel Decay „2“ ergibt 2,00 s), Escape bricht ab, ungültiger Text ändert nichts | offen |
| 68 | Automation: einen Parameter (zum Beispiel Material und Decay) in Live automatisieren oder per Controller bewegen: Wert und Zeigerstellung folgen, die nichtlinearen Regler (Decay, Release, Time) bleiben so wie vorher | offen |
| 69 | Routing: jede der 15 Verbindungen über die kleine Matrix, die große Matrix und per Buchsen und Kabel der Patchbay; Selbstverbindung (Resonator nach Resonator) und mehrere Quellen an einem Ziel; ein Kabel anklicken trennt es; Escape bricht eine Quellenwahl ab | offen |
| 70 | Zustände: Modul aus („AUS“, Regler gesperrt, Beschriftung lesbar), eingeschaltet ohne Ausgang („NICHT VERBUNDEN“), Freeze („EINGEFROREN“), Monitor „Halten“, stummer Ausgang (Level 0) sind unterscheidbar; Routing bleibt beim Umschalten eines Moduls | offen |
| 71 | Presets: Werkspreset und eigenes Preset laden (gleicher Klang wie vorher), Speichern mit ungültigem Namen (Grund steht im Dialog), mit vorhandenem Namen (Überschreiben/Abbrechen), fehlende Sampledatei und laufende Ladung (Meldung lesbar in der Statuszeile) | offen |
| 72 | Platz: das Fenster samt Host-Titelleiste passt auf den Bildschirm des Nutzers (Bildschirmgröße eintragen) | offen |
| 73 | Beenden von Gesten: einen Regler mit der Maus festhalten und das Fenster schließen; der Parameter bleibt in Live nicht im Berührt-Zustand (Gegenprobe: Automation aufnehmen), erneutes Öffnen funktioniert | offen |
| 74 | Last: die CPU-Anzeige von Live bei geöffnetem und bei geschlossenem Plugin-Fenster; Werte eintragen (das Fenster zeichnet jetzt mehr Formen je Bild als vorher) | offen |

Auffälligkeiten des Nutzers (wörtlich übernehmen): offen.
