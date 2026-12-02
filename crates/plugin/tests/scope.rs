//! Der lockfreie Ring zwischen Audiothread und Fenster (docs/design.md, Abschnitt 23.1).
use ergr_plugin::scope::{ScopeRing, CAPACITY};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn ramp(from: usize, len: usize) -> Vec<f32> {
    (from..from + len).map(|i| i as f32).collect()
}

#[test]
fn a_pushed_block_reads_back_exactly() {
    let ring = ScopeRing::new();
    let block = ramp(0, 1_000);
    ring.push(5, &block);
    let mut out = Vec::new();
    let end = ring.read_last(512, &mut out).expect("lesbar");
    assert_eq!(end, 1_000);
    assert_eq!(out, block[488..]);
    assert_eq!(ring.written(), 1_000);
}

#[test]
fn the_ring_wraps_and_keeps_the_latest_samples() {
    let ring = ScopeRing::new();
    for b in 0..3 {
        ring.push(5, &ramp(b * 20_000, 20_000));
    }
    let mut out = Vec::new();
    ring.read_last(8_192, &mut out).expect("lesbar");
    assert_eq!(out, ramp(60_000 - 8_192, 8_192));
}

#[test]
fn reading_more_than_the_ring_holds_or_than_was_written_is_refused() {
    let ring = ScopeRing::new();
    ring.push(5, &ramp(0, 100));
    let mut out = Vec::new();
    assert!(ring.read_last(101, &mut out).is_none(), "mehr als geschrieben");
    assert!(ring.read_last(100, &mut out).is_some());
    ring.push(5, &ramp(100, 2 * CAPACITY));
    assert!(ring.read_last(CAPACITY + 1, &mut out).is_none(), "mehr als der Ring fasst");
    assert!(ring.read_last(CAPACITY, &mut out).is_some());
}

#[test]
fn a_new_probe_epoch_hides_older_samples() {
    let ring = ScopeRing::new();
    ring.push(5, &ramp(0, 4_000));
    ring.push(2, &ramp(4_000, 100)); // Messpunkt gewechselt
    let mut out = Vec::new();
    assert!(ring.read_last(512, &mut out).is_none(), "sammle: vor dem Wechsel stammt von einem anderen Messpunkt");
    ring.read_last(100, &mut out).expect("die neuen 100 sind lesbar");
    assert_eq!(out, ramp(4_000, 100));
    assert_eq!(ring.probe(), 2);
}

#[test]
fn the_sample_rate_is_shared() {
    let ring = ScopeRing::new();
    ring.set_rate(44_100.0);
    assert_eq!(ring.rate(), 44_100.0);
}

#[test]
fn a_reader_never_sees_a_torn_block_while_the_writer_runs() {
    // Mutationsprüfung am 7. November 2026: ohne die Prüfung gegen `claimed` in `read_last` schlägt dieser Test fehl
    // ("zerrissene Lesung"). Ob der Schreiber überholt, hängt von der Last des Rechners ab; deshalb fordert der Test
    // nicht, dass es geschieht.
    const BLOCK: usize = 256;
    // Pause des Schreibers nach jedem Block und Größe der Lesung (so abgestimmt, dass der Schreiber den Leser ab und zu
    // überholt, aber nicht immer).
    const SPIN: usize = 30;
    const READ: usize = CAPACITY - 2_048;
    let ring = Arc::new(ScopeRing::new());
    let stop = Arc::new(AtomicBool::new(false));
    let writer = {
        let (ring, stop) = (ring.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut counter = 0u32;
            let start = Instant::now();
            // Höchstens 2 Sekunden, auch wenn der Leser nicht endet.
            while !stop.load(Ordering::Relaxed) && start.elapsed() < Duration::from_secs(2) {
                ring.push(5, &[counter as f32; BLOCK]);
                counter += 1;
                // Ein echter Audiothread braucht Millisekunden je Block; ohne Pause überholte er jede Lesung.
                for _ in 0..SPIN {
                    std::hint::spin_loop();
                }
            }
            counter
        })
    };
    let mut out = Vec::new();
    let (mut ok, mut refused) = (0u32, 0u32);
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1_500) {
        // Fast der ganze Ring: der Schreiber überholt den Leser ab und zu (der Fall, den `claimed` abfängt).
        match ring.read_last(READ, &mut out) {
            None => {
                if ring.written() > CAPACITY as u64 {
                    refused += 1; // erst zählen, wenn der Ring gefüllt ist (vorher fehlen Samples)
                }
            }
            Some(_) => {
                ok += 1;
                // Blockwerte steigen um genau 1; innerhalb eines Blocks sind sie gleich.
                for w in out.windows(2) {
                    let d = w[1] - w[0];
                    assert!(d == 0.0 || d == 1.0, "zerrissene Lesung: {} dann {}", w[0], w[1]);
                }
            }
        }
    }
    stop.store(true, Ordering::Relaxed);
    let blocks = writer.join().unwrap();
    assert!(blocks > 1_000, "der Schreiber lief: {blocks} Blöcke");
    assert!(ok > 100, "genug gelungene Lesungen: {ok} (verweigert: {refused})");
}
