use ergr_sample::{mix_to_mono, Decoded};

fn decoded(channels: usize, samples: Vec<f32>) -> Decoded {
    Decoded { channels, sample_rate: 48_000.0, samples }
}

#[test]
fn mono_passes_through_unchanged() {
    assert_eq!(mix_to_mono(&decoded(1, vec![0.1, -0.2, 0.3])), vec![0.1, -0.2, 0.3]);
}

#[test]
fn stereo_is_averaged_per_frame() {
    assert_eq!(mix_to_mono(&decoded(2, vec![1.0, 0.0, 0.5, 0.5, -1.0, 1.0])), vec![0.5, 0.5, 0.0]);
}

#[test]
fn opposite_phase_channels_cancel_to_silence() {
    let left_right: Vec<f32> = (0..100).flat_map(|i| [(i as f32 * 0.1).sin(), -(i as f32 * 0.1).sin()]).collect();
    assert!(mix_to_mono(&decoded(2, left_right)).iter().all(|v| v.abs() < 1e-7));
}

#[test]
fn many_channels_are_averaged_and_a_partial_trailing_frame_is_dropped() {
    let out = mix_to_mono(&decoded(5, vec![5.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 9.0, 9.0]));
    assert_eq!(out, vec![1.0, 1.0]);
}

#[test]
fn zero_channels_do_not_divide_by_zero() {
    assert_eq!(mix_to_mono(&decoded(0, vec![1.0, 2.0])), vec![1.0, 2.0]);
}
