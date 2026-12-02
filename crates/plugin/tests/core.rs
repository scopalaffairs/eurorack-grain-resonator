mod common;
use common::*;
use ergr_dsp_core::engine::{Engine, EventKind, TimedEvent};
use ergr_dsp_core::grain::SampleView;
use ergr_dsp_core::params::{ExciteParams, GrainParams, MemoryParams, VoiceParams};
use ergr_plugin::core::{ClearFlag, HostEvent, HostEventKind, PluginCore};
use ergr_dsp_core::patch::{Dst, Patch, Probe, Src};
use ergr_plugin::mailbox::Mailbox;
use ergr_plugin::scope::ScopeRing;
use std::sync::Arc;

const SR: f32 = 48_000.0;

fn params() -> VoiceParams {
    VoiceParams {
        material: 0.2,
        brightness: 0.5,
        decay_s: 1.0,
        release_s: 0.3,
        level: 0.5,
        excite: ExciteParams { impulse: 0.5, noise: 0.0, noise_decay_ms: 5.0, noise_sustain: 0.0 },
        grains: GrainParams { level: 1.0, density: 40.0, size_ms: 30.0, jitter: 0.2, position: 0.2, ..GrainParams::DEFAULT },
        ..VoiceParams::default()
    }
}

fn core_with_sample(data: Option<Vec<f32>>) -> (PluginCore, Arc<Mailbox>) {
    let mailbox = Arc::new(Mailbox::new());
    if let Some(d) = data {
        mailbox.publish(d, "x".into());
    }
    let mut core = PluginCore::new(SR, 7, Arc::clone(&mailbox));
    core.set_params(&params());
    (core, mailbox)
}

fn on(timing: u32, note: u8) -> HostEvent {
    HostEvent { timing, kind: HostEventKind::NoteOn { note, velocity: 0.9 } }
}

fn off(timing: u32, note: u8) -> HostEvent {
    HostEvent { timing, kind: HostEventKind::NoteOff { note } }
}

/// Rendert `total` Samples in Host-Blöcken der Länge `block`; Ereignisse mit absoluter Position.
fn render(core: &mut PluginCore, events: &[(usize, HostEventKind)], total: usize, block: usize) -> (Vec<f32>, Vec<f32>) {
    let (mut left, mut right) = (vec![0.0f32; total], vec![0.0f32; total]);
    let mut start = 0;
    while start < total {
        let end = (start + block).min(total);
        let local: Vec<HostEvent> = events
            .iter()
            .filter(|(at, _)| *at >= start && *at < end)
            .map(|(at, kind)| HostEvent { timing: (*at - start) as u32, kind: *kind })
            .collect();
        core.process(local.into_iter(), &mut left[start..end], &mut right[start..end]);
        start = end;
    }
    (left, right)
}

const EVENTS: [(usize, HostEventKind); 4] = [
    (10, HostEventKind::NoteOn { note: 57, velocity: 0.9 }),
    (7_000, HostEventKind::NoteOn { note: 64, velocity: 0.6 }),
    (9_000, HostEventKind::NoteOff { note: 64 }),
    (20_000, HostEventKind::NoteOn { note: 48, velocity: 1.0 }),
];

#[test]
fn the_core_sounds_exactly_like_the_engine_and_duplicates_the_channels() {
    let data = noise(48_000, 1);
    let (mut core, _m) = core_with_sample(Some(data.clone()));
    let (left, right) = render(&mut core, &EVENTS, 40_000, 256);

    let mut engine = Engine::new(SR, 7);
    engine.set_params(&params());
    let view = SampleView { data: &data, sample_rate: SR, generation: 1 };
    let mut reference = vec![0.0f32; 40_000];
    let mut pos = 0;
    for (at, kind) in EVENTS {
        engine.process(&[], &view, &mut reference[pos..at]);
        pos = at;
        let k = match kind {
            HostEventKind::NoteOn { note, velocity } => EventKind::NoteOn { note, velocity },
            HostEventKind::NoteOff { note } => EventKind::NoteOff { note },
            HostEventKind::AllSoundOff => EventKind::AllSoundOff,
        };
        engine.process(&[TimedEvent { offset: 0, kind: k }], &view, &mut reference[pos..pos]);
    }
    engine.process(&[], &view, &mut reference[pos..]);
    assert_eq!(left, reference);
    assert_eq!(left, right);
    assert!(peak(&left) > 0.01, "es klingt");
}

#[test]
fn the_output_does_not_depend_on_the_host_block_size() {
    let data = noise(48_000, 2);
    let reference = {
        let (mut core, _m) = core_with_sample(Some(data.clone()));
        render(&mut core, &EVENTS, 40_000, 40_000).0
    };
    for block in [1usize, 7, 64, 480, 1_000, 4_096] {
        let (mut core, _m) = core_with_sample(Some(data.clone()));
        assert_eq!(render(&mut core, &EVENTS, 40_000, block).0, reference, "Blockgröße {block}");
    }
}

#[test]
fn events_act_at_their_sample_position() {
    let (mut core, _m) = core_with_sample(None);
    let (left, _) = render(&mut core, &[(100, HostEventKind::NoteOn { note: 69, velocity: 1.0 })], 2_000, 2_000);
    assert!(left[..100].iter().all(|v| *v == 0.0));
    assert!(peak(&left[100..600]) > 0.05);
}

#[test]
fn events_beyond_the_block_end_act_at_the_end_of_the_block() {
    let (mut core, _m) = core_with_sample(None);
    let (mut l, mut r) = (vec![0.0f32; 128], vec![0.0f32; 128]);
    core.process([on(10_000, 69)].into_iter(), &mut l, &mut r);
    assert!(l.iter().all(|v| *v == 0.0), "im Block selbst ist nichts zu hören");
    core.process(std::iter::empty(), &mut l, &mut r);
    assert!(peak(&l) > 0.0, "der Anschlag wirkt ab dem nächsten Block");
}

#[test]
fn unsorted_events_never_move_backwards_in_time() {
    let (mut core, _m) = core_with_sample(None);
    let (mut l, mut r) = (vec![0.0f32; 512], vec![0.0f32; 512]);
    core.process([on(300, 69), off(100, 69)].into_iter(), &mut l, &mut r);
    assert!(l[..300].iter().all(|v| *v == 0.0), "der Anschlag wirkt nicht vor seiner Position");
    assert!(l.iter().all(|v| v.is_finite()));
}

#[test]
fn zero_length_blocks_apply_events_and_do_nothing_else() {
    let (mut core, _m) = core_with_sample(None);
    core.process([on(0, 69)].into_iter(), &mut [], &mut []);
    let (mut l, mut r) = (vec![0.0f32; 256], vec![0.0f32; 256]);
    core.process(std::iter::empty(), &mut l, &mut r);
    assert!(peak(&l) > 0.0);
}

#[test]
fn channels_of_different_length_use_the_shorter_one() {
    let (mut core, _m) = core_with_sample(None);
    let (mut l, mut r) = (vec![0.0f32; 64], vec![9.0f32; 32]);
    core.process([on(0, 69)].into_iter(), &mut l, &mut r);
    assert_eq!(&l[..32], &r[..], "gemeinsame Länge: 32");
    assert!(l[32..].iter().all(|v| *v == 0.0), "links über die gemeinsame Länge hinaus nicht beschrieben");
}

#[test]
fn a_sample_published_later_is_picked_up_at_the_next_block() {
    let mut p = params();
    p.excite.impulse = 0.0; // nur Grains: ohne Sample bleibt es still
    let mailbox = Arc::new(Mailbox::new());
    let mut core = PluginCore::new(SR, 7, Arc::clone(&mailbox));
    core.set_params(&p);
    let (mut l, mut r) = (vec![0.0f32; 4_800], vec![0.0f32; 4_800]);
    core.process([on(0, 60)].into_iter(), &mut l, &mut r);
    assert!(l.iter().all(|v| *v == 0.0), "ohne Sample keine Grain-Anregung");
    mailbox.publish(noise(48_000, 3), "x".into());
    core.process(std::iter::empty(), &mut l, &mut r);
    assert!(peak(&l) > 0.001, "das neue Sample klingt ab dem nächsten Block");
}

#[test]
fn replacing_the_sample_never_makes_the_core_the_last_owner() {
    let mailbox = Arc::new(Mailbox::new());
    mailbox.publish(noise(1_000, 1), "A".into());
    let weak_a = {
        let a = mailbox.try_take(0).unwrap();
        Arc::downgrade(&a)
    };
    let mut core = PluginCore::new(SR, 7, Arc::clone(&mailbox));
    let (mut l, mut r) = (vec![0.0f32; 64], vec![0.0f32; 64]);
    core.process(std::iter::empty(), &mut l, &mut r); // holt A
    mailbox.publish(noise(1_000, 2), "B".into());
    core.process(std::iter::empty(), &mut l, &mut r); // ersetzt A durch B und gibt A frei
    assert!(weak_a.upgrade().is_some(), "A lebt im Briefkasten weiter, der Kern gibt keinen Speicher frei");
    // Der Briefkasten schützt A bis zum nächsten Block (erst dann ist sicher, dass der Kern es nicht mehr hält).
    core.process(std::iter::empty(), &mut l, &mut r);
    mailbox.publish(noise(1_000, 3), "C".into());
    mailbox.publish(noise(1_000, 4), "D".into());
    assert!(weak_a.upgrade().is_none(), "erst die Veröffentlichungen im Hintergrund geben A frei");
}

#[test]
fn all_sound_off_silences_and_reset_restores_a_fresh_core() {
    let data = noise(48_000, 5);
    let (mut core, _m) = core_with_sample(Some(data.clone()));
    let events = [(0usize, HostEventKind::NoteOn { note: 60, velocity: 1.0 }), (5_000, HostEventKind::AllSoundOff)];
    let (left, _) = render(&mut core, &events, 10_000, 256);
    assert!(peak(&left[..5_000]) > 0.01);
    assert!(left[5_000..].iter().all(|v| *v == 0.0), "AllSoundOff verstummt sofort");
    core.reset();
    let (again, _) = render(&mut core, &EVENTS, 30_000, 256);
    let (mut fresh, _m2) = core_with_sample(Some(data));
    // Das Sample ist beim zurückgesetzten Kern schon abgeholt (Generation 1), beim frischen kommt es im ersten Block.
    let (reference, _) = render(&mut fresh, &EVENTS, 30_000, 256);
    assert_eq!(again, reference, "nach reset() wie ein frischer Kern");
}

#[test]
fn the_core_is_never_the_last_owner_even_when_many_samples_arrive_between_two_blocks() {
    // 0 und 1 weitere Blöcke, nachdem der Kern B übernommen hat: der Schutz gilt beim Übernehmen und danach.
    for blocks_holding_b in [1, 2] {
        let mailbox = Arc::new(Mailbox::new());
        mailbox.publish(noise(1_000, 1), "B".into());
        let weak_b = {
            let b = mailbox.try_take(0).unwrap();
            Arc::downgrade(&b)
        };
        let mut core = PluginCore::new(SR, 7, Arc::clone(&mailbox));
        let (mut l, mut r) = (vec![0.0f32; 64], vec![0.0f32; 64]);
        for _ in 0..blocks_holding_b {
            core.process(std::iter::empty(), &mut l, &mut r); // der Kern hält B
        }
        // Das Plugin ist aktiv, aber `process` läuft nicht (Gerät aus): der Nutzer wählt dreimal ein Sample.
        for seed in 2..=4 {
            mailbox.publish(noise(1_000, seed), "x".into());
        }
        core.process(std::iter::empty(), &mut l, &mut r); // ersetzt B durch das neueste Sample
        assert!(weak_b.upgrade().is_some(), "{blocks_holding_b}: B muss im Briefkasten weiterleben, sonst gibt der Audiothread es frei");
        core.process(std::iter::empty(), &mut l, &mut r);
        mailbox.publish(noise(1_000, 5), "x".into());
        mailbox.publish(noise(1_000, 6), "x".into());
        mailbox.publish(noise(1_000, 7), "x".into());
        assert!(weak_b.upgrade().is_none(), "{blocks_holding_b}: später gibt der Hintergrundthread B frei");
    }
}

#[test]
fn the_memory_parameters_reach_the_engine() {
    let play = |amount: f32| {
        let (mut core, _m) = core_with_sample(None);
        core.set_params(&VoiceParams { memory: MemoryParams { amount, order: 0.5, ..MemoryParams::DEFAULT }, ..params() });
        render(&mut core, &[(0, HostEventKind::NoteOn { note: 57, velocity: 0.9 })], 48_000, 256).0
    };
    let (off, on) = (play(0.0), play(1.0));
    assert!(off != on, "mit Gedächtnis klingt der Kern anders");
    assert!(on.iter().all(|v| v.is_finite()));
}

#[test]
fn the_clear_flag_empties_the_memory_once_per_request() {
    let (mut core, _m) = core_with_sample(None);
    let flag = ClearFlag::default();
    render(&mut core, &[(0, HostEventKind::NoteOn { note: 57, velocity: 0.9 })], 5_000, 256);
    assert!(core.memory_written() > 0);
    core.apply_clear(&flag); // ohne Anforderung passiert nichts
    assert!(core.memory_written() > 0);
    let from_window = flag.clone(); // das Fenster hält eine Kopie desselben Schalters
    from_window.request();
    core.apply_clear(&flag);
    assert_eq!(core.memory_written(), 0);
    render(&mut core, &[], 1_000, 256);
    let written = core.memory_written();
    core.apply_clear(&flag); // die Anforderung wurde verbraucht
    assert_eq!(core.memory_written(), written);
}

#[test]
fn a_clear_request_before_any_sound_is_harmless_and_reset_empties_the_memory_too() {
    let (mut core, _m) = core_with_sample(None);
    let flag = ClearFlag::default();
    flag.request();
    core.apply_clear(&flag);
    assert_eq!(core.memory_written(), 0);
    render(&mut core, &[(0, HostEventKind::NoteOn { note: 60, velocity: 1.0 })], 3_000, 256);
    assert!(core.memory_written() > 0);
    core.reset();
    assert_eq!(core.memory_written(), 0, "Host-Reset leert das Gedächtnis");
}

fn core_with_scope(scratch: usize, probe: Probe) -> (PluginCore, Arc<ScopeRing>) {
    let ring = Arc::new(ScopeRing::new());
    let (core, _m) = core_with_sample(None);
    let mut core = core.with_scope(Arc::clone(&ring), scratch);
    core.set_probe(probe);
    (core, ring)
}

#[test]
fn the_probe_ring_receives_the_block_and_the_sound_is_unchanged() {
    let (mut plain, _m) = core_with_sample(None);
    let (expected_left, expected_right) = render(&mut plain, &EVENTS, 40_000, 256);
    let (mut core, ring) = core_with_scope(4_096, Probe::Out);
    let (left, right) = render(&mut core, &EVENTS, 40_000, 256);
    assert_eq!((&left, &right), (&expected_left, &expected_right), "der Klang ändert sich nicht");
    assert_eq!(ring.written(), 40_000);
    let mut seen = Vec::new();
    ring.read_last(8_192, &mut seen).expect("lesbar");
    assert_eq!(seen, left[40_000 - 8_192..]);
    assert_eq!(ring.probe(), Probe::Out.index());
}

#[test]
fn the_res_probe_reaches_the_ring_and_differs_from_the_output() {
    let p = VoiceParams { patch: Patch::EMPTY.with(Src::Exc, Dst::Res, true).with(Src::Res, Dst::Out, true), ..params() };
    let run = |probe: Probe| {
        let (mut core, ring) = core_with_scope(4_096, probe);
        core.set_params(&p);
        let (left, _) = render(&mut core, &EVENTS[..1], 12_000, 256);
        let mut seen = Vec::new();
        ring.read_last(12_000, &mut seen).expect("lesbar"); // dieselbe Strecke wie `left`
        (left, seen)
    };
    let (out, res) = run(Probe::Res);
    let top = |v: &[f32]| v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    // `level` 0,5: der Ausgang ist (unterhalb des Begrenzers) halb so groß wie der Resonator.
    assert!(top(&res) > 0.02, "{}", top(&res));
    assert!((top(&out) / top(&res) - 0.5).abs() < 0.05, "{} gegen {}", top(&out), top(&res));
}

#[test]
fn blocks_larger_than_the_scratch_are_processed_in_pieces_with_the_same_result() {
    let (mut big, ring_big) = core_with_scope(8_192, Probe::Out);
    let (mut small, ring_small) = core_with_scope(64, Probe::Out);
    let a = render(&mut big, &EVENTS, 30_000, 4_000);
    let b = render(&mut small, &EVENTS, 30_000, 4_000);
    assert_eq!(a, b);
    let (mut x, mut y) = (Vec::new(), Vec::new());
    ring_big.read_last(16_384, &mut x).expect("lesbar");
    ring_small.read_last(16_384, &mut y).expect("lesbar");
    assert_eq!(x, y);
    assert_eq!(ring_small.written(), 30_000);
}

#[test]
fn changing_the_probe_between_blocks_starts_a_new_epoch() {
    let (mut core, ring) = core_with_scope(4_096, Probe::Out);
    render(&mut core, &EVENTS, 8_000, 256);
    core.set_probe(Probe::Res);
    render(&mut core, &[], 1_000, 256);
    let mut seen = Vec::new();
    assert!(ring.read_last(2_000, &mut seen).is_none(), "ältere Samples gehören zu einem anderen Messpunkt");
    assert!(ring.read_last(1_000, &mut seen).is_some());
    assert_eq!(ring.probe(), Probe::Res.index());
}

