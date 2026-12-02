mod common;
use common::*;
use ergr_sample::{resample, SampleError, MAX_BYTES};

#[test]
fn equal_rates_return_the_input_unchanged() {
    let x = sine(440.0, 48_000.0, 1_000);
    assert_eq!(resample(&x, 48_000.0, 48_000.0).unwrap(), x);
}

#[test]
fn length_follows_the_rate_ratio() {
    let x = vec![0.0f32; 1_000];
    assert_eq!(resample(&x, 24_000.0, 48_000.0).unwrap().len(), 2_000);
    assert_eq!(resample(&x, 96_000.0, 48_000.0).unwrap().len(), 500);
    assert_eq!(resample(&x, 44_100.0, 48_000.0).unwrap().len(), 1_088);
}

#[test]
fn upsampling_keeps_frequency_and_amplitude() {
    let x = sine(1_000.0, 24_000.0, 4_800);
    let y = resample(&x, 24_000.0, 48_000.0).unwrap();
    // Mittelteil (Ränder werden vom Kern beeinflusst): Effektivwert einer Sinusschwingung mit Amplitude 1.
    let mid = &y[1_000..8_000];
    assert!((rms(mid) - 0.7071).abs() < 0.01, "{}", rms(mid));
    // Frequenz: die Zahl der positiven Nulldurchgänge pro Sekunde.
    let crossings = mid.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32;
    let hz = crossings / (mid.len() as f32 / 48_000.0);
    assert!((hz - 1_000.0).abs() < 10.0, "{hz} Hz");
}

#[test]
fn downsampling_removes_content_above_the_new_nyquist() {
    // 30 kHz bei 96 kHz liegt über der neuen Nyquist-Frequenz von 24 kHz und muss unterdrückt werden.
    let high = sine(30_000.0, 96_000.0, 9_600);
    let y = resample(&high, 96_000.0, 48_000.0).unwrap();
    assert!(rms(&y[500..4_000]) < 0.001, "{}", rms(&y[500..4_000]));
    // Ein Ton unter der neuen Nyquist-Frequenz bleibt erhalten.
    let low = sine(5_000.0, 96_000.0, 9_600);
    let z = resample(&low, 96_000.0, 48_000.0).unwrap();
    assert!((rms(&z[500..4_000]) - 0.7071).abs() < 0.01);
}

#[test]
fn a_single_frame_and_an_empty_input_do_not_panic() {
    assert_eq!(resample(&[0.5], 48_000.0, 96_000.0).unwrap().len(), 2);
    assert_eq!(resample(&[0.5], 96_000.0, 48_000.0).unwrap().len(), 1);
    assert_eq!(resample(&[], 44_100.0, 48_000.0).unwrap(), Vec::<f32>::new());
}

#[test]
fn invalid_rates_are_rejected_and_oversized_results_too() {
    for (a, b) in [(0.0f32, 48_000.0f32), (48_000.0, 0.0), (-1.0, 48_000.0), (f32::NAN, 48_000.0), (48_000.0, f32::INFINITY)] {
        assert!(matches!(resample(&[0.0; 10], a, b), Err(SampleError::UnsupportedFormat(_))), "{a} {b}");
    }
    // 1 Mio. Samples von 8 kHz auf 96 kHz wären 12 Mio. Samples = 48 MB, über der Grenze von 16 MiB.
    let big = vec![0.0f32; 1_000_000];
    match resample(&big, 8_000.0, 96_000.0) {
        Err(SampleError::TooLarge { bytes, limit }) => assert!(bytes > limit && limit == MAX_BYTES),
        other => panic!("{:?}", other.map(|v| v.len())),
    }
}
