use crate::{Cell, Digit, Unit};

/// Length counts both strong and weak links. A chain starts and ends strong.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChainLimit(usize);

impl ChainLimit {
    pub const MIN: usize = 3;
    pub const MAX: usize = 11;
    pub const DEFAULT: Self = Self(9);
    /// Three bivalue cells already have their own technique, XY-Wing.
    pub const XY_MIN: usize = 7;

    pub fn new(length: usize) -> Option<Self> {
        ((Self::MIN..=Self::MAX).contains(&length) && length % 2 == 1).then_some(Self(length))
    }

    pub fn length(self) -> usize {
        self.0
    }
}

/// An oriented pair with exactly one true candidate. Consecutive pairs in a
/// chain are joined by a weak link between the exit and next entry candidate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StrongLink {
    Unit {
        unit: Unit,
        cells: [Cell; 2],
        digit: Digit,
    },
    Cell {
        cell: Cell,
        digits: [Digit; 2],
    },
}

impl StrongLink {
    pub fn ends(self) -> [(Cell, Digit); 2] {
        match self {
            Self::Unit { cells, digit, .. } => cells.map(|c| (c, digit)),
            Self::Cell { cell, digits } => digits.map(|d| (cell, d)),
        }
    }
}
