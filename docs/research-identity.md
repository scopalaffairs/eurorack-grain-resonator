# Recherche zur Produktidentität (4. Oktober 2026)

Anlass: Nach der Hörprobe von Etappe 4 fragt der Nutzer, ob es ein Alleinstellungsmerkmal gibt, das es so noch nicht gibt, bevor Oszillatoren, LFO und Sample-and-Hold nachgebaut werden. Dieses Dokument sammelt, was der Markt schon kann (mit Quellen), was unser Plugin ausmacht, und welche Kandidaten sich lohnen zu prüfen. **Es belegt keine Einzigartigkeit.** „Nicht gefunden“ heißt hier: auf den abgerufenen Seiten nicht erwähnt, nicht: nicht vorhanden. Neuheit lässt sich nur durch einen Wettbewerbsvergleich mit eigenem Ausprobieren stützen, und selbst dann nicht beweisen.

## 1. Was der Markt schon kann

Stand der Websuche vom 4. Oktober 2026; die Beschreibungen geben Hersteller- und Testseiten wieder, nicht eigenes Ausprobieren. Zeilen mit „Suchtreffer“ beruhen nur auf der Zusammenfassung eines Suchergebnisses und sind nicht auf der Herstellerseite geprüft; Tela und Polarity Res habe ich dagegen auf der Seite selbst nachgelesen.

| Fähigkeit | Wer | Quelle |
|---|---|---|
| Granulare Anregung eines modalen Resonators | Fors Tela (Impuls und „Grain“: Kratzen, Streichen, Blasen in die Modalbank; 16 Stimmen, sechs LFOs, MPE) | [fors.fm/tela](https://fors.fm/tela) |
| Modalbank mit granularer Anregung, Kollision, Samples als Anreger | Arturia Pigments 6 (Modal Engine; Granular-Engine für Samples getrennt) | [Synth Anatomy](https://synthanatomy.com/2025/01/arturia-pigments-6-review-and-sound-demo-a-deep-dive-into-physical-modeling-synthesis-and-filtering.html) |
| Granulare Sampler mit Position, Scan, Tonhöhenquantisierung auf Skalen und Akkorde | Audio Damage Quanta 2, Minimal Audio Lucid, Imaginando GRFX, Cherry Audio | [Quanta 2](https://www.audiodamage.com/products/ad055-quanta-2), [Lucid](https://mixdownmag.com.au/reviews/review-minimal-audio-lucid-granular-effect/) |
| Granular plus Waveguide-Resonator je Stimme | Modular Samples „Oi, Grandad!“ | [KVR](https://www.kvraudio.com/product/oi-grandad-by-modular-samples) |
| Spektrum eines Audiosignals „lernen“ (Spitzen werden Resonatorbänder), spielbar per Tastatur und MPE; das gelernte Spektrum ist statisch | Polarity Res (gratis) | [Polarity](https://polarity.me/posts/polarity-music/2026-08-14-polarity-res-spectral-resonator-free-plugin-update-guide/) |
| Resonanzen aus einer Audiodatei extrahieren und modal synthetisieren | Melda MSoundFactory (nur aus der Websuche, Herstellerseite nicht geprüft) | Suchtreffer, Liste: [MusicRadar](https://www.musicradar.com/news/alternative-synths) |
| Sample in tausende Spektralwellen zerlegen und über die Tastatur verteilen | Klevgrand Tomofon (nur aus der Websuche, Herstellerseite nicht geprüft) | Suchtreffer |
| Modale Resonatorbänke und Filter | Tritik Moodal, Polyverse Supermodal, NI Reaktor Prism, Mutable Rings (Softube) | [Moodal](https://www.tritik.com/product/moodal/), [Rings](https://www.softube.com/us/plug-ins/mutable-instruments-rings) |
| Puffer mit Freeze und Feedback über das eingehende Audio | Mutable Clouds (Softube) | [Clouds-Handbuch](https://www.softube.com/us/user-manuals/mutable-instruments-clouds) |
| Selbstresonierende Rückführung, die man „spielt“ | MYON (nur aus der Websuche, Herstellerseite nicht geprüft) | Suchtreffer |
| Hybrid-FM-Synth mit Karplus-Strong-Kammfilter, vier LFOs (Mensla MS-4, die Vorlage aus PLAN.md) | Mensla | [MS-4](https://mensla.com/plugins/ms-4) |

**Folgerung:** Jede unserer Zutaten (granulare Anregung eines Resonators, Puffer mit Rückführung, Resonator aus einem Sample) gibt es für sich oder in Paaren. Die Technik allein ist kein Alleinstellungsmerkmal. Ein Unterschied müsste in der **Kombination**, im **Zusammenspiel** oder in der **Bedienung** liegen.

## 2. Was wir haben und was uns fehlt

Gebaut und gemessen (Stand `main`, 264 Tests): Modalresonator mit 32 Moden und Materialkontinuum, Impuls und Rauschen, Sample-Grains als Anregung, Klanggedächtnis (Ring, Gedächtnis-Grains, Order, Freeze, Clear), VST3 in Ableton, egui-Fenster. Kosten: etwa 460 ns pro Sample im ungünstigsten Fall, rund 2 % eines Kerns pro Stimme (nur dieser Rechner).

Hörbefunde des Nutzers (4. Oktober 2026, siehe `docs/validation.md`):
- Material verändert das Timbre sehr stark.
- Die Samples klingen im Mischmodus kaum verschieden; Position wirkt wenig; Jitter und Rate sind gut spürbar (man spürt das Grain).
- Memory, Order und Freeze sind mit Sample-Grains kaum hörbar (Messung: −3 bis −15 dB gegenüber dem Signal; bei Impulsanregung dagegen etwa 0 dB).
- Die Dateien im Sample-Ordner sind die Preset-Renderings aus Etappe 2 (Resonatorklänge, schmalbandig), also schon vom Resonator geformt. Das erklärt „klingen ähnlich“ und „48 und 96 kHz klingen gleich“ besser als jede Plugin-Eigenschaft.
- Wünsche: weitere Quellen (Säge, Dreieck), LFO, Sample-and-Hold, Ein- und Ausgang, ein Bildschirm nach dem Vorbild von Mensla; das Plugin soll leicht bleiben.

Lücke, die der Nutzer beschreibt, in eigenen Worten: Das **Sample prägt den Klang zu wenig.** Der Resonator macht aus jeder Anregung denselben Körper.

## 3. Mindmap

```text
Eurorack Grain Resonator: Wodurch klingt es nicht wie alle anderen?
│
├─ Körper (Resonator)
│   ├─ Physikalische Tabellen: Material harmonisch → Stab/Platte → metallisch  [haben wir]
│   ├─ Körper aus einem Sample  ← K1 „Sample als Körper“
│   │     ├─ statisch (Spitzen lernen)          [Polarity Res, MSoundFactory: vorhanden]
│   │     └─ zeitlich veränderlich, Position scannt den Körper   ← K2 „scannbarer Körper“
│   ├─ Zwei Resonatoren gekoppelt (mitschwingend)  ← K6        [Rings: ähnlich vorhanden]
│   └─ Material-Kontinuum bis hin zum Sample („Material“ 1 = dein Sample)  ← K3
│
├─ Anregung
│   ├─ Impuls, Rauschen, Grains aus Sample          [haben wir; Tela, Pigments ähnlich]
│   ├─ Oszillatoren (Säge, Dreieck, ...)            [Wunsch; Standardtechnik]
│   └─ Anregung aus Sample A, Körper aus Sample B (Kreuzsynthese)  ← K4
│
├─ Zeit / Gedächtnis
│   ├─ Audio-Ring mit Rückführung                   [haben wir; Clouds/Myon ähnlich]
│   ├─ Gedächtnis der Hände: vergangene Noten klingen als „Geister“ mit  ← K7
│   └─ Harmonie-Bindung: Grains rasten auf gehaltene Akkorde  ← K5  [Lucid/Quanta: ähnlich]
│
├─ Modulation: LFO, S&H, Hüllkurve                   [Standard; Tela hat sechs LFOs]
│
├─ Oberfläche
│   ├─ Bildschirm aus echter DSP-Telemetrie (Moden, Grains, Gedächtnisring)  ← K8
│   └─ Signalflussanzeige im Stil von Mensla (keine Kopie des Panels)
│
└─ Randbedingungen: leicht (≈2 % Kern je Stimme), alles automatisierbar, kein Audio-Thread-Risiko,
   Sampleanalyse nur im Hintergrund, Windows/Linux ungeprüft
```

## 4. Kandidaten und Bewertung

Neuheit: Aussage zu den gefundenen Seiten, nicht zur Welt. Aufwand: grobe Größenordnung in Etappen. „Hörbar“: ob der Effekt nach unserer Erfahrung (Memory!) im Mischmodus durchkommt.

| Nr. | Idee | Neuheit (laut Suche) | Hörbar? | Aufwand | Risiko |
|---|---|---|---|---|---|
| K1 | **Sample als Körper**: Hintergrundanalyse macht aus dem Sample 32 Moden (Frequenz, Gewicht, Abklingzeit), die Tastatur transponiert sie | niedrig: Polarity Res, MSoundFactory, Tomofon machen Verwandtes | hoch: der Klang folgt dem Sample | mittel (Analyse + Modenquelle statt Tabelle) | Analysequalität bei Rauschen und Gesprochenem |
| K2 | **Scannbarer Körper**: Die Moden werden aus dem Spektrum an der Scanposition gelesen und ändern sich, wenn Position oder Scan wandern; Grains aus derselben Stelle regen an | **nicht gefunden** (Polarity: statisch; Pigments und Quanta: Scan nur für Grains) | hoch und bewegt | hoch (Analyse in Zeitfenstern, Modenverfolgung, stetiges Umschalten) | Spurwechsel der Moden klingt nach Zischen, wenn schlecht gelöst |
| K3 | **Material bis zum Sample**: Der vorhandene Regler „Material“ läuft zusätzlich zur Sample-Hülle; 0 bis 1 physikalisch, am Ende der eigene Körper | nicht gefunden | hoch; entschärft die Kritik „Material zu stark“ durch einen vertrauten Regler | gering, wenn K1 steht | gering |
| K4 | **Kreuzsynthese**: Anregung aus Sample A, Körper aus Sample B | niedrig (Polarity: Körper gelernt, Anregung Rauschen oder extern) | hoch | gering bis mittel nach K1 | gering |
| K5 | **Harmonie-Bindung**: Gedächtnis-Grains und Sample-Grains rasten auf die gehaltenen Noten | niedrig (Lucid, Quanta, GRFX) | mittel | mittel | Kollision mit Mono-Stimme |
| K6 | Gekoppelte Resonatoren (mitschwingende Saiten) | niedrig (Rings) | mittel | mittel bis hoch | CPU |
| K7 | **Gedächtnis der Hände**: Vergangene Noten klingen leise als Geister weiter (Zustand der Moden, nicht Audio) | nicht gefunden | mittel; setzt Mehrstimmigkeit voraus | mittel | unklar, ob gewünscht |
| K8 | **Bildschirm aus echter Telemetrie**: Moden als Balken, Grains als Teilchen, Gedächtnisring als Wellenform | nicht gefunden (Optik, nicht Klang) | sichtbar, nicht hörbar | mittel (Etappe 6) | Aufwand egui |
| K9 | Oszillatoren, LFO, Sample-and-Hold | gar nicht neu | hoch, aber Standard | mittel | gering |

**Einschätzung (meine, nicht bewiesen):** K2, getragen von K1 und K3, ist der einzige Kandidat, der unsere beiden Besonderheiten (Resonator und Samplegrains) an derselben Stelle verbindet: Das Sample wäre **Hammer und Körper zugleich**, und ein Regler (Position) bewegt beides durch das Leben des Samples. Er beantwortet direkt die Kritik des Nutzers (Samples klingen gleich). K8 macht das sichtbar und passt zur Mensla-Vorlage. Der Rest ist Standard oder bekannt.

## 5. Billige Versuche vor dem Bau

Kein Plugin-Code, nur Renderer und ein Wegwerf-Werkzeug; Ziel ist ein Hörurteil, kein Produkt:

1. **V1, Körper aus Sample (statisch):** Analysewerkzeug (Rust, Wegwerf) liest eine WAV-Datei, nimmt ein Spektrum, wählt 32 Spitzen (Frequenz, Gewicht, Abklingzeit), und der Renderer spielt sie mit dem vorhandenen Resonator (Impuls, ein paar Noten). Frage an den Nutzer: **Klingen drei verschiedene Samples jetzt hörbar verschieden und erkennbar nach ihrem Sample?** Wenn nein, ist K1 und damit K2 erledigt, bevor Code im Plugin steht.
2. **V2, scannbar:** Dasselbe in Zeitfenstern; der Körper wird alle 100 ms aus einer anderen Stelle gelesen. Frage: **Klingt das Wandern durch das Sample lebendig, oder zischt und springt es?**
3. **V3, Material bis zum Sample:** Überblendung zwischen Materialtabelle und Sample-Körper. Frage: **Ist ein Regler von „Metall“ bis „mein Sample“ stimmig?**
4. Eigene Quellen für die Hörversuche: Die Dateien im Sample-Ordner sind schon Resonatorklänge; für V1 bis V3 braucht es echtes Ausgangsmaterial (Perkussiv, Stimme, Geräusch). Eigene oder rechtlich freie Aufnahmen des Nutzers; sonst bleiben die Synthesesamples (Rauschen, Klick, Sinus).

Abbruchkriterien: Klingen die Ergebnisse nach V1 wie „immer derselbe Ton“, wird K1 verworfen. Zischt V2, wird nur K3 weiterverfolgt.

## 6. Offene Fragen an den Nutzer

- Welche eigenen Aufnahmen (Perkussiv, Stimme, Geräusch) darf ich für die Hörversuche benutzen?
- Soll der Bildschirm (K8) vor oder nach der Klangentscheidung kommen?
- Wie wichtig ist Mehrstimmigkeit gegenüber der Klangidee?

## Quellen

- Fors Tela: https://fors.fm/tela
- Polarity Res: https://polarity.me/posts/polarity-music/2026-08-14-polarity-res-spectral-resonator-free-plugin-update-guide/
- Audio Damage Quanta 2: https://www.audiodamage.com/products/ad055-quanta-2
- Minimal Audio Lucid (Test): https://mixdownmag.com.au/reviews/review-minimal-audio-lucid-granular-effect/
- Modular Samples Oi, Grandad!: https://www.kvraudio.com/product/oi-grandad-by-modular-samples
- Tritik Moodal: https://www.tritik.com/product/moodal/
- Mutable Rings (Softube): https://www.softube.com/us/plug-ins/mutable-instruments-rings
- Mutable Clouds (Softube-Handbuch): https://www.softube.com/us/user-manuals/mutable-instruments-clouds
- Arturia Pigments 6 (Synth Anatomy): https://synthanatomy.com/2025/01/arturia-pigments-6-review-and-sound-demo-a-deep-dive-into-physical-modeling-synthesis-and-filtering.html
- Mensla MS-4: https://mensla.com/plugins/ms-4
- MusicRadar, alternative Synths (Suchtreffer zu MSoundFactory und Reaktor Prism): https://www.musicradar.com/news/alternative-synths

## 7. Entscheidung des Nutzers (4. November 2026)

Der Nutzer löst die Frage nach dem Alleinstellungsmerkmal vorerst auf: Wir orientieren uns an Mutable Elements und Rings, After Later und ähnlichen Synths und dürfen Ideen und Common Sense übernehmen. Eine eigene künstlerische Haltung in einem neuen Gebiet ist schwer und kommt später. K1 bis K3 sind damit zurückgestellt, nicht verworfen; die Hörversuche V1 bis V3 sind nicht mehr Voraussetzung für den Bau.

Zur offenen Frage in Abschnitt 6: Der Bildschirm kommt vor der Klangentscheidung, als Signalweg-Leiste mit Routing-Matrix und als Oszilloskop. Der Entwurf steht in `docs/design.md`, Abschnitt 18. Zu Mehrstimmigkeit und eigenen Aufnahmen gibt es noch keine Antwort.
