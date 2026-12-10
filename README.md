# Eurorack Grain Resonator

A playable software synthesizer in Eurorack style, written in Rust. Grains cut from a sample excite a resonator that is tuned by MIDI. A memory path records the resonator output into a short buffer and feeds grains from that buffer back into the resonator, so a single note can grow into a texture.

![Eurorack Grain Resonator in Ableton Live](docs/screenshot.jpg)

```text
Sample → grain excitation → resonator → output
                               │          │
                               └─ memory grains ← short sound buffer
```

**Status: 0.1 preview.** VST3 for macOS on Apple Silicon (arm64) only. Expect rough edges.

## Modules

- **Exciter:** impulse and noise burst (noise level, decay, sustain)
- **Oscillator:** simple waveform source, can feed the resonator
- **Grains:** position, size, density, jitter, rate, key follow and root note. The source is a synthesized signal (noise, click, sine) or a WAV file from the samples folder.
- **Memory:** amount, order (how closely the fed-back texture follows the played pitch), time and freeze
- **Resonator:** material, brightness, decay, release, tune
- **Patchbay:** sets the routing between the modules

## Install

1. Download the zip from the [latest release](https://github.com/scopalaffairs/eurorack-grain-resonator/releases/latest) and unpack it, or build the bundle (see below).
2. Copy `Eurorack Grain Resonator.vst3` as a folder to `~/Library/Audio/Plug-Ins/VST3/`. The release bundle is not notarized; if macOS blocks it, run `xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/VST3/"Eurorack Grain Resonator.vst3"`.
3. Rescan plugins in your host. The plugin shows up as an instrument.
4. Optional: put your own WAV files in `~/Documents/Eurorack Grain Resonator/Samples/`. The "open folder" button in the plugin creates that folder.

## Build

The Rust toolchain is pinned in `rust-toolchain.toml`; `rustup` installs it automatically.

```sh
cargo test --workspace
cargo xtask bundle ergr_plugin --release
# result: target/bundled/Eurorack Grain Resonator.vst3
```

The bundle is ad-hoc signed only. macOS may ask you to allow it the first time.

## Tested

- `pluginval` 1.0.4 at strictness level 10, including the editor tests
- Ableton Live 11.3.43, native arm64: loading, playing, automation, sample rate changes, project recall

Not tested: Windows, Linux, Intel Macs and Rosetta, Reason, Steinberg's VST3 validator. Details are in `docs/validation.md`.

## Repository layout

| Path | Content |
|---|---|
| `crates/dsp-core` | Sound engine (exciter, grains, memory, resonator) |
| `crates/sample` | Sample loading and synthesized grain sources |
| `crates/render` | Offline rendering of scene files for listening tests |
| `crates/plugin` | VST3 plugin and egui interface (built on `nice-plug`) |
| `crates/xtask` | Bundling |
| `presets/`, `scenes/` | Example presets and scenes for offline rendering |
| `docs/` | Design, decisions and validation notes (German) |

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Third-party licenses for the compiled dependencies, the bundled fonts and the VST3 interfaces are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Regenerate the file with `python3 scripts/third_party_notices.py` after dependency changes.

VST is a registered trademark of Steinberg Media Technologies GmbH.
