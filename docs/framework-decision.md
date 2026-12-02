# Frameworkentscheidung — Vorabprüfung (Entwurf)

Stand: 2. Oktober 2026. Status: **Vorabprüfung abgeschlossen, Entscheidung offen.** Die endgültige Entscheidung fällt erst nach der Hosttest-Matrix aus `docs/design.md`, Abschnitt 11.3. Dieses Dokument enthält nur Befunde mit Quelle; Bewertungen sind als solche markiert.

Geprüft wurde ausschließlich lesend: Shallow-Clones der Repositories und ein Scratch-Crate außerhalb des Projektordners, mit dem der Dependencybaum aufgelöst wurde. Nichts davon liegt im Projekt.

## 1. Kandidaten und festgeschriebene Revisionen

| Kandidat | Revision | Datum | Anmerkung |
|---|---|---|---|
| nice-plug (Codeberg `RustAudio/nice-plug`) | `e60b5db09d8606c3dc3e93f982847a00bce17325` | 2026-09-14 | Tag `v0.4.2`; auf crates.io als `nice-plug 0.4.2` veröffentlicht |
| `BillyDM/nih-plug` (GitHub) | `e60b5db09d8606c3dc3e93f982847a00bce17325` | 2026-09-14 | **Identischer Commit** wie nice-plug. Beobachtet: gleicher HEAD und gleicher Tag. Es ist beim Prüfungszeitpunkt dasselbe Projekt unter zwei Adressen, nicht zwei konkurrierende Forks. |
| `vst3` (vst3-rs, `coupler-rs/vst3-rs`) | `b2a45f2d40e602eff5a224b41613735388868590` | 2026-03-28 | Crate `vst3 0.3.0`, veröffentlicht 2025-12-07 |
| `robbert-vdh/nih-plug` (Original) | nicht geklont | – | Laut README im Wartungsmodus; nicht mehr Kandidat |

`nice-plug` verlangt Rust ≥ 1.88 (crates.io-Metadaten und Workspace-Manifest). Die lokale Toolchain ist 1.92.0. Die README erwähnt „optional nightly features“; ob unser Weg sie braucht, ist offen.

## 2. Lizenzbefund

Methode: `cargo metadata` über ein Scratch-Crate mit `nice-plug` (Pfadabhängigkeit auf `e60b5db`, `default-features = false`, `features = ["vst3"]`). Aufgelöst wurde plattformübergreifend, der Baum enthält daher auch Windows-Crates.

| Befund | Wert |
|---|---|
| Pakete im aufgelösten Baum (inkl. Scratch-Crate) | 84 |
| Lizenzen | MIT OR Apache-2.0 (überwiegend), MIT, ISC (4), Unlicense/Zlib/BlueOak/0BSD in Doppel- und Mehrfachlizenzen |
| GPL / LGPL / AGPL / MPL | **keine** |
| Nur-Unlicense ohne Alternative | keine (`atomic_float`, `memchr` bieten MIT als Alternative) |
| `vst3-sys` (GPLv3-Bindings des Originals) | **nicht im Baum**; stattdessen `vst3 0.3.0` (MIT OR Apache-2.0) und `com-scrape-types 0.1.1` (MIT OR Apache-2.0) |
| `nice-plug` selbst | ISC (`LICENSE`, `crates/nice-plug`: `license.workspace`) |

Grenzen dieses Befunds:

- Der Baum wurde für die Konfiguration `vst3` ohne Standalone, ohne GUI-Adapter und ohne Editor aufgelöst. Sobald egui, iced oder Slint hinzukommen, muss die Prüfung wiederholt werden.
- Die Angabe stammt aus den SPDX-Feldern der Manifeste. Dateien oder eingebettete Fremdcodes ohne SPDX-Eintrag wurden nicht geprüft. `cargo-deny` ist nicht installiert; die Prüfung wurde mit `cargo metadata` und einem Skript durchgeführt und sollte in der CI mit `cargo-deny` wiederholt werden.
- Das ist keine Rechtsberatung.

### 2.1 Steinberg-Header hinter `vst3`

- `vst3 0.3.0` enthält die **generierten Bindings im Quelltext**; laut `CHANGELOG.md` muss man seit 0.3.0 kein SDK mehr mitbringen. Das Manifest schließt `/vst3sdk` vom Paket aus.
- Der Header-Fork `coupler-rs/vst3_pluginterfaces` (Submodul von vst3-rs) trägt eine `LICENSE.txt` mit Text **„MIT License, Copyright (c) 2025, Steinberg Media Technologies GmbH“**. Das belegt MIT für diese Header; es bestätigt die Angabe aus PLAN.md für diese Quelle.
- Die MIT-Lizenz verlangt, den Copyright- und Lizenzhinweis in Kopien und wesentlichen Teilen beizubehalten. In `src/bindings.rs` des Crates ist **kein Steinberg-Hinweis** enthalten (0 Treffer auf den Lizenztext). Folge für uns: In ein späteres `THIRD_PARTY_NOTICES` gehört der Steinberg-MIT-Hinweis, zusätzlich zu den Hinweisen der Crates.
- Offen: ob Steinbergs „VST® is a trademark of Steinberg“-Kennzeichnungspflichten für ein veröffentlichtes Produkt gelten. Vor einer Veröffentlichung gegen die Steinberg-Hinweise prüfen.

## 3. Bundler und macOS

- Bundler: `cargo xtask bundle <package> --release` (nice-plug-eigene `xtask`/`cargo-nice-plug`). Erzeugt auch VST3-Bundles. Für macOS gibt es `bundle-universal` (lipo aus x86_64 und aarch64).
- Auf macOS führt der Bundler `codesign -f -s -` (ad-hoc) auf dem Bundle aus (`maybe_codesign`). Das deckt die in `design.md` 1.2 genannte Anforderung für lokale Builds ab. Es ist **keine** Signierung für die Verteilung.
- Die README gibt an: „Tested on Linux and Windows, with limited testing on macOS.“ macOS ist unsere einzige lokale Plattform. Das ist ein reales Risiko für den Hostprototyp und wird in der Hosttest-Matrix ausdrücklich beobachtet.
- `bundle-universal` und Cross-Targets (x86_64 auf dem arm64-Mac) benötigen zusätzliche Rust-Targets und damit `rustup`. Das bleibt zurückgestellt (Nutzerentscheidung vom 2. Oktober 2026). Der erste Spike baut nur `aarch64-apple-darwin`.

## 4. Eigenschaften, die für uns relevant sind (Befund, noch nicht im Host verifiziert)

| Eigenschaft | Fundstelle |
|---|---|
| VST3 und CLAP aus einem Plugin-Typ; AU nicht vorhanden | README |
| Feature `assert_process_allocs` zum Erkennen von Allokationen im `process`-Aufruf | `examples/sine/Cargo.toml` |
| Beispiel `sine` (Testton, optional per MIDI) und `poly_mod_synth` (polyphon) | `examples/` |
| MIDI mit Note-Expression, CC, Channel-Pressure, Pitchbend für VST3 | README |
| Optionale sample-genaue Automation für VST3 und CLAP | README (`SAMPLE_ACCURATE_AUTOMATION`) |
| GUI-Adapter: egui, iced; Slint „work in progress“; vizia-plug von Dritten | README |
| Dokumentation zu GUI-Adaptern | README: „none of these options currently have good documentation“ |
| Projektstatus | README: „currently experimental … expect some bugs“ |

## 5. Risiken und offene Fragen

1. **Stabilität der API:** In sechs Wochen erschienen laut crates.io die Versionen 0.2.3 (2026-07-29), 0.3.0 (2026-08-17), 0.4.0 (2026-09-09), 0.4.1 (2026-09-10) und 0.4.2 (2026-09-14). Kleine Zahlen für 0.4.x-Downloads (397 für 0.4.2). Das Projekt ist jung als eigenständiges Projekt, auch wenn es die NIH-plug-Codebasis fortführt. Wir pinnen die Revision exakt.
2. **macOS-Testtiefe** (siehe Abschnitt 3).
3. **Host-Fensterlebenszyklus in Live** (Öffnen/Schließen) ist für keinen Kandidaten verifiziert.
4. **AI-Policy:** Die nice-plug-README verweist auf die AI-Richtlinie der RustAudio-Community (https://rust.audio/community/ai/) für Beiträge. Sie betrifft Beiträge an das Projekt, nicht unsere Nutzung. Wird relevant, falls wir Korrekturen upstream einreichen wollen; vorher lesen.
5. **Alternative `vst3-rs` direkt:** Lizenzlage sauber (MIT OR Apache-2.0), aber ausdrücklich nur unsichere Bindings ohne Abstraktion über die VST3-API (Crate-Doku). Mehr eigene Hostintegration und eigene UI-Einbettung.

## 6. Werkzeuge

| Werkzeug | Stand |
|---|---|
| `pluginval` | Nicht installiert. Laut Projektseite gibt es vorkompilierte Binaries; **arm64-Verfügbarkeit nicht bestätigt**. Aufruf: `pluginval --strictness-level 5 <Pfad>` (Stufe 5 = „lowest level for host compatibility“). Installation erfolgt erst beim Spike. |
| `cargo-deny` | Nicht installiert; für CI-Lizenzprüfung vorgesehen. |
| `jq`, `python3`, `cmake`, `clang`, `xcodebuild`, `codesign`, `lipo` | vorhanden bzw. Teil von Xcode |

## 7. Vorläufige Empfehlung (keine Entscheidung)

`nice-plug` auf der festgeschriebenen Revision `e60b5db` / Version 0.4.2 als erster Spike. Begründung: saubere Lizenzlage nach Befund, `vst3`-Bindings unter MIT/Apache, vorhandenes Beispiel `sine` und MIDI/Parameter-Unterstützung entsprechen dem Spike-Umfang. Rückfall: direkter Spike mit `vst3-rs`, wenn nice-plug in Live nicht lädt oder nicht stabil bleibt.

Die endgültige Entscheidung wird hier mit Hostbeobachtungen und Revision nachgetragen.

## 8. Spike-Befunde `spikes/vst3-nice-plug` (2. Oktober 2026)

Aufbau: `nice-plug =0.4.2` ohne Editor/Standalone/GUI, Feature `assert_process_allocs`; MIDI-Sinus, ein automatisierbarer Parameter, zwei persistierte Felder (`AtomicU32` und `Mutex<Vec<f32>>`, 1 MiB). Details: `spikes/vst3-nice-plug/README.md`.

| Prüfung | Ergebnis |
|---|---|
| Debug- und Release-Build (`rustc` 1.92.0) | erfolgreich; Release-Bundle in ca. 36 s nach dem ersten Download |
| Bundle | `ERGR Spike Nice.vst3`, **arm64**, Signatur `adhoc`, `codesign --verify`: gültig |
| Exportierte Symbole | `GetPluginFactory`, `bundleEntry`, `bundleExit` vorhanden |
| `pluginval` 1.0.4, Stufe 5 (`--skip-gui-tests --validate-in-process`) | **SUCCESS** |
| `pluginval` 1.0.4, Stufe 10 (inkl. Zustandswiederherstellung, Parameter-Fuzzing, Parameter-Thread-Safety, Non-releasing Audio Processing) | **SUCCESS** |
| Nicht gelaufen | Steinbergs `vst3 validator` (Pfad nicht gesetzt, „Skipping“), `auval` (kein AU), GUI-Tests (Spike hat kein Fenster) |
| **Ableton Live 11.3.43** | **Noch nicht getestet.** Die Matrix aus `design.md` 11.3 muss manuell durchgeführt werden. |

`pluginval` 1.0.4 (Release 2024-12-04) ist ein Universal-Binary (x86_64 und arm64) und liegt in `.tools/pluginval/` (nicht versionieren). SHA-256 der heruntergeladenen `pluginval_macOS.zip`: `3c4c533bda0c5059eea3ddaea752d757ee2025041f0f47e6bcb0e87f6082b29f`.

### Beobachtung zu Zustand und Sample (relevant für `design.md` 8)

Nach `setState` ruft der VST3-Wrapper (`wrapper/vst3/inner.rs`, `set_state_inner`) `deserialize_object` auf dem Hauptthread unter `permit_alloc` auf und schreibt persistierte Felder direkt in die `Params`. **Es folgt kein `Plugin::reset()`.** Der Audiothread sieht neue Sampledaten also nur, wenn er sie selbst abholt. Der Spike nutzt dafür `try_lock` pro Block; für das echte Sample ist das nicht gut genug (siehe `design.md` 8.1: lock-freie Übergabe, `Arc<[f32]>`, Freigabe außerhalb des Audiopfads). Die Persistierung selbst (Serialisierung des Blobs, Recall) wird von `pluginval` Stufe 10 bestätigt; die Auswirkung auf Zustandsgröße und Speicherzeit großer Samples ist nicht gemessen. Das Feature `zstd` (komprimierter Zustand) existiert; Abwärtskompatibilität: einmal aktiviert, nicht rückgängig zu machen.

### 8.1 Erster Live-Versuch (2. Oktober 2026): Plugin nicht sichtbar

1. Zuerst lag das Bundle ohne Ordner `ERGR Spike Nice.vst3` im VST3-Ordner (nur `Contents/`). Nach der Korrektur wurde es vom Scanner geprüft (Eintrag 16:54:29 in `PluginScanner.txt`).
2. **Ursache für das weiter fehlende Plugin:** Live 11.3.43 läuft auf diesem M1-Mac unter **Rosetta (x86-64)**. `Log.txt` meldet bei jedem Start `Init: OS: 'macOS 14.7.0 (23H124), Arch:x86-64'`, der Scanner ebenso. Der Scanner lehnt das arm64-only-Bundle ab: *„couldn’t be loaded because it doesn’t contain a version for the current architecture“*.
3. Folge: Eine arm64-only-Build ist für Live in dieser Konfiguration unbrauchbar. Möglichkeiten: Live nativ starten (Rosetta-Option in „Informationen“ der App abwählen; setzt voraus, dass die installierten Drittplugins arm64 unterstützen) oder ein **Universal-Bundle** (`bundle-universal`, braucht den Rust-Target `x86_64-apple-darwin` und damit `rustup`).

### 8.2 Zweiter Live-Versuch (nativ, ohne Rosetta)

Belegt durch `Log.txt` und `PluginScanner.txt` (Live 11.3.43):

| Zeit | Beobachtung |
|---|---|
| 16:59:45 | Live startet mit `Arch:arm64` (Rosetta-Option abgewählt) |
| 16:59:53 | Scanner: `VST3: found: ERGR Spike Nice`, `sdkVersion: VST 3.6.14`, Kategorie `Instrument\|Synth` |
| 17:00:10 | `plugin processor successfully loaded`, `parameter count is 2`, `VST3: Created: ERGR Spike Nice`; keine Fehler oder Exceptions danach im Log |

Damit gilt für Matrixpunkt 1 (Scan) und 2 (Laden): **bestanden, nativ arm64**. Die Parameterzahl 2 entspricht `Gain` und `Recall Probe`. Die Punkte 2 (Ton/Tonhöhe), 3 (Automation), 4 (Speichern/Wiederöffnen mit Recall-Probe), 5, 6 und 7 sind nicht aus Logs ableitbar und stehen bis zur Rückmeldung des Nutzers als **offen**.

Konsequenz für Live unter Rosetta: Ein arm64-only-Bundle funktioniert dort nicht. Ein Universal-Bundle ist nicht gebaut; `rustup` ist weiter nicht installiert. Eine Entscheidung dazu wird bei Bedarf getrennt getroffen.

### 8.3 Rückmeldung des Nutzers zur Matrix (Live 11.3.43, nativ arm64)

Vom Nutzer berichtet, nicht aus Logs belegt:

| Punkt | Bericht | Status |
|---|---|---|
| Ton bei MIDI-Noten, Knackser | vorhanden, keine Knackser | bestanden |
| Tonhöhe | Erste Messung per Spektrumanzeige: „300 Hz“ (zu grobe Auflösung). Nachmessung mit Tuner: MIDI-Note A3 (Live-Bezeichnung) = **440 Hz** | bestanden |
| Automation `Gain` | passt | bestanden |
| Samplerate-Wechsel | stabil | bestanden |
| Recall-Probe nach Speichern/Neuöffnen | spielt den letzten Ton, klingt als Sinus | `last_note` und 1-MiB-Blob wiederhergestellt: bestanden |
| Duplizieren/Löschen/Rückgängig | „alles funktioniert wie beschrieben“ | bestanden (pauschale Angabe) |
| Fensterlebenszyklus | nicht geprüft (Spike hat kein Fenster) | offen |

## 9. Entscheidungsvorschlag E1 (zur Freigabe)

**Vorschlag:** `nice-plug` Version **0.4.2**, Revision `e60b5db09d8606c3dc3e93f982847a00bce17325`, als Pluginframework für Etappe 2 ff. Status: **Vorschlag, bis der Nutzer freigibt.**

Belege:

- Lizenz: kein GPL/LGPL/AGPL im aufgelösten Baum (84 Pakete), `vst3 0.3.0` unter MIT OR Apache-2.0 (Abschnitt 2).
- Build: Debug und Release mit `rustc` 1.92.0, Bundle arm64, ad-hoc signiert (Abschnitt 8).
- `pluginval` 1.0.4: Stufe 5 und Stufe 10 bestanden (Abschnitt 8).
- Ableton Live 11.3.43, nativ arm64: Scan, Laden, MIDI-Ton, Tonhöhe (A3 = 440 Hz im Tuner), Automation, Samplerate-Wechsel, Projekt-Recall inklusive 1-MiB-Blob, Duplizieren/Löschen/Rückgängig (Abschnitte 8.2, 8.3).

Einschränkungen, die zur Entscheidung gehören:

1. **Live unter Rosetta:** arm64-only-Bundle wird abgelehnt. Gilt hier nur bei aktivierter Rosetta-Option. Universal-Bundle ungetestet, `rustup` nicht installiert.
2. **Fensterlebenszyklus ungeprüft.** Der Spike hat keine Oberfläche. Das ist der größte offene Punkt für das Framework, weil die GUI-Adapter laut README „none of these options currently have good documentation“.
3. **Reifegrad:** README „experimental“ und auf macOS „limited testing“; fünf Versionen seit 2026-07-29. Revision bleibt exakt gepinnt (`=0.4.2`).
4. **Nicht geprüft:** Windows und Linux, Reason (entfallen), Steinbergs `vst3 validator`, Messung der Zustandsgröße großer Samples.
5. **Rückfall:** direkter Spike mit `vst3-rs`, falls das GUI-Fenster in Live nicht stabil öffnet und schließt.

Empfohlener Folgeschritt vor Festschreibung: minimales egui-Fenster im Spike und Prüfpunkt 6 der Matrix (mehrfach öffnen/schließen). Fällt der durch, wird E1 neu bewertet.

## 10. Spike Schritt 2: egui-Fenster (2. Oktober 2026)

### 10.1 Toolchain

- `egui 0.36.1` und die Adapter-Crates verlangen **rustc ≥ 1.95** (`cargo` brach mit „rustc 1.92.0 is not supported“ ab). Homebrews `rust` hatte für macOS 14 keine fertige Flasche (`bottle: False`, 1.99.0); ein Upgrade hätte `rust` aus dem Quelltext gebaut und wurde nach gut zehn Minuten abgebrochen.
- Der abgebrochene `brew upgrade rust` hatte dabei `z3` auf 5.1.0 gehoben und den Link `opt/z3` umgesetzt, wodurch `rustc` 1.92.0 nicht mehr startete (`libz3.4.15.dylib` fehlte für `llvm 21.1.8`). Reparatur: `opt/z3` zeigt wieder auf `z3/4.15.4`. Übrig geblieben: `z3 5.1.0`, `expat 2.8.5`, `readline 8.3.6` neben den alten Versionen. Das ist keine saubere Endlösung; ein späteres `brew upgrade llvm` stellt sie her.
- `rustup 1.29.1` per `brew install rustup` (Flasche vorhanden, keg-only, nicht im `PATH`). `brew postinstall rustup` meldet „did not complete successfully“, hat aber vorher `stable` (rustc 1.99.0) nach `~/.rustup` installiert; `rustup` funktioniert. Ursache der Meldung nicht untersucht.
- Der Spike pinnt per `rust-toolchain.toml` **1.99.0** (`profile = "minimal"`). Builds im Spike: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH`. Die Homebrew-`rustc` 1.92.0 bleibt für alle anderen Projekte unverändert.

### 10.2 Lizenzen des erweiterten Baums

`cargo metadata --filter-platform aarch64-apple-darwin`: **168 Pakete** (die frühere Zahl 84 war plattformübergreifend, ohne GUI; nicht direkt vergleichbar). Kein reines GPL/LGPL/AGPL/MPL. Auffällig:

| Paket | Lizenz | Konsequenz |
|---|---|---|
| `epaint_default_fonts 0.36.2` | `(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0` | Schriften sind im Binary eingebettet. Lizenztexte (OFL-1.1, Ubuntu Font License) gehören in `THIRD_PARTY_NOTICES`. Ohne das Feature `default_fonts` entfielen sie, dann braucht die UI eigene Schriften. |
| `self_cell 1.3.0` | `Apache-2.0 OR GPL-2.0-only` | Wir wählen Apache-2.0. |

Grenzen wie in Abschnitt 2: SPDX-Felder, kein `cargo-deny`, keine Rechtsberatung.

### 10.3 Ergebnisse (noch nicht im Host)

| Prüfung | Ergebnis |
|---|---|
| Debug-Build, Release-Bundle (`rustc` 1.99.0) | erfolgreich; Bundle 4,7 MB, arm64, Signatur gültig |
| `pluginval` 1.0.4 Stufe 5, mit GUI-Tests (Editor, „Open editor whilst processing“, „Editor Automation“) | **SUCCESS** |
| `pluginval` 1.0.4 Stufe 10, mit GUI-Tests | **SUCCESS** |
| Fenster in **Ableton Live** (mehrfach öffnen/schließen, Speichern mit offenem Fenster, Duplizieren/Löschen) | **noch nicht getestet** |

### 10.4 Live-Test des Fensters (Nutzerbericht, Live 11.3.43 nativ arm64)

| Prüfung | Bericht |
|---|---|
| Fenster mehrfach öffnen und schließen | stabil |
| Automation (`Gain`) | läuft |
| Projekt-Recall (Speichern, Neuöffnen) | läuft |
| Gesamtbild | „alles ok“ |

Nicht einzeln berichtet: Duplizieren/Löschen mit offenem Fenster, Skalierung/HiDPI, Verhalten unter Rosetta. Die Angaben stammen vom Nutzer, nicht aus Logs.

## 11. Entscheidung E1: festgeschrieben (2. Oktober 2026)

**Pluginframework: `nice-plug` 0.4.2, Revision `e60b5db09d8606c3dc3e93f982847a00bce17325`, mit `nice-plug-egui 0.5.1` / `egui 0.36.1` als Kandidat für die Oberfläche.** Die in Abschnitt 9 genannte Bedingung (Fenstertest in Live) ist erfüllt. Rückfall `vst3-rs` direkt wird nicht weiterverfolgt, solange sich nichts Gegenteiliges zeigt.

Belegt: Lizenzbefund (Abschnitte 2, 10.2), `pluginval` Stufe 5 und 10 mit Editor-Tests, Live-Matrix inkl. Fenster (Abschnitte 8.2, 8.3, 10.4).

**Nicht belegt und damit weiter offen:**

1. Windows und Linux: kein Build, kein Laufzeittest (keine Targets/CI; Nutzerentscheidung).
2. Live unter Rosetta: braucht Universal-Bundle (`x86_64-apple-darwin` per `rustup target add`), ungebaut.
3. Reason: entfällt als Ziel.
4. HiDPI-Skalierung, Fenstergröße/Resize, Eingabe (Tastatur, Texteingabe) in Live.
5. Steinbergs `vst3 validator`.
6. API-Stabilität von nice-plug: sechs Versionen seit 2026-07-29; Revision bleibt exakt gepinnt, Updates nur bewusst.
7. Die eigene UI-Auswahl (egui oder Alternative) ist **nicht** entschieden; egui wurde nur als funktionierender Hostprototyp belegt (PLAN.md: UI-Framework erst nach Hostprototyp wählen, Kriterien in Etappe 6).

**Abnahme Etappe 1 (PLAN.md):** „Ein reproduzierbar gebautes Testplugin funktioniert in beiden persönlichen Ziel-DAWs. Weitere Plattformen haben mindestens einen erfolgreichen Build.“ Stand: Ableton Live bestanden; Reason durch Nutzerentscheidung entfallen; weitere Plattformen (Windows/Linux) **nicht erreicht**, da Targets zurückgestellt sind. Etappe 1 ist damit für die lokale Plattform abgenommen, für die Plattformbedingung offen.

## 12. Plugin-Update 1 (3. Oktober 2026)

Das echte Plugin `ergr_plugin` (Resonator und Grains, monophon) steht auf demselben Framework wie der Spike: `nice-plug =0.4.2`, `nice-plug-egui =0.5.1`, `egui =0.36.1`, `nice-plug-xtask =0.1.1` (E1 unverändert). Der Abhängigkeitsbaum des Plugins hat rund 150 Pakete (Referenz 150), kein GPL/LGPL/AGPL/MPL; auffällig sind `epaint_default_fonts` (OFL-1.1 und Ubuntu Font License) und `self_cell` (Apache-2.0 OR GPL-2.0-only, Apache-2.0 gewählt). Das Release- und das Debug-Bundle bestehen `pluginval` Stufe 10 inklusive Editor-Tests. Details und die Live-Matrix: `docs/validation.md`. Keine neue Abhängigkeit gegenüber dem Spike; Universal-Bundle, Windows und Linux bleiben ungeprüft.
