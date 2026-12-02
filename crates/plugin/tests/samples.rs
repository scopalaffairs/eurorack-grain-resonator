mod common;
use common::*;
use ergr_plugin::samples::*;
use ergr_sample::synth::SynthKind;

#[test]
fn choices_round_trip_through_their_text_form() {
    for choice in [
        SampleChoice::Synth(SynthKind::Noise),
        SampleChoice::Synth(SynthKind::Click),
        SampleChoice::Synth(SynthKind::Sine),
        SampleChoice::File("kick drum.wav".into()),
        SampleChoice::File("ß–名前.wav".into()),
    ] {
        assert_eq!(SampleChoice::parse(&choice.encode()), Some(choice.clone()), "{choice:?}");
    }
    assert_eq!(SampleChoice::Synth(SynthKind::Click).encode(), "synth:click");
    assert_eq!(SampleChoice::File("a.wav".into()).encode(), "file:a.wav");
}

#[test]
fn unknown_or_dangerous_choice_texts_are_rejected() {
    // Zustandsdateien sind Eingaben von außen: kein Pfad aus dem Sample-Ordner heraus.
    for bad in [
        "", "synth:", "synth:violin", "file:", "file:.", "file:..", "file:../secret.wav", "file:a/b.wav", "file:/etc/passwd",
        "file:a\\b.wav", "file:nul\0.wav", "other:x", "noise", "SYNTH:noise",
    ] {
        assert_eq!(SampleChoice::parse(bad), None, "{bad:?}");
    }
    assert!(!valid_file_name(&"x".repeat(256)));
    assert!(valid_file_name("a..b.wav"), "zwei Punkte im Namen sind in Ordnung");
}

#[test]
fn labels_are_readable() {
    assert_eq!(SampleChoice::Synth(SynthKind::Noise).label(), "Synthese: noise");
    assert_eq!(SampleChoice::File("kick.wav".into()).label(), "kick.wav");
}

#[test]
fn listing_returns_only_wav_files_sorted_without_case() {
    let dir = temp_dir("list");
    for name in ["b.wav", "A.WAV", "c.txt", "d.Wav", "noext"] {
        std::fs::write(dir.join(name), b"x").unwrap();
    }
    std::fs::create_dir(dir.join("folder.wav")).unwrap(); // ein Ordner namens *.wav ist keine Datei
    std::fs::create_dir(dir.join("sub")).unwrap();
    std::fs::write(dir.join("sub").join("hidden.wav"), b"x").unwrap(); // Unterordner werden nicht durchsucht
    assert_eq!(list_wav_files(&dir), ["A.WAV", "b.wav", "d.Wav"]);
    assert!(list_wav_files(&dir.join("missing")).is_empty(), "fehlender Ordner: leere Liste");
}

#[test]
fn listing_is_capped() {
    let dir = temp_dir("cap");
    for i in 0..MAX_LISTED + 5 {
        std::fs::write(dir.join(format!("s{i:04}.wav")), b"x").unwrap();
    }
    assert_eq!(list_wav_files(&dir).len(), MAX_LISTED);
}

#[test]
fn all_choices_list_the_synths_first_then_the_files() {
    let dir = temp_dir("all");
    std::fs::write(dir.join("kick.wav"), b"x").unwrap();
    let choices = all_choices(Some(&dir));
    assert_eq!(choices.len(), 4);
    assert_eq!(choices[0], SampleChoice::Synth(SynthKind::Noise));
    assert_eq!(choices[3], SampleChoice::File("kick.wav".into()));
    assert_eq!(all_choices(None).len(), 3);
}

#[test]
fn a_synth_choice_loads_two_seconds_at_the_host_rate() {
    let audio = load_choice("synth:noise", None, 48_000.0).unwrap();
    assert_eq!(audio.data.len(), 96_000);
    assert_eq!(audio.description, "Synthese: noise, 2.0 s");
    assert_eq!(load_choice("synth:sine", None, 44_100.0).unwrap().data.len(), 88_200);
}

#[test]
fn a_file_choice_loads_from_the_folder_and_is_converted_to_the_host_rate() {
    let dir = temp_dir("file");
    let samples: Vec<i16> = (0..2_400).map(|i| ((i % 100) as i16 - 50) * 300).collect();
    std::fs::write(dir.join("loop.wav"), wav16(24_000, &samples)).unwrap();
    let audio = load_choice("file:loop.wav", Some(&dir), 48_000.0).unwrap();
    assert_eq!(audio.data.len(), 4_800, "24 kHz auf 48 kHz verdoppelt die Länge");
    assert_eq!(audio.description, "loop.wav, 0.1 s");
}

#[test]
fn load_errors_name_the_cause() {
    let dir = temp_dir("errors");
    std::fs::write(dir.join("bad.wav"), b"not a wave file").unwrap();
    let err = load_choice("file:bad.wav", Some(&dir), 48_000.0).unwrap_err();
    assert!(err.contains("bad.wav") && err.contains("keine WAV-Datei"), "{err}");
    let err = load_choice("file:missing.wav", Some(&dir), 48_000.0).unwrap_err();
    assert!(err.contains("missing.wav"), "{err}");
    assert!(load_choice("file:x.wav", None, 48_000.0).unwrap_err().contains("Sample-Ordner"));
    assert!(load_choice("file:../x.wav", Some(&dir), 48_000.0).unwrap_err().contains("unbekannte Auswahl"));
    assert!(load_choice("garbage", None, 48_000.0).unwrap_err().contains("unbekannte Auswahl"));
}

#[test]
fn unsupported_host_sample_rates_are_rejected_before_anything_is_allocated() {
    for rate in [0.0f32, -1.0, 999.0, f32::NAN, f32::INFINITY, 1.0e12] {
        let err = load_choice("synth:noise", None, rate).unwrap_err();
        assert!(err.contains("Samplerate"), "{rate}: {err}");
    }
}

#[test]
fn the_default_sample_folder_lives_under_documents() {
    if let Some(dir) = samples_dir() {
        assert!(dir.ends_with("Documents/Eurorack Grain Resonator/Samples"), "{dir:?}");
    }
}

#[test]
fn the_choice_hash_is_deterministic_and_changes_with_the_text() {
    assert_eq!(choice_hash("synth:noise"), choice_hash("synth:noise"));
    assert_ne!(choice_hash("synth:noise"), choice_hash("synth:click"));
    assert_ne!(choice_hash(""), choice_hash("file:"));
}

#[test]
fn the_sample_folder_is_created_with_its_parents_and_creating_it_twice_is_fine() {
    let base = temp_dir("ensure");
    let dir = base.join("Eurorack Grain Resonator").join("Samples");
    ensure_dir(&dir).unwrap();
    assert!(dir.is_dir());
    ensure_dir(&dir).unwrap();
}
