use std::fmt;

/// A Sudoku digit, always in 1..=9.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Digit(u8);

impl Digit {
    pub const fn new(n: u8) -> Option<Self> {
        if n >= 1 && n <= 9 {
            Some(Self(n))
        } else {
            None
        }
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (1..=9).map(Self)
    }

    pub fn get(self) -> u8 {
        self.0
    }

    pub fn index(self) -> usize {
        (self.0 - 1) as usize
    }
}

impl fmt::Display for Digit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.get().fmt(f)
    }
}

/// The low nine bits represent digits 1 through 9 in ascending order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Candidates(u16);

impl FromIterator<Digit> for Candidates {
    fn from_iter<T: IntoIterator<Item = Digit>>(digits: T) -> Self {
        Self(
            digits
                .into_iter()
                .fold(0, |mask, digit| mask | (1 << digit.index())),
        )
    }
}

impl Candidates {
    pub const EMPTY: Self = Self(0);
    pub const ALL: Self = Self(0x1ff);

    pub fn contains(self, digit: Digit) -> bool {
        self.0 & (1 << digit.index()) != 0
    }

    pub fn toggle(&mut self, digit: Digit) {
        self.0 ^= 1 << digit.index();
    }

    pub fn len(self) -> usize {
        self.0.count_ones() as usize
    }

    pub fn is_empty(self) -> bool {
        self == Self::EMPTY
    }

    pub fn iter(self) -> impl Iterator<Item = Digit> {
        Digit::all().filter(move |&digit| self.contains(digit))
    }

    pub fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub fn single(self) -> Option<Digit> {
        self.0
            .is_power_of_two()
            .then(|| Digit(self.0.trailing_zeros() as u8 + 1))
    }

    pub(crate) fn remove(&mut self, digit: Digit) {
        self.0 &= !(1 << digit.index());
    }
}
