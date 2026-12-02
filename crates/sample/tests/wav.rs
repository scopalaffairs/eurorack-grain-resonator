mod common;
use common::*;
use ergr_sample::{decode_wav, SampleError, MAX_BYTES};

#[test]
fn reads_16_bit_mono_with_exact_values() {
    let d = decode_wav(&wav(1, 1, 44_100, 16, &pcm16(&[0, 16_384, -16_384, 32_767, -32_768]))).unwrap();
    assert_eq!((d.channels, d.sample_rate), (1, 44_100.0));
    assert_eq!(d.samples, vec![0.0, 0.5, -0.5, 32_767.0 / 32_768.0, -1.0]);
}

#[test]
fn reads_24_bit_including_the_extremes() {
    let d = decode_wav(&wav(1, 1, 48_000, 24, &pcm24(&[0, 8_388_607, -8_388_608, 4_194_304, -1]))).unwrap();
    assert_eq!(d.samples[1], 8_388_607.0 / 8_388_608.0);
    assert_eq!(d.samples[2], -1.0);
    assert_eq!(d.samples[3], 0.5);
    assert_eq!(d.samples[4], -1.0 / 8_388_608.0);
}

#[test]
fn reads_32_bit_integer_and_32_bit_float() {
    let i = decode_wav(&wav(1, 1, 48_000, 32, &pcm32(&[0, 1 << 30, -(1 << 30), i32::MIN]))).unwrap();
    assert_eq!(i.samples, vec![0.0, 0.5, -0.5, -1.0]);
    let f = decode_wav(&wav(3, 1, 48_000, 32, &float32(&[0.25, -0.75, 1.0]))).unwrap();
    assert_eq!(f.samples, vec![0.25, -0.75, 1.0]);
}

#[test]
fn keeps_channels_interleaved_and_reports_the_channel_count() {
    let d = decode_wav(&wav(1, 2, 48_000, 16, &pcm16(&[100, -100, 200, -200]))).unwrap();
    assert_eq!(d.channels, 2);
    assert_eq!(d.samples.len(), 4);
    assert_eq!(d.samples[0], 100.0 / 32_768.0);
    assert_eq!(d.samples[1], -100.0 / 32_768.0);
}

#[test]
fn reads_wave_format_extensible() {
    let mut body = fmt_body(0xFFFE, 1, 48_000, 16);
    body.extend_from_slice(&22u16.to_le_bytes()); // cbSize
    body.extend_from_slice(&16u16.to_le_bytes()); // gültige Bits
    body.extend_from_slice(&4u32.to_le_bytes()); // Kanalmaske
    body.extend_from_slice(&1u16.to_le_bytes()); // SubFormat = PCM
    body.extend_from_slice(&[0u8; 14]);
    let file = riff(&[chunk(b"fmt ", &body), chunk(b"data", &pcm16(&[1000, -1000]))]);
    let d = decode_wav(&file).unwrap();
    assert_eq!(d.samples, vec![1000.0 / 32_768.0, -1000.0 / 32_768.0]);
}

#[test]
fn skips_unknown_chunks_and_honours_the_padding_byte() {
    let file = riff(&[
        chunk(b"LIST", b"odd!!"), // 5 Byte: Länge ungerade, Padding folgt
        chunk(b"fmt ", &fmt_body(1, 1, 48_000, 16)),
        chunk(b"fact", &[1, 2, 3]),
        chunk(b"data", &pcm16(&[10, 20, 30])),
    ]);
    assert_eq!(decode_wav(&file).unwrap().samples.len(), 3);
}

#[test]
fn ignores_a_trailing_partial_frame() {
    let mut data = pcm16(&[1, 2, 3, 4]);
    data.push(0x7F); // ein halbes Sample zu viel (Stereo: 5 Byte fehlen auf den nächsten Frame)
    let d = decode_wav(&wav(1, 2, 48_000, 16, &data)).unwrap();
    assert_eq!(d.samples.len(), 4);
}

#[test]
fn single_frame_files_are_valid() {
    assert_eq!(decode_wav(&wav(1, 1, 48_000, 16, &pcm16(&[1234]))).unwrap().samples.len(), 1);
}

#[test]
fn rejects_data_that_is_not_a_wave_file() {
    for bytes in [&b""[..], b"RIFF", b"RIFF\0\0\0\0WAVE"[..11].as_ref(), b"not a wave file at all", b"RIFF\0\0\0\0AVI LIST"] {
        assert_eq!(decode_wav(bytes), Err(SampleError::NotRiffWave), "{bytes:?}");
    }
}

#[test]
fn rejects_unsupported_formats_with_a_helpful_message() {
    for (tag, bits) in [(1u16, 8u16), (2, 4), (6, 8), (7, 8), (3, 64), (1, 12), (0x0055, 0)] {
        let err = decode_wav(&wav(tag, 1, 48_000, bits, &[0u8; 16])).unwrap_err();
        assert!(matches!(err, SampleError::UnsupportedFormat(_)), "{tag}/{bits}: {err:?}");
        assert!(err.to_string().contains("nicht unterstütztes Format"), "{err}");
    }
}

#[test]
fn rejects_zero_channels_zero_rate_and_zero_frames() {
    assert_eq!(decode_wav(&wav(1, 0, 48_000, 16, &[0u8; 8])), Err(SampleError::NoChannels));
    assert!(matches!(decode_wav(&wav(1, 1, 0, 16, &[0u8; 8])), Err(SampleError::UnsupportedFormat(_))));
    assert_eq!(decode_wav(&wav(1, 1, 48_000, 16, &[])), Err(SampleError::Empty));
    assert_eq!(decode_wav(&wav(1, 2, 48_000, 16, &[0u8; 3])), Err(SampleError::Empty), "weniger als ein Frame");
}

#[test]
fn rejects_missing_chunks_and_truncated_data() {
    let no_fmt = riff(&[chunk(b"data", &pcm16(&[1, 2]))]);
    assert!(matches!(decode_wav(&no_fmt), Err(SampleError::UnsupportedFormat(_))));
    let no_data = riff(&[chunk(b"fmt ", &fmt_body(1, 1, 48_000, 16))]);
    assert_eq!(decode_wav(&no_data), Err(SampleError::Truncated));
    // data-Chunk verspricht 1000 Byte, die Datei endet nach 6: abgeschnitten, nicht still geladen.
    let mut cut = wav(1, 1, 48_000, 16, &pcm16(&[1, 2, 3]));
    let size_pos = cut.len() - 6 - 4;
    cut[size_pos..size_pos + 4].copy_from_slice(&1000u32.to_le_bytes());
    assert_eq!(decode_wav(&cut), Err(SampleError::Truncated));
}

#[test]
fn rejects_oversized_files_from_the_header_alone_without_allocating() {
    // Der Kopf behauptet 1 GiB Daten, die Datei ist winzig: die Größenprüfung kommt vor der Allokation.
    let mut file = wav(1, 1, 48_000, 16, &pcm16(&[1, 2, 3]));
    let size_pos = file.len() - 6 - 4;
    file[size_pos..size_pos + 4].copy_from_slice(&(1u32 << 30).to_le_bytes());
    match decode_wav(&file) {
        Err(SampleError::TooLarge { bytes, limit }) => {
            assert_eq!(limit, MAX_BYTES);
            assert!(bytes > limit);
        }
        other => panic!("{other:?}"),
    }
    let msg = decode_wav(&file).unwrap_err().to_string();
    assert!(msg.contains("zu groß") && msg.contains("16 MiB"), "{msg}");
}

#[test]
fn accepts_exactly_the_size_limit_and_rejects_one_frame_more() {
    // 4 194 304 Frames mono ergeben genau 16 MiB als f32.
    let frames = (MAX_BYTES / 4) as usize;
    let ok = wav(1, 1, 48_000, 16, &vec![0u8; frames * 2]);
    assert_eq!(decode_wav(&ok).unwrap().samples.len(), frames);
    let over = wav(1, 1, 48_000, 16, &vec![0u8; (frames + 1) * 2]);
    assert!(matches!(decode_wav(&over), Err(SampleError::TooLarge { .. })));
}

#[test]
fn non_finite_float_samples_become_silence() {
    let d = decode_wav(&wav(3, 1, 48_000, 32, &float32(&[f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.5]))).unwrap();
    assert_eq!(d.samples, vec![0.0, 0.0, 0.0, 0.5]);
}

#[test]
fn huge_but_finite_float_samples_are_limited_to_sixteen() {
    // 24 dB über Vollaussteuerung bleiben als Headroom erhalten; 3e38 stammt aus einer beschädigten Datei
    // und würde beim Mischen zu inf und beim Wandeln zu NaN in den Nachbarsamples.
    let d = decode_wav(&wav(3, 1, 48_000, 32, &float32(&[3e38, -3e38, 20.0, 0.5, -20.0, 16.0]))).unwrap();
    assert_eq!(d.samples, vec![16.0, -16.0, 16.0, 0.5, -16.0, 16.0]);
}
