# Eurorack Grain Resonator — Ausarbeitungs- und Entwicklungsplan

Stand: 2. Oktober 2026. Übergabe an Claude und Codex in der CLI.

## Ziel

Ein per MIDI spielbarer Software-Synthesizer im Eurorackstil, mit Resonator als klanglichem Herzstück und granularer Sampleanregung. Die Klangpalette reicht von weich, tonal und organisch bis zu metallisch, rau und experimentell. Rust ist die bevorzugte Sprache. Eine spätere Umsetzung als echtes Eurorackmodul bleibt möglich.

Dieser Plan dokumentiert den bisherigen Gesprächsstand und strukturiert die weitere Ausarbeitung. Er ist noch keine freigegebene, bis auf jede Schnittstelle ausgearbeitete Implementierungsspezifikation. Produktcode und Dependencies wurden nicht angelegt. Der Projektordner war vor diesem Dokument leer.

## Feststehende Anforderungen

- Rust bevorzugen; JUCE ist nicht vorgesehen. C/C++ nur bei einem konkret belegten Integrationsbedarf hinzufügen.
- Windows VST3, macOS VST3 und Linux VST3 als Zielplattformen.
- Persönliche Ziel-DAWs: Reason und Ableton Live. Reason benötigt für VST3 mindestens Version 12.5. Versionen und Prozessorarchitektur vor der Hostvalidierung erfassen.
- AU gehört nicht zum ersten Release. Eine spätere AU-Anbindung darf keinen Austausch des Klangkerns erfordern.
- Primär ein spielbarer Synthesizer. Ein externer Audioeingang ist kein MVP-Erfordernis.
- Resonator und Grain-Sampler sind zentrale musikalische Funktionen.
- Eigenständige Eurorackästhetik mit Reglern, sichtbaren Funktionsgruppen und einem funktionalen Display.
- Spätere Hardware: kleiner Mikrocontroller im Arduino-/Raspberry-Pi-Umfeld. Das konkrete Board ist noch nicht ausgewählt. Pico 2/RP2350 ist ein zu prüfender Kandidat; die Bezeichnung „RPi nano“ wurde nicht abschließend geklärt.

## Produktidee und Eigenständigkeit

### Bevorzugte Arbeitshypothese: Resonator mit Gedächtnis

Ein geladenes Sample wird in Grains zerlegt. Diese regen einen per MIDI gestimmten Resonator an. Ein dosierbarer Rückweg schreibt Resonatorklang in einen kurzen Speicher. Neue Grains aus diesem Speicher regen den Resonator erneut an.

```text
Sample → Grain-Anregung → Resonator → Ausgang
                              │         │
                              └─ Memory-Grains ← kurzer Klangspeicher
```

Die Rückführung erfolgt mit mindestens einem Sample Verzögerung; keine algebraische Schleife. Speicheraufnahme, Grain-Lesezugriff und Ausgangsmischung müssen in der Spezifikation getrennt beschrieben werden.

Musikalisches Versprechen: Ein Anschlag kann sich zu einer Textur entwickeln. Vorherige Klänge beeinflussen neue Töne in kontrollierbarer Weise. „Memory“ bestimmt die Stärke dieses Verhaltens. „Order“ steuert, wie eng die zurückgeführte Textur an die gespielte Tonhöhe gebunden ist.

Das Gedächtniskonzept wurde vom Nutzer noch nicht ausdrücklich gegenüber den Alternativen ausgewählt. Deshalb zuerst klanglich prüfen und danach festlegen. „Alleinstellungsmerkmal“ ist eine Zielsetzung, keine bereits belegte Marktneuheit.

### Alternative: Sample als Material

Eine Hintergrundanalyse des Samples liefert eine spektrale Vorlage für Resonanzfrequenzen, Gewichte und gegebenenfalls Ausklingzeiten. Das Sample prägt sowohl die Anregung als auch den Körper. Dies ist eine alternative Produktidentität oder spätere Erweiterung, kein zusätzlicher Pflichtblock für den ersten Prototyp.

### Weitere Erweiterung

Zwei gekoppelte Resonatoren könnten sympathische Schwingungen und kontrollierte Nichtlinearität erzeugen. Erst nach einem überzeugenden Einzelresonator untersuchen.

### Einordnung von ML

Für den ersten Klangkern wird kein Machine Learning benötigt. Elements/Rings beruhen auf Physical Modeling bzw. modaler Synthese; charakteristische Verformungen lassen sich mit klassischem DSP entwickeln. ML nur hinzufügen, wenn ein Hörvergleich oder ein konkreter Workflow einen Vorteil zeigt. Sampleanalyse im Hintergrund wäre ein späterer Kandidat.

## Referenzen und Abgrenzung

- Mensla MS-4: grafische Signalführung, individuelle Typografie, zentrales Display. Keine Kopie des Panels oder seiner Parameterfülle.
- Noise Engineering Sinc/Virt Vereor: direkter Zugriff und ausdrucksstarke digitale Klangerzeugung. Die eigene Palette soll auch sanft und tonal überzeugen.
- Mutable Elements/Rings: Anregung und Resonanz als Instrumentenkonzept.
- Reason Grain: zugängliche Samplemanipulation, Grain-Bewegung und Modulation.
- After Later Audio: Inspirationsquelle für kompakte, charaktervolle Module. Vor einer konkreten Übernahme klären, welches Modul und welches Verhalten gemeint sind.
- Reaktor Prism, Dawesome Myth sowie weitere Granular-/Resonatorsynths für einen gezielten Wettbewerbsvergleich untersuchen. Ähnlichkeit einer Technik bedeutet nicht automatisch gleiche Bedienung oder gleichen Klang.

## Architekturvorschlag

```text
Rust DSP-Core
├── Desktop-VST3-Adapter → Reason / Ableton / weitere Hosts
├── Offline-Renderer → reproduzierbare Hörvergleiche und Messungen
└── spätere Firmware → Audiowandler, Regler, CV und Gate

Desktop-UI → Parameter/Ereignisse → Pluginadapter → DSP-Core
DSP-Core → begrenzte Telemetrie → Desktop-UI
```

### DSP-Core

- Eigenes Crate, ohne Plugin-, Fenster-, Datei- oder Betriebssystemabhängigkeiten.
- `no_std`-fähig; feste bzw. vor der Audioberechnung reservierte Speicherbudgets.
- Audioverarbeitung mit `f32`; aktuelle Samplerate explizit übergeben.
- Parameter glätten; MIDI-Ereignisse an ihren Samplepositionen verarbeiten.
- Keine Allokationen, Sperren, Dateizugriffe oder Logausgaben im Audiopfad.
- Sampledaten werden außerhalb des Audiopfads dekodiert und vorbereitet. Besitzwechsel und Freigabe dürfen den Audiothread nicht blockieren.
- Grain-Pool und Stimmenzahl haben feste Obergrenzen.
- Zufall mit speicherbarem Seed; reproduzierbare Tests und nachvollziehbare Klangvergleiche.
- Feedback begrenzen und hohe Pegel kontrollieren. Ein Ausgangslimiter allein beweist keine Stabilität des internen Rückwegs.

### Pluginadapter

- Verantwortlich für Hostparameter, MIDI, Transport, Zustandsverwaltung und Bundle-Erstellung.
- Framework austauschbar halten: DSP-Core kennt keine Frameworktypen.
- Vor Abhängigkeiten aktuelle Wartung, Plattformunterstützung und Lizenzen prüfen.
- NIH-plug: ursprüngliches Repository ist im Wartungsmodus und verweist auf einen Community-Fork. Fork vor Auswahl untersuchen; Stand hier nicht verifiziert.
- GPL-Hinweise bestehender VST3-Bindings nicht mit der MIT-Lizenz des aktuellen Steinberg-SDK verwechseln. Konkreten Dependencybaum bewerten.
- Direkte Rust-Anbindung über `vst3-rs` ist eine Alternative, verursacht aber mehr eigene Host- und UI-Integration sowie `unsafe` an der Formatgrenze.

### Oberfläche

- Grafikframework erst nach einem funktionierenden Hostprototyp auswählen.
- Auswahlkriterien: eingebettetes Pluginfenster, macOS/Windows/Linux, Skalierung, eigener Zeichenstil, Eingabe und stabile Lebenszyklen beim Öffnen/Schließen.
- Eine eigene Oberfläche mit wenigen großen Reglern und einer optionalen Detailansicht.
- UI-Telemetrie darf den Audiopfad nie warten lassen; veraltete Anzeigeinformationen dürfen verworfen werden.
- Display zeigt Resonanzverteilung, Grain-Aktivität und Gedächtniszustand. Messbare Daten darstellen, keine erfundenen Visualisierungen.

## Vorgeschlagene Dateistruktur

Erst nach der Frameworkprüfung anlegen. Die Namen sind ein Strukturvorschlag.

```text
Cargo.toml
crates/
  dsp-core/
    src/{lib,params,exciter,resonator,grain,memory,voice}.rs
    tests/{resonator,grain,memory,voice}.rs
  plugin/
    src/{lib,parameters,state,sample_loader}.rs
  ui/
    src/{lib,panel,controls,display}.rs
  render/
    src/main.rs
docs/
  design.md
  framework-decision.md
  sound-evaluation.md
  validation.md
assets/
  samples/
```

Jede Datei besitzt eine klar umrissene Verantwortung. Weitere Dateien nur anlegen, wenn die tatsächlich gewählte Integration sie benötigt. Frameworkspezifische Bundler-/Builddateien im ersten technischen Schritt dokumentieren.

## Etappen und Abnahmekriterien

### 1. Technische Machbarkeit und Frameworkentscheidung

- [ ] Rusttoolchain, Mac-Architektur sowie Reason-/Ableton-Versionen erfassen.
- [ ] Aktuellen NIH-plug-Community-Fork mit direktem `vst3-rs` anhand Wartung, Lizenz, UI und Plattformen vergleichen.
- [ ] Minimalen VST3-Test mit einem Testton und einem automatisierbaren Parameter bauen; kein fertiges Synthpanel entwickeln.
- [ ] In Reason und Ableton laden, Parameter automatisieren, Projekt speichern und erneut öffnen.
- [ ] Pluginfenster mehrfach öffnen und schließen; Host darf nicht abstürzen oder hängen.
- [ ] Früh Windows- und Linux-Build prüfen, um reine Mac-Erfolge nicht als Plattformnachweis zu behandeln.
- [ ] Entscheidung mit konkreter Revision, Lizenzbefund und beobachteten Einschränkungen in `docs/framework-decision.md` festhalten.

Abnahme: Ein reproduzierbar gebautes Testplugin funktioniert in beiden persönlichen Ziel-DAWs. Weitere Plattformen haben mindestens einen erfolgreichen Build; Laufzeittests werden separat ausgewiesen.

### 2. Resonator als eigenständig überzeugendes Instrument

- [ ] Schnittstellen und Parameterbereiche in `docs/design.md` konkretisieren.
- [ ] Mono-Resonator mit Impuls- und Rauschanregung sowie einem Offline-Renderer entwickeln.
- [ ] Sampleraten 44,1/48/96 kHz, verschiedene Blockgrößen, Stille und Parameterextreme testen.
- [ ] Stimmung, Material, Helligkeit und Decay musikalisch prüfen.
- [ ] Mindestens drei kontrastierende Klänge rendern: weich/tonal, gezupft, metallisch.
- [ ] CPU- und Speicherbedarf messen, ohne daraus schon eine Pico-Stimmenzahl zu versprechen.

Abnahme: Bereits ohne Grains und Effekte musikalisch brauchbar; keine NaN/Inf-Werte, ungeplante Dauerschwingung oder hörbare Reglerknackser im getesteten Bereich.

### 3. Granulare Sampleanregung

- [ ] Zunächst PCM-WAV-Import mit expliziter Größenobergrenze; weitere Formate zurückstellen.
- [ ] Monodaten für den ersten Grainpfad vorbereiten; Kanalbehandlung und Sampleratenkonvertierung festlegen.
- [ ] Grain-Pool mit Fenstern, Position, Dauer, Dichte und Abspielrate implementieren.
- [ ] Leere/ungültige Dateien, sehr kurze Samples, Dateigrenzen und Samplewechsel bei laufenden Stimmen testen.
- [ ] Verhalten von Samplepitch gegenüber MIDI-Note ausdrücklich definieren; Rauschen und ungestimmte Aufnahmen dürfen keine Pitcherkennung voraussetzen.
- [ ] Sampleposition und Granularparameter zunächst über eine einfache Testoberfläche bedienbar machen.

Abnahme: Samplefragmente regen den Resonator hörbar sinnvoll an; keine unbeabsichtigten Klicks oder unsicheren Speicherzugriffe an Samplegrenzen; Dateiarbeit bleibt außerhalb der Audioberechnung.

### 4. Klanggedächtnis als entscheidender Hörversuch

- [ ] A/B-Versionen mit und ohne Rückführung rendern.
- [ ] Memory-Speicher zunächst pro Stimme planen. Gemeinsames Gedächtnis nur als separaten Versuch vergleichen, damit Akkorde nicht unbeabsichtigt ineinander kippen.
- [ ] Verhalten beim Stimmenwechsel festlegen: alte Stimme ausblenden, danach ihren Speicher zurücksetzen.
- [ ] „Order“ konkret definieren: zuerst stufenloser Einfluss der MIDI-Tonhöhe auf die Grain-Abspielrate, ohne Pflicht zur automatischen Tonhöhenanalyse.
- [ ] Pegelabhängige Begrenzung, DC-Verhalten und stabile Rückführung über lange gehaltene Noten testen.
- [ ] Freeze, Reset und Transport-Neustart festlegen; kein unbeabsichtigt überlebendes Klanggedächtnis beim Reset.
- [ ] Drei eigene oder rechtlich nutzbare Samples vergleichen: perkussiv, Stimme, Geräusch.
- [ ] Hörbefunde dokumentieren und mit dem Nutzer entscheiden, ob Memory die Produktidentität trägt oder Sample-as-Material zuerst verfolgt wird.

Abnahme: Die Funktion erzeugt eine nachvollziehbare, spielbare Veränderung. Sie überzeugt sowohl bei sanften als auch bei experimentellen Klängen und bleibt im spezifizierten Parameterbereich stabil. Keine Aussage zur Einzigartigkeit ohne Vergleich.

### 5. Spielbarer MVP und Zustandsverwaltung

- [ ] Zunächst vier Stimmen als Desktop-Arbeitsziel, nach Messungen anpassen.
- [ ] Note-on/off, Velocity, Sustain, Pitchbend und Stimmenwechsel festlegen und testen.
- [ ] Schnelle Wiederholungen, Akkorde, Sustain plus Stimmenmangel und „All Notes Off“ prüfen; keine hängenden Noten.
- [ ] Stabile Parameter-IDs, Versionsfeld und überprüfbare Zustandsmigration definieren.
- [ ] Sampledaten im Projektzustand speichern oder eine explizite portable Alternative festlegen. Fehlende Dateien dürfen nicht still einen anderen Klang erzeugen.
- [ ] Live-Klanggedächtnis zunächst nicht im Preset speichern; Sample, Seed und Parameter speichern. Recall beginnt mit zurückgesetzten Stimmen und leerem Gedächtnis.
- [ ] Eine Hüllkurve und eine Modulationsquelle integrieren; umfangreiche Modulationsmatrix zurückstellen.

Abnahme: Spielbar in Reason/Ableton, verlässliches Projekt-Recall, keine hängenden Noten, stabile Automation. Wiederhergestellte Presets erzeugen bei identischen Eingaben reproduzierbare Ergebnisse.

### 6. Oberfläche und plattformübergreifende Prüfung

- [ ] Panelentwurf mit Material, Excite, Grain, Memory, Order und Decay als Arbeitstiteln ausarbeiten.
- [ ] Sampleimport, direkte Werteingabe, Reset und erkennbare Modulationszuweisungen vorsehen.
- [ ] Display aus echter DSP-Telemetrie entwickeln.
- [ ] Skalierung auf normalen und HiDPI-Bildschirmen sowie Fensterlebenszyklus prüfen.
- [ ] Releasebuilds und Hosttests auf macOS, Windows und Linux dokumentieren.
- [ ] Niedrige Blockgrößen, schnelle Automation, Offlineexport, Sampleratenwechsel und lange Sessions prüfen.
- [ ] Pluginvalidator verwenden; seine Ergebnisse ersetzen keine Tests in den Ziel-DAWs.
- [ ] Für eine öffentliche macOS-Verteilung Signierung/Notarisierung ausarbeiten. Lokaler Entwicklungsbuild und veröffentlichungsfähiger Build getrennt kennzeichnen.

Abnahme: Lesbares, responsives Panel; verifizierte Builds und dokumentierte Hosttests; Einschränkungen ausdrücklich benannt.

### 7. Hardware-Machbarkeit als eigener Schritt

- [ ] Board auswählen und verfügbares SRAM, Flash, FPU und Audio-I/O prüfen.
- [ ] DSP-Core für das konkrete Embeddedziel bauen und mit Audiowandler messen.
- [ ] Zunächst eine Stimme, kurzer Grain-Speicher und reduzierte Resonatorzahl.
- [ ] Bildschirm-/Reglerarbeit unter laufendem Audio messen.
- [ ] Anforderungen an Codec/DAC, CV-/Gate-Eingänge, Pegelanpassung und Stromversorgung separat entwickeln.
- [ ] Bei Bedarf auf dem Desktop vorbereitete Samples und Materialprofile für Hardware exportieren.

Abnahme: Nachgewiesener Echtzeitbetrieb auf dem ausgewählten Board. Desktop-Polyphonie und große Samples sind kein automatisches Hardwareversprechen.

## Bewusst außerhalb des ersten MVP

AU, Rack Extension, CLAP als Pflichtformat, ML-Inferenz, zwei gekoppelte Körper, umfassender Effektbaukasten, externe Audioanregung, Cloud-/Kontofunktionen und identische Desktop-/Hardwarefunktionsumfänge.

## Arbeitsweise für Claude und Codex

1. Beide lesen diesen Plan; einer übernimmt die technische Ausarbeitung, der andere prüft konkrete Entscheidungen und Änderungen.
2. Vor Produktcode `docs/design.md` ausarbeiten: DSP-Schnittstellen, Parameter, Stimme/Gedächtnis, Samplebesitz und Persistenz. Technischen Testplugin-Versuch gesondert als Machbarkeitsprüfung behandeln.
3. Etappe 1 durchführen und den Befund vor Ausbau des Instruments vorlegen.
4. Anschließend die jeweilige Etappe in kleine Implementierungsschritte mit konkreten Dateien, Interfaces und sinnvollen Tests übersetzen.
5. Nicht gleichzeitig dieselben Dateien verändern. Rollen und Dateiverantwortung vor paralleler Arbeit festlegen; vorhandene Änderungen erhalten.
6. Ergebnisse mit Messungen oder konkreten Hosttests belegen. „Build erfolgreich“ bedeutet nicht „in allen DAWs getestet“.
7. Neue Dependencies, Architekturwechsel und Klangentscheidungen dokumentieren. Keine weiteren Plattformen oder Features nebenbei aufnehmen.
8. Keine veröffentlichten Referenzsamples oder fremden Panels ohne geklärte Nutzungsrechte übernehmen.

## Startprompt für die CLI

```text
Lies PLAN.md vollständig. Wir entwickeln einen spielbaren Eurorack-Synthesizer
in Rust: Resonator als Herzstück, granulare Sampleanregung und als bevorzugte,
noch zu validierende Produktidee ein dosierbares Klanggedächtnis.
Ziel: VST3 für macOS, Windows und Linux; persönliche Ziel-DAWs sind Reason
und Ableton. Kein JUCE, AU ist zunächst außerhalb des MVP.

Arbeite zuerst den technischen Entwurf in docs/design.md aus und prüfe die
aktuelle Rust-Pluginanbindung samt Wartung und konkreten Dependencylizenzen.
Plane den kleinen Testplugin-Versuch aus Etappe 1. Halte den DSP-Core von
Plugin/UI getrennt und no_std-fähig. Erfinde keine bestätigte Marktneuheit
oder nicht gemessene Hardwareleistung. Markiere noch nicht getroffene
Entscheidungen und lege sie mit einer Empfehlung vor.

Beginne mit der Ausarbeitung und dem Machbarkeitsnachweis; baue noch nicht
den gesamten Synth. Behandle den zweiten CLI-Agenten als Reviewer und
koordiniere Dateiverantwortung, bevor beide Änderungen durchführen.
```

## Quellen für die Ausarbeitung

- Mensla: https://www.mensla.com/plugins
- Reason VST3/Hostgrenze: https://help.reasonstudios.com/hc/en-us/articles/360019125719-Can-I-use-VSTs-with-Reason
- Ableton auf macOS: https://help.ableton.com/hc/en-us/articles/209068929-Using-AU-and-VST-plug-ins-on-macOS
- NIH-plug inklusive Wartungshinweis/Forklink: https://github.com/robbert-vdh/nih-plug
- Direkte Rust-VST3-Bindings: https://github.com/coupler-rs/vst3-rs
- Aktuelles Steinberg-SDK: https://github.com/steinbergmedia/vst3sdk
- Embedded-Rust RP-Familie: https://github.com/rp-rs/rp-hal
- Pico 2: https://www.raspberrypi.com/products/raspberry-pi-pico-2/
- Mutable Dokumentation: https://pichenettes.github.io/mutable-instruments-documentation/
- Mutable Code/Lizenzhinweise: https://github.com/pichenettes/eurorack
- Reason Grain: https://docs.reasonstudios.com/rackplugin13/grain-sample-manipulator
- After Later Audio: https://afterlateraudio.com/collections/eurorack-modules
- Prism: https://www.native-instruments.com/products/reaktor-prism
- Myth: https://www.tracktion.com/products/myth
