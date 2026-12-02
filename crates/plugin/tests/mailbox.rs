use ergr_plugin::mailbox::{Mailbox, KEEP_PREVIOUS};
use std::sync::Arc;

#[test]
fn a_new_mailbox_is_empty_and_has_a_status() {
    let m = Mailbox::new();
    assert!(m.try_take(0).is_none());
    assert!(!m.status().is_empty());
}

#[test]
fn published_samples_get_generations_counting_up_from_one() {
    let m = Mailbox::new();
    m.publish(vec![1.0, 2.0], "eins".into());
    let a = m.try_take(0).unwrap();
    assert_eq!((a.generation, a.data.clone()), (1, vec![1.0, 2.0]));
    m.publish(vec![3.0], "zwei".into());
    assert_eq!(m.try_take(1).unwrap().generation, 2);
    assert_eq!(m.status(), "zwei");
}

#[test]
fn nothing_is_returned_when_the_caller_already_has_the_newest() {
    let m = Mailbox::new();
    m.publish(vec![1.0], String::new());
    assert!(m.try_take(1).is_none());
    assert!(m.try_take(0).is_some());
}

#[test]
fn an_empty_sample_can_be_published_to_silence_the_grains() {
    let m = Mailbox::new();
    m.publish(vec![1.0], String::new());
    m.publish(Vec::new(), "Fehler".into());
    let taken = m.try_take(1).unwrap();
    assert_eq!((taken.generation, taken.data.len()), (2, 0));
}

#[test]
fn the_status_can_change_without_a_new_sample() {
    let m = Mailbox::new();
    m.publish(vec![1.0], "a".into());
    m.set_status("b".into());
    assert_eq!(m.status(), "b");
    assert!(m.try_take(1).is_none(), "set_status veröffentlicht kein Sample");
}

#[test]
fn replaced_samples_stay_alive_in_the_mailbox_so_the_audio_thread_never_frees_them() {
    let m = Mailbox::new();
    m.publish(vec![1.0], String::new());
    let audio_a = m.try_take(0).unwrap();
    let weak_a = Arc::downgrade(&audio_a);
    m.publish(vec![2.0], String::new());
    let audio_b = m.try_take(audio_a.generation).unwrap();
    // Der Audiothread gibt A jetzt frei: der Briefkasten hält A noch, die Freigabe geschieht nicht dort.
    drop(audio_a);
    // Nächster Block des Audiothreads: erst jetzt hebt der Briefkasten den Schutz für A auf.
    assert!(m.try_take(audio_b.generation).is_none());
    assert!(weak_a.upgrade().is_some(), "A muss im Briefkasten weiterleben");
    // Erst nach KEEP_PREVIOUS weiteren Veröffentlichungen gibt der Hintergrundthread A frei.
    for i in 0..KEEP_PREVIOUS {
        assert!(weak_a.upgrade().is_some(), "noch {i} Veröffentlichungen");
        m.publish(vec![3.0 + i as f32], String::new());
    }
    assert!(weak_a.upgrade().is_none(), "A wird im Hintergrundthread freigegeben");
    drop(audio_b);
}

#[test]
fn the_generation_never_wraps_to_zero() {
    // Mehr Veröffentlichungen als der Zähler lang ist, wären zu teuer; wir prüfen die Zusicherung
    // an der Schnittstelle: jede Generation ist >= 1.
    let m = Mailbox::new();
    for _ in 0..50 {
        m.publish(vec![0.0], String::new());
        assert!(m.try_take(0).unwrap().generation >= 1);
    }
}

#[test]
fn publishing_from_another_thread_is_visible_to_the_taker() {
    let m = Arc::new(Mailbox::new());
    let writer = {
        let m = Arc::clone(&m);
        std::thread::spawn(move || {
            for i in 1..=100 {
                m.publish(vec![i as f32], format!("{i}"));
            }
        })
    };
    let mut have = 0;
    let mut last_value = 0.0;
    // Der Audiothread fragt wiederholt ab; die Generationen steigen nur.
    while have < 100 {
        if let Some(s) = m.try_take(have) {
            assert!(s.generation > have, "Generationen steigen");
            have = s.generation;
            last_value = s.data[0];
        }
    }
    writer.join().unwrap();
    assert_eq!(last_value, 100.0);
}
