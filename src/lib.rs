//! Standard 9×9 Sudoku facts and step-by-step reasoning, independent of the UI.
//! Parse a [Board] from text and use a [Session] to request and confirm one step at a time.

mod candidates;
mod chain;
mod geometry;
mod input;
mod session;
mod step;
mod techniques;

pub use candidates::{Candidates, Digit};
pub use chain::{ChainLimit, StrongLink};
pub use geometry::{Cell, Unit, UnitKind};
pub use input::InputError;
pub use session::{NextStep, Proposal, Record, Session};
pub use step::{Step, StepError, Support};
pub use techniques::{Technique, Techniques};

use std::fmt;

/// One-based step number within the current line of play.
pub type StepId = u16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Value {
    Empty,
    Given(Digit),
    Placed { digit: Digit, step: StepId },
}

impl Value {
    pub fn digit(self) -> Option<Digit> {
        match self {
            Self::Empty => None,
            Self::Given(digit) | Self::Placed { digit, .. } => Some(digit),
        }
    }
}

/// A single conclusion. Ordinary peer removals follow from a placement automatically.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Change<'a> {
    Place(Cell, Digit),
    Eliminate(&'a [(Cell, Digit)]),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Contradiction {
    Duplicate {
        unit: Unit,
        digit: Digit,
        first: Cell,
        second: Cell,
    },
    NoCandidates(Cell),
    NoPosition(Unit, Digit),
}

impl fmt::Display for Contradiction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Duplicate {
                unit,
                digit,
                first,
                second,
            } => write!(f, "{unit}的 {first} 和 {second} 重复填写了 {digit}"),
            Self::NoCandidates(cell) => write!(f, "{cell} 没有可用候选"),
            Self::NoPosition(unit, digit) => write!(f, "{unit}缺少数字 {digit}，且没有可放位置"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    /// Passing local checks makes no claim about solvability or uniqueness.
    Incomplete,
    Complete,
    Contradiction(Contradiction),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChangeError {
    EmptyElimination,
    NotCandidate(Cell, Digit),
    Contradiction(Contradiction),
}

impl fmt::Display for ChangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyElimination => write!(f, "没有指定要删除的候选"),
            Self::NotCandidate(cell, digit) => write!(f, "{cell} 没有候选 {digit}"),
            Self::Contradiction(reason) => reason.fmt(f),
        }
    }
}

impl std::error::Error for ChangeError {}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Facts {
    values: [Value; 81],
    excluded_by: [[Option<StepId>; 9]; 81],
    step: StepId,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Board {
    facts: Facts,
    base: [Candidates; 81],
    effective: [Candidates; 81],
    missing: [Candidates; 27],
    // One bit per local position in Unit::cells(), indexed by unit and digit.
    positions: [[u16; 9]; 27],
}

impl Board {
    /// Check the givens before starting a fresh board. A well-formed puzzle
    /// can still have a local contradiction, reported by [Board::status].
    pub fn from_givens(givens: [Option<Digit>; 81]) -> Result<Self, InputError> {
        input::validate_givens(&givens)?;
        Ok(Self::from_givens_unchecked(givens))
    }

    /// Build a board from visible digits without checking for duplicate peers.
    ///
    /// The editor uses this to keep an entered conflict visible and highlight
    /// it in the UI. Puzzle imports should use [Self::from_givens] instead.
    pub fn from_givens_unchecked(givens: [Option<Digit>; 81]) -> Self {
        Self::from_facts(Facts {
            values: givens.map(|d| d.map_or(Value::Empty, Value::Given)),
            excluded_by: [[None; 9]; 81],
            step: 0,
        })
    }

    fn from_facts(facts: Facts) -> Self {
        let mut missing = [Candidates::ALL; 27];
        for cell in Cell::all() {
            if let Some(digit) = facts.values[cell.index()].digit() {
                for unit in cell.units() {
                    missing[unit.slot()].remove(digit);
                }
            }
        }

        let mut base = [Candidates::EMPTY; 81];
        for cell in Cell::all() {
            if facts.values[cell.index()] == Value::Empty {
                let [row, col, block] = cell.units().map(|u| missing[u.slot()]);
                base[cell.index()] = row.intersection(col).intersection(block);
            }
        }

        let mut effective = base;
        for (set, excluded) in effective.iter_mut().zip(&facts.excluded_by) {
            for digit in Digit::all() {
                if excluded[digit.index()].is_some() {
                    set.remove(digit);
                }
            }
        }

        let mut positions = [[0; 9]; 27];
        for unit in Unit::all() {
            for (pos, cell) in unit.cells().into_iter().enumerate() {
                for digit in effective[cell.index()].iter() {
                    positions[unit.slot()][digit.index()] |= 1 << pos;
                }
            }
        }
        Self {
            facts,
            base,
            effective,
            missing,
            positions,
        }
    }

    pub fn value(&self, cell: Cell) -> Value {
        self.facts.values[cell.index()]
    }

    /// All visible digits, including placements from the current line of play.
    pub fn digits(&self) -> [Option<Digit>; 81] {
        self.facts.values.map(Value::digit)
    }

    pub fn givens(&self) -> [Option<Digit>; 81] {
        self.facts.values.map(|value| match value {
            Value::Given(digit) => Some(digit),
            _ => None,
        })
    }

    pub fn filled_count(&self) -> usize {
        self.facts
            .values
            .iter()
            .filter(|&&v| v != Value::Empty)
            .count()
    }

    pub fn step_count(&self) -> StepId {
        self.facts.step
    }

    /// Filled cells have empty candidate sets in both views.
    pub fn base_candidates(&self, cell: Cell) -> Candidates {
        self.base[cell.index()]
    }

    pub fn candidates(&self, cell: Cell) -> Candidates {
        self.effective[cell.index()]
    }

    /// Only explicit eliminations have a step here. For ordinary exclusions
    /// caused by filled cells, see [Board::blockers].
    pub fn excluded_by(&self, cell: Cell, digit: Digit) -> Option<StepId> {
        self.facts.excluded_by[cell.index()][digit.index()]
    }

    /// Visible cells already holding this digit. [Board::value] distinguishes
    /// original givens from placements and their source steps.
    pub fn blockers(&self, cell: Cell, digit: Digit) -> impl Iterator<Item = Cell> {
        cell.peers()
            .filter(move |&peer| self.value(peer).digit() == Some(digit))
    }

    pub fn missing(&self, unit: Unit) -> Candidates {
        self.missing[unit.slot()]
    }

    // For a row the bits name columns, and for a column they name rows.
    pub(crate) fn position_mask(&self, unit: Unit, digit: Digit) -> u16 {
        self.positions[unit.slot()][digit.index()]
    }

    pub fn positions(&self, unit: Unit, digit: Digit) -> impl Iterator<Item = Cell> {
        let mask = self.position_mask(unit, digit);
        unit.cells()
            .into_iter()
            .enumerate()
            .filter_map(move |(i, cell)| (mask & (1 << i) != 0).then_some(cell))
    }

    /// Report the first contradiction, preferring duplicate givens, then an empty cell.
    pub fn status(&self) -> Status {
        for unit in Unit::all() {
            let mut seen = [None; 9];
            for cell in unit.cells() {
                if let Some(digit) = self.value(cell).digit()
                    && let Some(first) = seen[digit.index()].replace(cell)
                {
                    return Status::Contradiction(Contradiction::Duplicate {
                        unit,
                        digit,
                        first,
                        second: cell,
                    });
                }
            }
        }
        for cell in Cell::all() {
            if self.value(cell) == Value::Empty && self.candidates(cell).is_empty() {
                return Status::Contradiction(Contradiction::NoCandidates(cell));
            }
        }
        for unit in Unit::all() {
            for digit in self.missing(unit).iter() {
                if self.position_mask(unit, digit) == 0 {
                    return Status::Contradiction(Contradiction::NoPosition(unit, digit));
                }
            }
        }
        if self.filled_count() == 81 {
            Status::Complete
        } else {
            Status::Incomplete
        }
    }

    /// Apply one already justified conclusion atomically. Check targets and
    /// local constraints here, leaving technique verification to the caller.
    pub fn after(&self, change: Change<'_>) -> Result<Self, ChangeError> {
        if let Status::Contradiction(reason) = self.status() {
            return Err(ChangeError::Contradiction(reason));
        }
        let mut facts = self.facts.clone();
        // At least one of the 729 possible cell-digit pairs disappears per step.
        facts.step += 1;
        match change {
            Change::Place(cell, digit) => {
                if !self.candidates(cell).contains(digit) {
                    return Err(ChangeError::NotCandidate(cell, digit));
                }
                facts.values[cell.index()] = Value::Placed {
                    digit,
                    step: facts.step,
                };
            }
            Change::Eliminate([]) => return Err(ChangeError::EmptyElimination),
            Change::Eliminate(targets) => {
                for &(cell, digit) in targets {
                    let source = &mut facts.excluded_by[cell.index()][digit.index()];
                    if !self.candidates(cell).contains(digit) || source.is_some() {
                        return Err(ChangeError::NotCandidate(cell, digit));
                    }
                    *source = Some(facts.step);
                }
            }
        }
        let next = Self::from_facts(facts);
        if let Status::Contradiction(reason) = next.status() {
            return Err(ChangeError::Contradiction(reason));
        }
        Ok(next)
    }
}
