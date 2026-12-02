use ergr_render::scene::{parse_scene, render_scene};
use std::path::PathBuf;

fn scenes_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scenes")
}

#[test]
fn the_example_scenes_parse_render_and_sit_below_the_limiter_knee() {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(scenes_dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("txt") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let scene = parse_scene(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let audio = render_scene(&scene, 64).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let peak = audio.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(audio.iter().all(|v| v.is_finite()), "{}", path.display());
        // click_pulse ist absichtlich leise (dünnes Material), die anderen liegen deutlich darüber.
        assert!(peak > 0.02 && peak <= 0.8, "{}: Spitze {peak}", path.display());
        names.push(path.file_name().unwrap().to_string_lossy().into_owned());
    }
    names.sort();
    assert_eq!(
        names,
        [
            "click_pulse.txt",
            "memory_click_off.txt",
            "memory_click_on.txt",
            "memory_impulse_off.txt",
            "memory_impulse_on.txt",
            "memory_noise_off.txt",
            "memory_noise_on.txt",
            "memory_order0.txt",
            "memory_order1.txt",
            "noise_cloud.txt",
            "osc_dry.txt",
            "osc_into_res.txt",
            "res_self.txt",
            "sine_drone.txt"
        ]
    );
}

/// Szenentext ohne Kommentare und ohne die angegebenen Schlüssel.
fn without(path: &str, keys: &[&str]) -> Vec<String> {
    let text = std::fs::read_to_string(scenes_dir().join(path)).unwrap();
    text.lines()
        .map(|l| l.split('#').next().unwrap().trim().to_string())
        .filter(|l| !l.is_empty() && !keys.iter().any(|k| l.starts_with(k)))
        .collect()
}

fn render_file(path: &str) -> Vec<f32> {
    let text = std::fs::read_to_string(scenes_dir().join(path)).unwrap();
    render_scene(&parse_scene(&text).unwrap(), 64).unwrap()
}

fn late_rms(x: &[f32], from_end_s: f32) -> f32 {
    let n = (from_end_s * 48_000.0) as usize;
    let tail = &x[x.len() - n..];
    (tail.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / n as f64).sqrt() as f32
}

#[test]
fn the_ab_scene_pairs_differ_only_in_their_memory_lines() {
    for name in ["impulse", "noise", "click"] {
        let (off, on) = (format!("memory_{name}_off.txt"), format!("memory_{name}_on.txt"));
        assert_eq!(without(&off, &["memory."]), without(&on, &["memory."]), "{name}");
        assert!(std::fs::read_to_string(scenes_dir().join(&off)).unwrap().contains("memory.amount = 0\n"));
        assert!(!std::fs::read_to_string(scenes_dir().join(&on)).unwrap().contains("memory.amount = 0\n"));
    }
    assert_eq!(without("memory_order0.txt", &["memory.order"]), without("memory_order1.txt", &["memory.order"]));
}

#[test]
fn memory_sustains_the_single_impulse_scene_while_the_note_is_held() {
    let (off, on) = (render_file("memory_impulse_off.txt"), render_file("memory_impulse_on.txt"));
    // Die erste Note läuft von 0 bis 3 s; ab 2 s ist ohne Gedächtnis (Decay 1 s) nur noch wenig übrig.
    let window = |x: &[f32]| late_rms(&x[..3 * 48_000], 1.0);
    assert!(window(&on) > 0.05, "{}", window(&on));
    assert!(window(&on) > 10.0 * window(&off), "mit {} gegen ohne {}", window(&on), window(&off));
}

#[test]
fn the_order_scenes_sound_different_and_both_stay_below_the_limiter_knee() {
    let (a, b) = (render_file("memory_order0.txt"), render_file("memory_order1.txt"));
    assert!(a != b);
    for x in [&a, &b] {
        assert!(x.iter().all(|v| v.is_finite()));
        assert!(x.iter().fold(0.0f32, |m, v| m.max(v.abs())) <= 0.8);
    }
}
