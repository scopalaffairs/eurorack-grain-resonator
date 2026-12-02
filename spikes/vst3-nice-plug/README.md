# Spike: VST3 mit nice-plug (WEGWERF-CODE)

Etappe 1, `docs/design.md` Abschnitt 11. Dieser Code ist eine Machbarkeitsprüfung und wird nicht in den späteren Workspace übernommen. Kein Klangkern, kein Panel; nur ein minimales Testfenster.

Gepinnt: `nice-plug =0.4.2` (Revision `e60b5db09d8606c3dc3e93f982847a00bce17325`), `nice-plug-egui =0.5.1`, `egui =0.36.1`, `nice-plug-xtask =0.1.1`, Rust **1.99.0** (`rust-toolchain.toml`), macOS arm64.

## Was das Plugin tut

- MIDI-Instrument, ein Sinus, monophon, Stereoausgang. Fenster (egui, 320×180) mit `Gain`-Regler, `Recall Probe`-Schalter und Anzeige der letzten Note.
- Parameter `Gain` (automatisierbar, −30…0 dB) und `Recall Probe` (Schalter).
- Persistiert: `last_note` (zuletzt gespielte Note) und `blob` (1 MiB `f32`, Stellvertreter für Sampledaten).
- **Recall-Probe:** `Recall Probe` an erzeugt einen Dauerton auf `last_note`. Klingt er nach Neuladen auf der zuletzt gespielten Note (Standard wäre C2 / MIDI 48), ist `last_note` wiederhergestellt. Klingt er als Sinus, ist der Blob intakt; ein fehlender oder beschädigter Blob klingt rau (Rechteck).

## Bauen

```sh
cd spikes/vst3-nice-plug
export PATH=/opt/homebrew/opt/rustup/bin:$PATH   # rustup ist keg-only; sonst greift Homebrews rustc 1.92.0 (zu alt für egui)
cargo xtask bundle spike_nice --release      # Bundle: target/bundled/ERGR Spike Nice.vst3
cargo build                                  # Debug-Build; assert_process_allocs schlägt bei Allokation in process() an
```

Das Bundle ist arm64, ad-hoc signiert (vom Bundler).

## Prüfen

```sh
../../.tools/pluginval/pluginval.app/Contents/MacOS/pluginval \
  --strictness-level 5 --skip-gui-tests --validate-in-process \
  "target/bundled/ERGR Spike Nice.vst3"
```

Ergebnisse stehen in `docs/framework-decision.md`, Abschnitt 8. `pluginval` ersetzt die Tests in Ableton Live nicht.

## Manueller Hosttest in Ableton Live 11.3.43

Matrix aus `docs/design.md`, Abschnitt 11.3. Installation (nur für den Test):

```sh
cp -R "target/bundled/ERGR Spike Nice.vst3" ~/Library/Audio/Plug-Ins/VST3/
```

Danach in Live: Einstellungen → Plug-Ins → VST3-Systemordner aktivieren, neu scannen. Entfernen nach dem Test: die kopierte Datei löschen.
