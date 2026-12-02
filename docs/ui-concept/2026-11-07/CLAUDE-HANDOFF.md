# Übergabe an Claude

Diese Dateien sind ein Interface-Entwurf für das bestehende Rust-Plugin. Der Synth selbst wurde dafür nicht umgebaut.

Öffne zuerst [index.html](index.html). Die Regler lassen sich ziehen, die Matrix lässt sich umschalten und der Button Patchbay öffnet die Kabelansicht. Unter dem Instrument kannst du zwischen Petrol und Graphit wechseln. „Größe“ im Kopf wechselt zwischen 100 und 90 Prozent. Das Modell erzeugt kein Audio.

Die Bilder zeigen die Referenzgröße von 1400 × 840 logischen Pixeln und werden mit doppelter Pixeldichte ausgegeben. [compact.png](compact.png) zeigt die vorgeschlagene kompakte Startgröße von 1260 × 756.

Nach der Designfreigabe kann der folgende Auftrag an Claude gehen:

> Setze den freigegebenen Interface-Entwurf für Eurorack Grain Resonator um. Lies die geltenden AGENTS.md-Regeln, dann `docs/superpowers/specs/2026-11-07-grain-resonator-interface-design.md` und die Ansichten in `docs/ui-concept/2026-11-07/`. Der Entwurf empfiehlt Petrol. Prüfe vor Änderungen den aktuellen Branch und laufende Arbeiten. Erstelle zuerst mit `superpowers:writing-plans` den Implementierungsplan für diesen Entwurf. Implementiere danach die native Oberfläche in Rust und egui. Das HTML ist eine visuelle Referenz, keine Webview-Vorlage. Erhalte Parameter-IDs, Klangverhalten, Presetformat, Routingbits und die Grenzen des Audiothreads. Bilde dieselben 15 Audioverbindungen in beiden Matrizen und als Kabel ab. Prüfe Lesbarkeit, Automation, Presets und Fensterverhalten im tatsächlichen Host. Behandle Graphit als Vergleich, nicht als zusätzliche zu implementierende Theme-Funktion. Installiere oder ersetze kein Plugin im Host ohne einen entsprechenden Auftrag.

## Was die Dateien enthalten

- `index.html`: eigenständiges interaktives Modell ohne Bibliotheken oder Netzwerkzugriffe.
- `instrument.png` und `instrument.svg`: empfohlene petrolblaue Instrumentansicht.
- `patchbay.png` und `patchbay.svg`: vorgeschlagene Kabelansicht mit vollständiger Matrix.
- `graphite.png` und `graphite.svg`: alternative Farbwirkung zum Vergleich.
- `compact.png` und `compact.svg`: dieselbe Front bei 90 Prozent Größe.
- `render.mjs`: wiederholbares Rendern und einfache Prüfungen am Modell.
- `verification.json`: Ergebnisse der letzten Modellprüfung. Kein Nachweis für das native Plugin.

## Erneut rendern

Voraussetzung ist Node mit eingebautem WebSocket und eine isolierte Chrome-Instanz. Es werden keine npm-Pakete benötigt. Beispiel für den vorhandenen Mac:

```sh
'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome' --headless --disable-gpu --disable-background-networking --disable-component-update --no-first-run --no-default-browser-check --disable-sync --disable-extensions --hide-scrollbars --remote-debugging-port=0 --user-data-dir=/private/tmp/ergr-interface-concept-cdp about:blank
```

Danach in einem zweiten Terminal:

```sh
node docs/ui-concept/2026-11-07/render.mjs /private/tmp/ergr-interface-concept-cdp
```

Das Skript steuert nur die isolierte Instanz, prüft das Modell, schreibt die Ansichten neu und schließt diese Chrome-Instanz. Es öffnet keine Nutzerprofile und verändert keine Plugin-Dateien.
