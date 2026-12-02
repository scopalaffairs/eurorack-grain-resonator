use ergr_dsp_core::patch::{Dst, Modules, Patch, Src};

#[test]
fn the_default_patch_is_the_signal_path_of_the_previous_stages() {
    let p = Patch::DEFAULT;
    let on = [(Src::Exc, Dst::Res), (Src::Grn, Dst::Res), (Src::Mem, Dst::Res), (Src::Res, Dst::Mem), (Src::Res, Dst::Out)];
    for s in Src::ALL {
        for d in Dst::ALL {
            assert_eq!(p.has(s, d), on.contains(&(s, d)), "{s:?} -> {d:?}");
        }
    }
}

#[test]
fn the_bit_layout_is_stable() {
    // Bit = Ziel * 8 + Quelle. Dieser Wert steht in gespeicherten Projekten; er darf sich nie ändern.
    assert_eq!(Patch::DEFAULT.bits(), 0x0010_100D);
    assert_eq!(Patch::EMPTY.with(Src::Res, Dst::Out, true).bits(), 1 << 20);
    assert_eq!(Patch::EMPTY.with(Src::Exc, Dst::Res, true).bits(), 1);
}

#[test]
fn unused_bits_are_dropped() {
    assert_eq!(Patch::from_bits(u32::MAX).bits(), 0x001F_1F1F);
    assert_eq!(Patch::from_bits(0xFF00_0000).bits(), 0);
}

#[test]
fn with_and_toggled_set_exactly_one_cell() {
    let p = Patch::EMPTY.with(Src::Osc, Dst::Out, true);
    assert!(p.has(Src::Osc, Dst::Out) && !p.has(Src::Osc, Dst::Res));
    assert_eq!(p.with(Src::Osc, Dst::Out, false), Patch::EMPTY);
    assert_eq!(p.toggled(Src::Osc, Dst::Out), Patch::EMPTY);
    assert_eq!(Patch::EMPTY.toggled(Src::Mem, Dst::Mem).bits(), 1 << (8 + 3));
}

#[test]
fn the_default_modules_have_only_the_oscillator_off() {
    let m = Modules::DEFAULT;
    assert_eq!(m.as_array(), [true, false, true, true, true]);
    for s in Src::ALL {
        assert_eq!(m.get(s), m.as_array()[s as usize]);
    }
}

#[test]
fn a_source_is_routed_when_it_has_at_least_one_cell_going_out() {
    // Standardpatch: Exc, Grn, Mem und Res gehen irgendwohin, der Oszillator nicht.
    let p = Patch::DEFAULT;
    assert_eq!(Src::ALL.map(|s| p.has_output(s)), [true, false, true, true, true]);
    // Das Preset "Self Ring": nur Exc und Res sind verbunden, Grains und Memory nicht.
    let self_ring = Patch::EMPTY.with(Src::Exc, Dst::Res, true).with(Src::Res, Dst::Res, true).with(Src::Res, Dst::Out, true);
    assert_eq!(Src::ALL.map(|s| self_ring.has_output(s)), [true, false, false, false, true]);
    assert!(!Patch::EMPTY.has_output(Src::Res));
}
