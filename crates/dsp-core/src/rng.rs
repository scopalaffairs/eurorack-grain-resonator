//! Deterministischer Zufall (PCG32, XSH-RR). Gleicher Seed und Stream ergeben dieselbe Folge.

#[derive(Clone, Debug)]
pub struct Pcg32 {
    state: u64,
    inc: u64,
}

impl Pcg32 {
    /// Entspricht `pcg32_srandom(seed, stream)` der Referenzimplementierung.
    pub fn new(seed: u64, stream: u64) -> Self {
        let mut rng = Pcg32 {
            state: 0,
            inc: (stream << 1) | 1,
        };
        rng.next_u32();
        rng.state = rng.state.wrapping_add(seed);
        rng.next_u32();
        rng
    }

    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// Gleichverteilt in [-1, 1).
    pub fn next_bipolar(&mut self) -> f32 {
        let v = (self.next_u32() >> 8) as f32 * (1.0 / 8_388_608.0);
        v - 1.0
    }
}
