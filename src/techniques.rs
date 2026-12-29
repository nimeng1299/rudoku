//! Read-only recognition. Only look for more complex patterns if the simpler ones fail.

use crate::{Board, Cell, Step, Unit, UnitKind};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Techniques {
    pub naked_single: bool,
    pub pointing: bool,
}

impl Default for Techniques {
    fn default() -> Self {
        Self {
            naked_single: true,
            pointing: true,
        }
    }
}

impl Techniques {
    pub(crate) fn find(self, board: &Board) -> Option<Step> {
        if self.naked_single
            && let Some(step) = naked_single(board)
        {
            return Some(step);
        }
        if self.pointing {
            return pointing(board);
        }
        None
    }
}

fn naked_single(board: &Board) -> Option<Step> {
    let (digit, cell) = Cell::all()
        .filter_map(|cell| board.candidates(cell).single().map(|digit| (digit, cell)))
        .min()?;
    let peers = cell
        .peers()
        .filter(|&peer| board.candidates(peer).contains(digit))
        .collect();
    Some(Step::NakedSingle { cell, digit, peers })
}

fn pointing(board: &Board) -> Option<Step> {
    let mut best = None;
    for block in Unit::all().filter(|u| u.kind() == UnitKind::Block) {
        for digit in board.missing(block).iter() {
            let positions: Vec<_> = board.positions(block, digit).collect();
            // One position is a hidden single, a separate technique.
            if !(2..=3).contains(&positions.len()) {
                continue;
            }
            let [row, column, _] = positions[0].units();
            let line = if positions.iter().all(|c| c.row() == row.index()) {
                row
            } else if positions.iter().all(|c| c.col() == column.index()) {
                column
            } else {
                continue;
            };
            let targets: Vec<_> = board
                .positions(line, digit)
                .filter(|c| c.block() != block.index())
                .collect();
            if targets.is_empty() {
                continue;
            }
            // Blocks and digits are already in order. Prefer two witnesses to three.
            let pair = positions.len() == 2;
            let step = Step::Pointing {
                block,
                line,
                digit,
                positions,
                targets,
            };
            if pair {
                return Some(step);
            }
            best.get_or_insert(step);
        }
    }
    best
}
