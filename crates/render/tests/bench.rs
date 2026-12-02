use ergr_render::bench;

#[test]
fn bench_returns_plausible_numbers_for_a_short_run() {
    let r = bench::run(48_000.0, 64, 2.0, false, false);
    assert!(r.wall_seconds > 0.0 && r.wall_seconds.is_finite());
    assert!(r.realtime_factor > 0.0 && r.realtime_factor.is_finite());
    assert!(r.ns_per_sample > 0.0);
    assert!(r.voice_bytes > 0 && r.voice_bytes < 16 * 1024, "{}", r.voice_bytes);
}

#[test]
fn bench_with_memory_runs_and_reports_the_ring() {
    let r = bench::run(48_000.0, 64, 2.0, true, true);
    assert!(r.memory && r.grains);
    assert_eq!(r.memory_heap_bytes, 480_000, "2 s bei 48 kHz: f32-Ring plus Aufnahmenoten");
    assert!(r.ns_per_sample > 0.0 && r.ns_per_sample.is_finite());
    assert_eq!(bench::run(48_000.0, 64, 1.0, false, false).memory_heap_bytes, 480_000, "der Ring gehört zur Stimme, auch ohne Gedächtnis");
    // Die Rückführung ist wirklich eingeschaltet: dieselbe deterministische Messung ergibt eine andere Spitze.
    let without = bench::run(48_000.0, 64, 4.0, true, false);
    let r = bench::run(48_000.0, 64, 4.0, true, true);
    assert!(r.peak.is_finite() && r.peak > 0.0 && r.peak <= 1.0, "{}", r.peak);
    assert!(r.peak != without.peak, "mit {} gegen ohne {}", r.peak, without.peak);
}
