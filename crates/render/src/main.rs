use ergr_render::{bench, presets, render, scene, wav};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
Verwendung:
  ergr-render presets <Ausgabeordner> [--rate 48000] [--block 64] [--seed 1]
  ergr-render grains <szene.txt> <aus.wav> [--block 64]
  ergr-render preset <klang.txt> <aus.wav> [--block 64]
  ergr-render bench [--rate 48000] [--block 64] [--seconds 20] [--grains] [--memory]";

fn flag(args: &[String], name: &str, default: f64) -> Result<f64, String> {
    match args.iter().position(|a| a == name) {
        None => Ok(default),
        Some(i) => args
            .get(i + 1)
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .ok_or_else(|| format!("{name} braucht eine positive Zahl")),
    }
}

/// `--seed` als ganze Zahl ohne Umweg über Fließkomma: erlaubt 0 und volle u64-Werte.
fn seed_flag(args: &[String], default: u64) -> Result<u64, String> {
    match args.iter().position(|a| a == "--seed") {
        None => Ok(default),
        Some(i) => args
            .get(i + 1)
            .and_then(|v| v.parse::<u64>().ok())
            .ok_or_else(|| "--seed braucht eine ganze Zahl von 0 bis 18446744073709551615".to_string()),
    }
}

/// Unterstützter Bereich der Samplerate (Kern: ab 1000 Hz, hier praxisnah begrenzt).
fn rate_flag(args: &[String]) -> Result<f32, String> {
    let rate = flag(args, "--rate", 48_000.0)?;
    if (8_000.0..=384_000.0).contains(&rate) {
        Ok(rate as f32)
    } else {
        Err("--rate muss zwischen 8000 und 384000 liegen".to_string())
    }
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("presets") => {
            let dir = PathBuf::from(args.get(1).ok_or("Ausgabeordner fehlt")?);
            let rate = rate_flag(args)?;
            let block = flag(args, "--block", 64.0)? as usize;
            let seed = seed_flag(args, 1)?;
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            for p in presets::all() {
                let audio = render(&p.params, &p.events, p.seconds, rate, block, seed);
                let peak = audio.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                let path = dir.join(format!("{}_{}hz.wav", p.name, rate as u32));
                wav::write_f32_mono(&path, rate as u32, &audio).map_err(|e| e.to_string())?;
                println!("{}  Spitze {:.3}  {} s", path.display(), peak, p.seconds);
            }
            Ok(())
        }
        Some("grains") => {
            let scene_path = args.get(1).ok_or("Szenendatei fehlt")?;
            let out_path = args.get(2).ok_or("Ausgabedatei fehlt")?;
            let block = flag(args, "--block", 64.0)? as usize;
            let text = std::fs::read_to_string(scene_path).map_err(|e| format!("{scene_path}: {e}"))?;
            let scene = scene::parse_scene(&text).map_err(|e| format!("{scene_path}, {e}"))?;
            let audio = scene::render_scene(&scene, block)?;
            let peak = audio.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            wav::write_f32_mono(std::path::Path::new(out_path), scene.rate as u32, &audio).map_err(|e| format!("{out_path}: {e}"))?;
            println!("{out_path}  Spitze {:.3}  {} s  {} Hz", peak, scene.seconds, scene.rate);
            Ok(())
        }
        Some("preset") => {
            let sound_path = args.get(1).ok_or("Klangdatei fehlt")?;
            let out_path = args.get(2).ok_or("Ausgabedatei fehlt")?;
            let block = flag(args, "--block", 64.0)? as usize;
            let text = std::fs::read_to_string(sound_path).map_err(|e| format!("{sound_path}: {e}"))?;
            let sound = scene::parse_sound(&text).map_err(|e| format!("{sound_path}, {e}"))?;
            let (audio, _) = scene::render_sound(&sound, block)?;
            let peak = audio.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            wav::write_f32_mono(std::path::Path::new(out_path), 48_000, &audio).map_err(|e| format!("{out_path}: {e}"))?;
            println!("{out_path}  Spitze {:.3}  {:.1} s  48000 Hz", peak, audio.len() as f32 / 48_000.0);
            Ok(())
        }
        Some("bench") => {
            let rate = rate_flag(args)?;
            let block = flag(args, "--block", 64.0)? as usize;
            let seconds = flag(args, "--seconds", 20.0)? as f32;
            let grains = args.iter().any(|a| a == "--grains");
            let memory = args.iter().any(|a| a == "--memory");
            let r = bench::run(rate, block, seconds, grains, memory);
            println!(
                "Rate {} Hz, Block {}, {} s Audio{}{} in {:.3} s: {:.1}x Echtzeit, {:.0} ns/Sample, Spitze {:.3}, Stimme {} Byte, Gedächtnisring {} Byte (Heap)",
                r.sample_rate,
                r.block,
                r.audio_seconds,
                if r.grains { " mit 16 Grains" } else { "" },
                if r.memory { " und Gedächtnis" } else { "" },
                r.wall_seconds,
                r.realtime_factor,
                r.ns_per_sample,
                r.peak,
                r.voice_bytes,
                r.memory_heap_bytes
            );
            println!("Hinweis: gilt nur für diesen Rechner und diesen Build; keine Aussage über Hardware.");
            Ok(())
        }
        _ => Err(USAGE.to_string()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
