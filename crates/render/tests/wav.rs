use ergr_render::wav::encode_f32_mono;

fn u16_at(b: &[u8], i: usize) -> u16 { u16::from_le_bytes([b[i], b[i + 1]]) }
fn u32_at(b: &[u8], i: usize) -> u32 { u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) }

#[test]
fn header_and_payload_match_the_riff_float_layout() {
    let samples = [0.0f32, 0.5, -0.5, 1.0, -1.0];
    let b = encode_f32_mono(48_000, &samples);
    assert_eq!(&b[0..4], b"RIFF");
    assert_eq!(u32_at(&b, 4) as usize, b.len() - 8);
    assert_eq!(&b[8..12], b"WAVE");
    assert_eq!(&b[12..16], b"fmt ");
    assert_eq!(u32_at(&b, 16), 16);
    assert_eq!(u16_at(&b, 20), 3, "IEEE float");
    assert_eq!(u16_at(&b, 22), 1, "mono");
    assert_eq!(u32_at(&b, 24), 48_000);
    assert_eq!(u32_at(&b, 28), 48_000 * 4);
    assert_eq!(u16_at(&b, 32), 4);
    assert_eq!(u16_at(&b, 34), 32);
    assert_eq!(&b[36..40], b"data");
    assert_eq!(u32_at(&b, 40) as usize, samples.len() * 4);
    let decoded: Vec<f32> = b[44..].chunks(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    assert_eq!(decoded, samples);
}

#[test]
fn empty_audio_still_produces_a_valid_header() {
    let b = encode_f32_mono(44_100, &[]);
    assert_eq!(b.len(), 44);
    assert_eq!(u32_at(&b, 40), 0);
}
