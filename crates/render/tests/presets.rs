use ergr_render::presets::{self, Preset};
use ergr_render::render;

const SR: f32 = 48_000.0;

fn audio(p: &Preset, rate: f32, block: usize) -> Vec<f32> {
    render(&p.params, &p.events, p.seconds, rate, block, 1)
}

fn peak(x: &[f32]) -> f32 { x.iter().fold(0.0, |m, v| f32::max(m, v.abs())) }

/// Verhältnis der Energie der ersten Differenz zur Energie (grober Helligkeitsmaß).
fn brightness(x: &[f32]) -> f32 {
    let diff: f32 = x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
    let total: f32 = x.iter().map(|v| v * v).sum();
    (diff / total.max(1e-20)).sqrt()
}

#[test]
fn every_preset_is_audible_finite_and_within_range_at_all_rates() {
    for rate in [44_100.0f32, 48_000.0, 96_000.0] {
        for p in presets::all() {
            let a = audio(&p, rate, 64);
            assert_eq!(a.len(), (p.seconds * rate) as usize);
            assert!(a.iter().all(|v| v.is_finite()), "{} @ {rate}", p.name);
            // Unter dem Limiter-Knick (0,8): Hörvergleiche sollen den Ausgangsschutz nicht färben.
            assert!(peak(&a) > 0.05 && peak(&a) <= 0.8, "{} @ {rate}: {}", p.name, peak(&a));
        }
    }
}

#[test]
fn rendering_is_reproducible_and_independent_of_the_block_size() {
    for p in presets::all() {
        let a = audio(&p, SR, 64);
        assert_eq!(a, audio(&p, SR, 64), "{}", p.name);
        assert_eq!(a, audio(&p, SR, 1_000), "{} Blockgröße", p.name);
    }
}

#[test]
fn the_three_sounds_differ_clearly_in_brightness() {
    let [soft, plucked, metallic]: [Preset; 3] = presets::all().try_into().ok().unwrap();
    let b = |p: &Preset| brightness(&audio(p, SR, 64));
    let (s, p, m) = (b(&soft), b(&plucked), b(&metallic));
    assert!(m > 1.5 * s, "metallisch {m} gegen weich {s}");
    assert!(p > s, "gezupft {p} gegen weich {s}");
}
