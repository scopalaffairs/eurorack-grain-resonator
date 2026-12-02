use std::process::Command;

fn run(args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ergr-render")).args(args).output().unwrap();
    (out.status.code(), String::from_utf8_lossy(&out.stderr).into_owned())
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ergr-render-cli-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn unsupported_sample_rates_are_rejected_with_a_message_instead_of_a_panic() {
    let dir = std::env::temp_dir().join("ergr-render-cli-test");
    let dir = dir.to_str().unwrap();
    for rate in ["1", "100", "5000000"] {
        let (code, stderr) = run(&["presets", dir, "--rate", rate]);
        assert_eq!(code, Some(1), "--rate {rate}: {stderr}");
        assert!(stderr.contains("--rate"), "--rate {rate}: {stderr}");
        let (code, stderr) = run(&["bench", "--rate", rate, "--seconds", "1"]);
        assert_eq!(code, Some(1), "bench --rate {rate}: {stderr}");
    }
}

#[test]
fn seed_zero_and_large_seeds_are_accepted_and_invalid_seeds_rejected() {
    let dir = temp_dir("seed");
    let d = dir.to_str().unwrap();
    for seed in ["0", "18446744073709551615"] {
        let (code, stderr) = run(&["presets", d, "--seed", seed]);
        assert_eq!(code, Some(0), "--seed {seed}: {stderr}");
    }
    for seed in ["-1", "1.5", "abc"] {
        let (code, stderr) = run(&["presets", d, "--seed", seed]);
        assert_eq!(code, Some(1), "--seed {seed}");
        assert!(stderr.contains("--seed"), "{stderr}");
    }
}

#[test]
fn the_grains_command_writes_a_valid_reproducible_wav() {
    let dir = temp_dir("grains");
    let scene = dir.join("scene.txt");
    std::fs::write(&scene, "sample = synth:noise\nrate = 44100\nseconds = 1.5\nexcite.impulse = 0\ngrain.level = 1\nnote = 0 1 57 0.9\n").unwrap();
    let (a, b) = (dir.join("a.wav"), dir.join("b.wav"));
    for out in [&a, &b] {
        let (code, stderr) = run(&["grains", scene.to_str().unwrap(), out.to_str().unwrap()]);
        assert_eq!(code, Some(0), "{stderr}");
    }
    let bytes = std::fs::read(&a).unwrap();
    assert_eq!(&bytes[0..4], b"RIFF");
    assert_eq!(u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]), 44_100);
    assert_eq!(bytes.len(), 44 + 66_150 * 4, "1,5 s bei 44,1 kHz als Float32");
    assert_eq!(bytes, std::fs::read(&b).unwrap(), "gleiche Szene, gleiche Datei");
    let audio: Vec<f32> = bytes[44..].chunks(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    assert!(audio.iter().any(|v| v.abs() > 0.01));
}

#[test]
fn scene_errors_exit_with_code_1_and_a_message_naming_file_and_line() {
    let dir = temp_dir("errors");
    let scene = dir.join("bad.txt");
    std::fs::write(&scene, "note = 0 1 60 1\n\nbogus = 3\n").unwrap();
    let out = dir.join("x.wav");
    let (code, stderr) = run(&["grains", scene.to_str().unwrap(), out.to_str().unwrap()]);
    assert_eq!(code, Some(1));
    assert!(stderr.contains("bad.txt") && stderr.contains("Zeile 3") && stderr.contains("bogus"), "{stderr}");
    assert!(!out.exists(), "bei Fehlern entsteht keine Ausgabedatei");
    let (code, stderr) = run(&["grains", "/nonexistent/scene.txt", out.to_str().unwrap()]);
    assert_eq!(code, Some(1));
    assert!(stderr.contains("scene.txt"), "{stderr}");
    let (code, _) = run(&["grains"]);
    assert_eq!(code, Some(1));
}

#[test]
fn a_missing_wav_in_a_scene_is_reported_without_a_panic() {
    let dir = temp_dir("missing-wav");
    let scene = dir.join("scene.txt");
    std::fs::write(&scene, "sample = /nonexistent/sample.wav\ngrain.level = 1\nnote = 0 1 60 1\n").unwrap();
    let (code, stderr) = run(&["grains", scene.to_str().unwrap(), dir.join("o.wav").to_str().unwrap()]);
    assert_eq!(code, Some(1));
    assert!(stderr.contains("sample.wav"), "{stderr}");
}

#[test]
fn bench_accepts_the_memory_flag() {
    let (code, stderr) = run(&["bench", "--seconds", "1", "--grains", "--memory"]);
    assert_eq!(code, Some(0), "{stderr}");
}
