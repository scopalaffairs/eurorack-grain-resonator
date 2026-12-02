use ergr_sample::synth::{synth_sample, SynthKind};

#[test]
fn names_round_trip_through_from_name_and_all_lists_every_kind() {
    for kind in SynthKind::ALL {
        assert_eq!(SynthKind::from_name(kind.name()), Some(kind));
    }
    assert_eq!(SynthKind::ALL.len(), 3);
    assert_eq!(SynthKind::from_name("violin"), None);
}

#[test]
fn every_kind_has_two_seconds_at_any_rate_and_stays_in_range() {
    for rate in [8_000.0f32, 44_100.0, 96_000.0] {
        for kind in [SynthKind::Noise, SynthKind::Click, SynthKind::Sine] {
            let s = synth_sample(kind, rate);
            assert_eq!(s.len(), (rate * 2.0) as usize, "{kind:?} {rate}");
            assert!(s.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        }
    }
}

#[test]
fn noise_is_deterministic_centred_and_not_silent() {
    let a = synth_sample(SynthKind::Noise, 48_000.0);
    assert_eq!(a, synth_sample(SynthKind::Noise, 48_000.0));
    let mean = a.iter().sum::<f32>() / a.len() as f32;
    let rms = (a.iter().map(|v| v * v).sum::<f32>() / a.len() as f32).sqrt();
    assert!(mean.abs() < 0.01 && rms > 0.4, "{mean} {rms}");
}

#[test]
fn click_is_a_short_decaying_noise_burst_four_times_per_second() {
    let c = synth_sample(SynthKind::Click, 48_000.0);
    // Außerhalb der ersten 5 ms (240 Samples) nach jedem Viertel exakt Stille.
    for (i, v) in c.iter().enumerate() {
        if i % 12_000 >= 240 {
            assert_eq!(*v, 0.0, "Sample {i}");
        }
    }
    // Jeder Burst klingt hörbar an und klingt innerhalb von 5 ms deutlich ab.
    for start in (0..96_000).step_by(12_000) {
        let head = c[start..start + 24].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let tail = c[start + 216..start + 240].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(head > 0.3, "Burst bei {start}: {head}");
        assert!(tail < head * 0.05, "Burst bei {start} klingt nicht ab: {tail} gegen {head}");
    }
}

#[test]
fn sine_is_220_hz() {
    let s = synth_sample(SynthKind::Sine, 48_000.0);
    let crossings = s.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    assert!((crossings as i32 - 440).abs() <= 1, "{crossings} Nulldurchgänge in 2 s");
    assert!((s.iter().fold(0.0f32, |m, v| m.max(v.abs())) - 0.8).abs() < 0.01);
}
