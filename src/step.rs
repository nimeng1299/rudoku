use std::fmt;

use crate::{Board, Cell, Change, ChangeError, Digit, StepId, Unit, UnitKind, Value};

/// Evidence and all effects of one deduction. Cell lists are in row-major order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Step {
    NakedSingle {
        cell: Cell,
        digit: Digit,
        /// Peers losing this candidate as a direct result of the placement.
        peers: Vec<Cell>,
    },
    Pointing {
        block: Unit,
        line: Unit,
        digit: Digit,
        /// All positions for the digit in the block.
        positions: Vec<Cell>,
        /// All positions for it on the line outside the block.
        targets: Vec<Cell>,
    },
}

/// Additional facts explaining why the other positions/digits are unavailable.
/// Look up filled cells on the pre-step snapshot for their value and origin.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Support {
    pub occupied: Vec<Cell>,
    pub blockers: Vec<Cell>,
    pub exclusions: Vec<(Cell, Digit, StepId)>,
}

impl Support {
    fn explain_absence(&mut self, board: &Board, cell: Cell, digit: Digit) {
        if let Some(by) = board.blockers(cell, digit).next() {
            if !self.blockers.contains(&by) {
                self.blockers.push(by);
            }
        } else if let Some(step) = board.excluded_by(cell, digit) {
            self.exclusions.push((cell, digit, step));
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StepError {
    StaleProposal,
    InvalidEvidence,
    InvalidEffects,
    Change(ChangeError),
}

impl fmt::Display for StepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StaleProposal => write!(f, "提示已失效，请重新请求下一步"),
            Self::InvalidEvidence => write!(f, "步骤复核失败，证据与当前盘面不符"),
            Self::InvalidEffects => write!(f, "步骤复核失败，受影响的候选与预期不符"),
            Self::Change(error) => write!(f, "步骤校验失败，{error}"),
        }
    }
}

impl std::error::Error for StepError {}

fn coordinates(cells: &[Cell]) -> String {
    cells
        .iter()
        .map(Cell::to_string)
        .collect::<Vec<_>>()
        .join("、")
}

impl Step {
    /// Collect one witness for each exclusion on the verified, unchanged board.
    pub(crate) fn support(&self, board: &Board) -> Support {
        let mut support = Support::default();
        match self {
            Self::NakedSingle { cell, digit, .. } => {
                for other in Digit::all().filter(|d| d != digit) {
                    support.explain_absence(board, *cell, other);
                }
            }
            Self::Pointing {
                block,
                digit,
                positions,
                ..
            } => {
                for cell in block.cells() {
                    if board.value(cell) != Value::Empty {
                        support.occupied.push(cell);
                    } else if !positions.contains(&cell) {
                        support.explain_absence(board, cell, *digit);
                    }
                }
            }
        }
        support
    }

    pub fn technique(&self) -> &'static str {
        match self {
            Self::NakedSingle { .. } => "唯一候选",
            Self::Pointing { .. } => "宫内锁定",
        }
    }

    /// Direct attention to the evidence without naming the conclusion.
    pub fn hint(&self) -> String {
        match self {
            Self::NakedSingle { cell, .. } => format!("看看 {cell}，还剩几个候选？"),
            Self::Pointing { block, digit, .. } => {
                format!("看看{block}，哪些格子还能放 {digit}？")
            }
        }
    }

    pub fn reason(&self) -> String {
        match self {
            Self::NakedSingle { cell, digit, .. } => format!("{cell} 只剩候选 {digit}。"),
            Self::Pointing {
                block,
                line,
                digit,
                positions,
                ..
            } => format!(
                "{block}必须有一个 {digit}，只有 {} 能放。它们都在{line}，而{line}只能出现一次 {digit}。",
                coordinates(positions)
            ),
        }
    }

    pub fn action(&self) -> String {
        match self {
            Self::NakedSingle { cell, digit, .. } => format!("在 {cell} 填入 {digit}"),
            Self::Pointing { digit, targets, .. } => {
                format!("删除 {} 的候选 {digit}", coordinates(targets))
            }
        }
    }

    /// Independently check the premise and exact effect lists against the
    /// pre-step cells, without relying on the recognizer's position index.
    pub fn verify(&self, board: &Board) -> Result<(), StepError> {
        match self {
            Self::NakedSingle { cell, digit, peers } => {
                if board.value(*cell) != Value::Empty
                    || !board.candidates(*cell).iter().eq([*digit])
                {
                    return Err(StepError::InvalidEvidence);
                }
                let affected = Cell::all()
                    .filter(|&other| cell.sees(other) && board.candidates(other).contains(*digit));
                if !affected.eq(peers.iter().copied()) {
                    return Err(StepError::InvalidEffects);
                }
            }
            Self::Pointing {
                block,
                line,
                digit,
                positions,
                targets,
            } => {
                let possible = |cell: &Cell| board.candidates(*cell).contains(*digit);
                let in_block = block.cells().into_iter().filter(possible);
                if block.kind() != UnitKind::Block
                    || !matches!(line.kind(), UnitKind::Row | UnitKind::Column)
                    || !board.missing(*block).contains(*digit)
                    || !(2..=3).contains(&positions.len())
                    || !in_block.eq(positions.iter().copied())
                    || !positions.iter().all(|cell| cell.units().contains(line))
                {
                    return Err(StepError::InvalidEvidence);
                }
                let affected = line
                    .cells()
                    .into_iter()
                    .filter(possible)
                    .filter(|cell| !cell.units().contains(block));
                if targets.is_empty() || !affected.eq(targets.iter().copied()) {
                    return Err(StepError::InvalidEffects);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn apply(&self, board: &Board) -> Result<Board, StepError> {
        self.verify(board)?;
        match self {
            Self::NakedSingle { cell, digit, .. } => board.after(Change::Place(*cell, *digit)),
            Self::Pointing { digit, targets, .. } => {
                let removals: Vec<_> = targets.iter().map(|&cell| (cell, *digit)).collect();
                board.after(Change::Eliminate(&removals))
            }
        }
        .map_err(StepError::Change)
    }
}
