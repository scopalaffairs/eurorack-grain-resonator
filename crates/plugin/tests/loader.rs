mod common;
use common::*;
use ergr_plugin::loader::load_into_mailbox;
use ergr_plugin::mailbox::Mailbox;
use ergr_plugin::params::ErgrParams;

fn choose(params: &ErgrParams, text: &str) {
    *params.sample_choice.lock().unwrap() = text.to_string();
}

#[test]
fn the_default_choice_loads_the_noise_synth() {
    let params = ErgrParams::default();
    let m = Mailbox::new();
    load_into_mailbox(&params, None, 48_000.0, &m);
    assert_eq!(m.try_take(0).unwrap().data.len(), 96_000);
    assert_eq!(m.status(), "Geladen: Synthese: noise, 2.0 s");
}

#[test]
fn a_file_from_the_folder_is_loaded() {
    let dir = temp_dir("loader-file");
    std::fs::write(dir.join("a.wav"), wav16(48_000, &[1000, -1000, 2000, -2000])).unwrap();
    let params = ErgrParams::default();
    choose(&params, "file:a.wav");
    let m = Mailbox::new();
    load_into_mailbox(&params, Some(&dir), 48_000.0, &m);
    assert_eq!(m.try_take(0).unwrap().data.len(), 4);
    assert!(m.status().starts_with("Geladen: a.wav"), "{}", m.status());
}

#[test]
fn a_missing_file_publishes_silence_and_the_status_names_the_cause() {
    let dir = temp_dir("loader-missing");
    let params = ErgrParams::default();
    let m = Mailbox::new();
    load_into_mailbox(&params, Some(&dir), 48_000.0, &m); // erst ein gutes Sample ...
    assert_eq!(m.try_take(0).unwrap().generation, 1);
    choose(&params, "file:gone.wav");
    load_into_mailbox(&params, Some(&dir), 48_000.0, &m); // ... dann der Fehler
    let taken = m.try_take(1).unwrap();
    assert_eq!((taken.generation, taken.data.len()), (2, 0), "nie still ein anderer Klang");
    assert!(m.status().starts_with("Fehler:") && m.status().contains("gone.wav"), "{}", m.status());
}

#[test]
fn garbage_choices_and_bad_rates_are_reported_not_loaded() {
    let params = ErgrParams::default();
    choose(&params, "file:../../etc/passwd");
    let m = Mailbox::new();
    load_into_mailbox(&params, None, 48_000.0, &m);
    assert!(m.status().starts_with("Fehler:") && m.status().contains("unbekannte Auswahl"), "{}", m.status());
    choose(&params, "synth:noise");
    load_into_mailbox(&params, None, 0.0, &m);
    assert!(m.status().contains("Samplerate"), "{}", m.status());
}

#[test]
fn a_poisoned_choice_lock_does_not_stop_loading() {
    let params = std::sync::Arc::new(ErgrParams::default());
    let p = std::sync::Arc::clone(&params);
    let _ = std::thread::spawn(move || {
        let _guard = p.sample_choice.lock().unwrap();
        panic!("absichtlich: Sperre vergiften");
    })
    .join();
    let m = Mailbox::new();
    load_into_mailbox(&params, None, 48_000.0, &m);
    assert!(m.status().starts_with("Geladen:"), "{}", m.status());
}

#[test]
fn selecting_an_entry_always_loads_it_even_when_it_is_already_chosen() {
    use ergr_plugin::loader::select_choice;
    use ergr_plugin::samples::choice_hash;
    use std::sync::atomic::{AtomicU64, Ordering};
    let params = ErgrParams::default();
    let hash = AtomicU64::new(0);
    choose(&params, "file:a.wav"); // z. B. die Datei fehlte beim Öffnen des Projekts und liegt jetzt wieder da
    let mut loads = 0;
    select_choice(&params, &hash, "file:a.wav".to_string(), || loads += 1);
    assert_eq!(loads, 1, "erneutes Wählen lädt neu");
    select_choice(&params, &hash, "synth:click".to_string(), || loads += 1);
    assert_eq!(loads, 2);
    assert_eq!(*params.sample_choice.lock().unwrap(), "synth:click");
    assert_eq!(hash.load(Ordering::Relaxed), choice_hash("synth:click"), "Fenster und process teilen den Hash");
}
