mod common;
use common::*;
use ergr_sample::{load, SampleError, MAX_FILE_BYTES};
use std::path::PathBuf;

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ergr-sample-tests-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn loads_a_stereo_file_as_mono_at_the_target_rate() {
    let stereo: Vec<i16> = (0..4_800).flat_map(|i| [(i % 100) as i16 * 100, -((i % 100) as i16) * 100]).collect();
    let path = temp_file("stereo.wav", &wav(1, 2, 24_000, 16, &pcm16(&stereo)));
    let s = load(&path, 48_000.0).unwrap();
    assert_eq!(s.sample_rate, 48_000.0);
    assert_eq!(s.data.len(), 9_600, "4800 Frames bei 24 kHz ergeben 9600 bei 48 kHz");
    assert!(s.data.iter().all(|v| v.abs() < 1e-4), "gegenphasige Kanäle mischen sich zu Stille");
}

#[test]
fn loads_without_resampling_when_the_rate_already_matches() {
    let path = temp_file("same.wav", &wav(3, 1, 48_000, 32, &float32(&[0.5, -0.5, 0.25])));
    assert_eq!(load(&path, 48_000.0).unwrap().data, vec![0.5, -0.5, 0.25]);
}

#[test]
fn missing_file_is_an_io_error_with_the_path() {
    let err = load(std::path::Path::new("/nonexistent/dir/sample.wav"), 48_000.0).unwrap_err();
    assert!(matches!(err, SampleError::Io(_)));
    assert!(err.to_string().contains("sample.wav"), "{err}");
}

#[test]
fn oversized_files_are_rejected_before_reading() {
    let path = temp_file("huge.wav", &vec![0u8; MAX_FILE_BYTES as usize + 1]);
    assert!(matches!(load(&path, 48_000.0), Err(SampleError::TooLarge { .. })));
}

#[test]
fn invalid_target_rates_are_rejected() {
    let path = temp_file("rate.wav", &wav(1, 1, 48_000, 16, &pcm16(&[1, 2, 3])));
    for rate in [0.0f32, 999.0, f32::NAN, f32::INFINITY] {
        assert!(matches!(load(&path, rate), Err(SampleError::UnsupportedFormat(_))), "{rate}");
    }
}

#[test]
fn broken_files_report_a_readable_message() {
    let path = temp_file("broken.wav", b"definitely not a wav file");
    let err = load(&path, 48_000.0).unwrap_err();
    assert_eq!(err, SampleError::NotRiffWave);
    assert!(err.to_string().contains("keine WAV-Datei"));
}
