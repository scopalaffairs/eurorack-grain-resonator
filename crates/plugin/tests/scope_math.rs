//! Rechenfunktionen des Oszilloskops (docs/design.md, Abschnitte 23.1 und 23.4).
use ergr_plugin::scope::{
    fft_in_place, find_trigger, freq_label, freq_to_x, level_label, peak, pick_time_window, rms_db, spectrum_db, time_span_samples,
    x_to_freq, AMPLITUDE_RANGES, CAPACITY, DIVISIONS, FFT_SIZE, FLOOR_DB, TIME_DIVS_MS,
};

const SR: f32 = 48_000.0;

fn sine(freq: f64, dbfs: f64, phase: f64, n: usize) -> Vec<f32> {
    let a = 10f64.powf(dbfs / 20.0);
    (0..n).map(|i| (a * (2.0 * std::f64::consts::PI * freq * i as f64 / SR as f64 + phase).sin()) as f32).collect()
}

fn read(samples: &[f32]) -> Option<(f32, f32)> {
    let mut spec = Vec::new();
    spectrum_db(samples, &mut spec);
    peak(&spec, SR)
}

#[test]
fn the_fft_matches_a_naive_dft() {
    let n = 64;
    let mut x = 12_345u32;
    let input: Vec<f64> = (0..n)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 8) as f64 / 8_388_608.0 - 1.0
        })
        .collect();
    let (mut re, mut im) = (input.clone(), vec![0.0; n]);
    fft_in_place(&mut re, &mut im);
    for k in 0..n {
        let (mut sr, mut si) = (0.0f64, 0.0f64);
        for (i, v) in input.iter().enumerate() {
            let ph = -2.0 * std::f64::consts::PI * (k * i) as f64 / n as f64;
            sr += v * ph.cos();
            si += v * ph.sin();
        }
        assert!((re[k] - sr).abs() < 1e-9 && (im[k] - si).abs() < 1e-9, "Bin {k}: ({}, {}) gegen ({sr}, {si})", re[k], im[k]);
    }
}

#[test]
fn a_sine_reads_within_one_hertz_and_half_a_decibel() {
    // Abnahme (docs/design.md, 23.4): 1 kHz bei −6 dBFS.
    let (f, db) = read(&sine(1_000.0, -6.0, 0.0, FFT_SIZE)).expect("Spitze");
    assert!((f - 1_000.0).abs() <= 1.0, "Frequenz {f}");
    assert!((db + 6.0).abs() <= 0.5, "Pegel {db}");
}

#[test]
fn the_reading_holds_between_bins_and_across_levels() {
    let (mut cases, mut worst_hz, mut worst_db) = (0, 0.0f32, 0.0f32);
    for freq in [440.0, 997.3, 1_234.5, 5_000.0, 15_000.0] {
        for dbfs in [-1.0, -6.0, -20.0, -60.0] {
            for phase in [0.0, 1.3, 4.1] {
                let (f, db) = read(&sine(freq, dbfs, phase, FFT_SIZE)).expect("Spitze");
                let (ef, ed) = ((f - freq as f32).abs(), (db - dbfs as f32).abs());
                assert!(ef <= 1.0 && ed <= 0.5, "{freq} Hz, {dbfs} dBFS, Phase {phase}: gelesen {f} Hz, {db} dB");
                worst_hz = worst_hz.max(ef);
                worst_db = worst_db.max(ed);
                cases += 1;
            }
        }
    }
    println!("{cases} Fälle, größte Abweichung {worst_hz:.3} Hz und {worst_db:.3} dB");
    assert_eq!(cases, 60);
}

#[test]
fn a_second_sine_does_not_pull_the_reading_of_a_loud_one_off() {
    let (a, b) = (sine(1_000.0, -6.0, 0.0, FFT_SIZE), sine(1_200.0, -30.0, 0.7, FFT_SIZE));
    let mix: Vec<f32> = a.iter().zip(&b).map(|(x, y)| x + y).collect();
    let (f, db) = read(&mix).expect("Spitze");
    assert!((f - 1_000.0).abs() <= 1.0, "Frequenz {f}");
    assert!((db + 6.0).abs() <= 0.5, "Pegel {db}");
}

#[test]
fn silence_reads_the_floor_and_has_no_peak() {
    let mut spec = Vec::new();
    spectrum_db(&vec![0.0; FFT_SIZE], &mut spec);
    assert_eq!(spec.len(), FFT_SIZE / 2 + 1);
    assert!(spec.iter().all(|v| *v == FLOOR_DB));
    assert!(peak(&spec, SR).is_none());
}

#[test]
fn a_square_wave_reads_its_fundamental_at_four_over_pi() {
    // Rechteck ±1 mit Grundton 1000,5 Hz (der Alias der 47. Oberschwingung fiele sonst auf den Grundton).
    let freq = 1_000.5f64;
    let square: Vec<f32> = (0..FFT_SIZE)
        .map(|i| if (freq * i as f64 / SR as f64).fract() < 0.5 { 1.0 } else { -1.0 })
        .collect();
    let (f, db) = read(&square).expect("Spitze");
    let expected = 20.0 * (4.0 / std::f32::consts::PI).log10();
    assert!((f - freq as f32).abs() <= 1.0, "Frequenz {f}");
    assert!((db - expected).abs() <= 0.5, "Pegel {db}, erwartet {expected}");
}

#[test]
fn the_trigger_finds_the_first_rising_edge_above_the_level() {
    // Sinus 100 Hz (480 Samples je Periode), Phase π: fällt bei 0, steigt zuerst bei 240.
    let s = sine(100.0, 0.0, std::f64::consts::PI, 2_000);
    let at = find_trigger(&s, 0.0, 0).expect("Flanke");
    assert!((239..=241).contains(&at), "{at}");
    assert!(s[at - 1] < 0.0 && s[at] >= 0.0);
    let high = find_trigger(&s, 0.5, 0).expect("Flanke über 0,5");
    assert!(s[high - 1] < 0.5 && s[high] >= 0.5 && high > at, "{high}");
    // Ab einer Stelle suchen: die nächste Flanke einer Periode später.
    let next = find_trigger(&s, 0.0, at + 1).expect("nächste Flanke");
    assert!((next as i64 - at as i64 - 480).abs() <= 1, "{next}");
    assert!(find_trigger(&vec![0.3; 100], 0.0, 0).is_none(), "konstant: keine Flanke");
    assert!(find_trigger(&s, 2.0, 0).is_none(), "Pegel über der Spitze: keine Flanke");
}

#[test]
fn the_log_axis_maps_frequencies_and_back() {
    assert_eq!(freq_to_x(20.0, SR), 0.0);
    assert!((freq_to_x(SR / 2.0, SR) - 1.0).abs() < 1e-6);
    let half = freq_to_x((20.0f32 * SR / 2.0).sqrt(), SR);
    assert!((half - 0.5).abs() < 1e-5, "{half}");
    for f in [20.0f32, 100.0, 1_000.0, 12_345.0, 24_000.0] {
        let back = x_to_freq(freq_to_x(f, SR), SR);
        assert!((back / f - 1.0).abs() < 1e-4, "{f} -> {back}");
    }
    assert_eq!(freq_to_x(5.0, SR), 0.0, "unter 20 Hz wird geklemmt");
}

#[test]
fn time_divisions_are_a_fixed_ascending_ladder_that_fits_the_ring() {
    assert!(TIME_DIVS_MS.windows(2).all(|w| w[0] < w[1]));
    assert_eq!((TIME_DIVS_MS[0], *TIME_DIVS_MS.last().unwrap()), (0.5, 20.0));
    // Zehn Teilungen der größten Stufe plus gleich viel Raum zum Suchen der Flanke passen bei 48 kHz in den Ring.
    assert!(2 * time_span_samples(*TIME_DIVS_MS.last().unwrap(), 48_000.0) <= CAPACITY);
    assert!(AMPLITUDE_RANGES.windows(2).all(|w| w[0] > w[1]) && AMPLITUDE_RANGES[0] == 1.0);
}

#[test]
fn the_time_span_is_ten_divisions_and_is_clamped_to_half_the_ring() {
    assert_eq!(time_span_samples(1.0, 48_000.0), 480);
    assert_eq!(DIVISIONS, 10);
    assert_eq!(time_span_samples(20.0, 48_000.0), 9_600);
    assert_eq!(time_span_samples(20.0, 384_000.0), CAPACITY / 2, "bei hoher Samplerate begrenzt der Ring");
    assert_eq!(time_span_samples(0.0001, 48_000.0), 16, "mindestens 16 Samples");
}

#[test]
fn grid_labels_use_hz_and_khz_and_level_labels_whole_decibels() {
    assert_eq!(freq_label(20.0), "20 Hz");
    assert_eq!(freq_label(100.0), "100 Hz");
    assert_eq!(freq_label(1_000.0), "1 kHz");
    assert_eq!(freq_label(2_500.0), "2.5 kHz");
    assert_eq!(freq_label(10_000.0), "10 kHz");
    assert_eq!(freq_label(997.3), "997 Hz");
    assert_eq!(level_label(0.0), "0");
    assert_eq!(level_label(-20.0), "-20");
    assert_eq!(level_label(-120.0), "-120");
}

#[test]
fn the_time_window_starts_at_a_rising_edge_or_runs_free() {
    let span = 960;
    let s = sine(100.0, 0.0, std::f64::consts::PI, 2 * span);
    let (start, triggered) = pick_time_window(&s, span, 0.0);
    assert!(triggered);
    assert!(s[start - 1] < 0.0 && s[start] >= 0.0, "{start}");
    assert!(start + span <= s.len());
    // Ohne Flanke: das Bild zeigt die letzten `span` Samples und meldet es.
    let flat = vec![0.3f32; 2 * span];
    assert_eq!(pick_time_window(&flat, span, 0.0), (span, false));
    // Pegel über der Spitze: ebenfalls frei laufend.
    assert_eq!(pick_time_window(&s, span, 2.0), (span, false));
    // Zwei Bilder desselben stehenden Signals mit verschobenem Ausschnitt beginnen an derselben Phase.
    let shifted = sine(100.0, 0.0, std::f64::consts::PI + 0.37, 2 * span);
    let (a, _) = pick_time_window(&s, span, 0.25);
    let (b, _) = pick_time_window(&shifted, span, 0.25);
    assert!((s[a] - shifted[b]).abs() < 0.02, "gleiche Phase an der Flanke: {} gegen {}", s[a], shifted[b]);
}

#[test]
fn the_rms_reads_in_dbfs() {
    assert!((rms_db(&vec![0.5f32; 1_000]) + 6.02).abs() < 0.01);
    assert!((rms_db(&sine(1_000.0, 0.0, 0.0, 4_800)) + 3.01).abs() < 0.05, "Sinus mit Amplitude 1: −3 dBFS effektiv");
    assert_eq!(rms_db(&vec![0.0f32; 100]), FLOOR_DB);
    assert_eq!(rms_db(&[]), FLOOR_DB);
}

