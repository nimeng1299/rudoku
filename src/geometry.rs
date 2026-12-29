use std::fmt;

/// A cell in row-major order. Coordinates are zero-based, labels start at 1.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Cell(u8);

impl Cell {
    pub const fn new(row: usize, col: usize) -> Option<Self> {
        if row < 9 && col < 9 {
            Some(Self((row * 9 + col) as u8))
        } else {
            None
        }
    }

    pub fn all() -> impl ExactSizeIterator<Item = Self> {
        (0..81).map(Self)
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }

    pub fn row(self) -> usize {
        self.index() / 9
    }

    pub fn col(self) -> usize {
        self.index() % 9
    }

    pub fn block(self) -> usize {
        self.row() / 3 * 3 + self.col() / 3
    }

    pub fn units(self) -> [Unit; 3] {
        [
            Unit(UnitKind::Row, self.row()),
            Unit(UnitKind::Column, self.col()),
            Unit(UnitKind::Block, self.block()),
        ]
    }

    pub fn sees(self, other: Self) -> bool {
        self.shared_unit(other).is_some()
    }

    /// One reason for visibility, preferring a shared line to a shared block.
    pub fn shared_unit(self, other: Self) -> Option<Unit> {
        if self == other {
            None
        } else if self.row() == other.row() {
            Some(Unit(UnitKind::Row, self.row()))
        } else if self.col() == other.col() {
            Some(Unit(UnitKind::Column, self.col()))
        } else if self.block() == other.block() {
            Some(Unit(UnitKind::Block, self.block()))
        } else {
            None
        }
    }

    /// Each visible cell occurs once, even when it shares two units.
    pub fn peers(self) -> impl Iterator<Item = Self> {
        Self::all().filter(move |&other| self.sees(other))
    }
}

impl fmt::Display for Cell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "R{}C{}", self.row() + 1, self.col() + 1)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum UnitKind {
    Row,
    Column,
    Block,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Unit(UnitKind, usize);

impl Unit {
    /// Rows, columns and blocks are numbered 0..9. Blocks run in row-major order.
    pub fn new(kind: UnitKind, index: usize) -> Option<Self> {
        (index < 9).then_some(Self(kind, index))
    }

    pub fn all() -> impl Iterator<Item = Self> {
        [UnitKind::Row, UnitKind::Column, UnitKind::Block]
            .into_iter()
            .flat_map(|kind| (0..9).map(move |i| Self(kind, i)))
    }

    pub fn kind(self) -> UnitKind {
        self.0
    }

    pub fn index(self) -> usize {
        self.1
    }

    pub(crate) fn slot(self) -> usize {
        self.kind() as usize * 9 + self.index()
    }

    pub fn cells(self) -> [Cell; 9] {
        let i = self.index();
        std::array::from_fn(|pos| {
            let (row, col) = match self.kind() {
                UnitKind::Row => (i, pos),
                UnitKind::Column => (pos, i),
                UnitKind::Block => (i / 3 * 3 + pos / 3, i % 3 * 3 + pos % 3),
            };
            Cell::new(row, col).unwrap()
        })
    }
}

impl fmt::Display for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self.kind() {
            UnitKind::Row => "行",
            UnitKind::Column => "列",
            UnitKind::Block => "宫",
        };
        write!(f, "第 {} {name}", self.index() + 1)
    }
}
