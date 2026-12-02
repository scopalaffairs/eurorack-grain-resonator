//! Routing-Matrix und Modul-Schalter (docs/design.md, Abschnitt 18.3).

/// Quellen (Ausgänge). Die Reihenfolge ist die Auswertungsreihenfolge und das Bitlayout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Src {
    Exc = 0,
    Osc = 1,
    Grn = 2,
    Mem = 3,
    Res = 4,
}

impl Src {
    pub const ALL: [Src; 5] = [Src::Exc, Src::Osc, Src::Grn, Src::Mem, Src::Res];
}

/// Messpunkte des Oszilloskops: die fünf Quellen und der Ausgang der Stimme (docs/design.md, Abschnitt 23.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    Exc = 0,
    Osc = 1,
    Grn = 2,
    Mem = 3,
    Res = 4,
    Out = 5,
}

impl Probe {
    pub const ALL: [Probe; 6] = [Probe::Exc, Probe::Osc, Probe::Grn, Probe::Mem, Probe::Res, Probe::Out];

    pub const fn index(self) -> u32 {
        self as u32
    }

    /// Unbekannte Werte (aus einem fremden oder beschädigten Zustand) ergeben den Ausgang.
    pub const fn from_index(index: u32) -> Self {
        match index {
            0 => Probe::Exc,
            1 => Probe::Osc,
            2 => Probe::Grn,
            3 => Probe::Mem,
            4 => Probe::Res,
            _ => Probe::Out,
        }
    }
}

/// Ziele (Eingänge).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dst {
    Res = 0,
    Mem = 1,
    Out = 2,
}

impl Dst {
    pub const ALL: [Dst; 3] = [Dst::Res, Dst::Mem, Dst::Out];
}

/// Fünf Quellenbits je Ziel; ein Byte pro Ziel lässt Platz für acht Quellen und vier Ziele.
const SRC_BITS: u32 = 0b1_1111;
const VALID: u32 = SRC_BITS | SRC_BITS << 8 | SRC_BITS << 16;

/// Die Matrix: eine Zelle ist ein Ein/Aus-Schalter von einer Quelle zu einem Ziel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patch(u32);

impl Patch {
    /// EXC, GRN, MEM → RES; RES → MEM; RES → OUT: der Signalweg bis Etappe 4.
    pub const DEFAULT: Self = Self(0x0010_100D);
    pub const EMPTY: Self = Self(0);

    /// Unbekannte Bits (aus einem fremden oder beschädigten Zustand) werden verworfen.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits & VALID)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    const fn bit(src: Src, dst: Dst) -> u32 {
        1 << (dst as u32 * 8 + src as u32)
    }

    pub const fn has(self, src: Src, dst: Dst) -> bool {
        self.0 & Self::bit(src, dst) != 0
    }

    pub const fn with(self, src: Src, dst: Dst, on: bool) -> Self {
        let b = Self::bit(src, dst);
        Self(if on { self.0 | b } else { self.0 & !b })
    }

    pub const fn toggled(self, src: Src, dst: Dst) -> Self {
        Self(self.0 ^ Self::bit(src, dst))
    }

    /// Geht von `src` mindestens eine Zelle zu irgendeinem Ziel? Ein Modul ohne Ausgang kann nichts hörbar ändern.
    pub const fn has_output(self, src: Src) -> bool {
        let mut i = 0;
        while i < Dst::ALL.len() {
            if self.has(src, Dst::ALL[i]) {
                return true;
            }
            i += 1;
        }
        false
    }
}

impl Default for Patch {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Modul-Schalter. Aus heißt: Ausgang stumm, das Modul rechnet nicht (docs/design.md, 18.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modules {
    pub exc: bool,
    pub osc: bool,
    pub grn: bool,
    pub mem: bool,
    pub res: bool,
}

impl Modules {
    /// Der Oszillator ist aus, damit alte Projekte klanggleich bleiben.
    pub const DEFAULT: Self = Self { exc: true, osc: false, grn: true, mem: true, res: true };

    pub const fn as_array(&self) -> [bool; 5] {
        [self.exc, self.osc, self.grn, self.mem, self.res]
    }

    pub const fn get(&self, src: Src) -> bool {
        self.as_array()[src as usize]
    }
}

impl Default for Modules {
    fn default() -> Self {
        Self::DEFAULT
    }
}
