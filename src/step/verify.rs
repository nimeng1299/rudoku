use crate::{Board, Cell, Digit, Step, StepError, Unit, UnitKind, Value};
use StepError::{InvalidEffects, InvalidEvidence};

/// Reconstruct all usable positions directly from the pre-step cells, without
/// using the recognizer's position index.
fn positions(board: &Board, unit: Unit, digit: Digit) -> impl Iterator<Item = Cell> {
    unit.cells()
        .into_iter()
        .filter(move |&cell| board.candidates(cell).contains(digit))
}

impl Step {
    pub fn verify(&self, board: &Board) -> Result<(), StepError> {
        match self {
            Self::FullHouse {
                unit, cell, digit, ..
            } => {
                let empty = unit
                    .cells()
                    .into_iter()
                    .filter(|&c| board.value(c) == Value::Empty);
                if !empty.eq([*cell]) || !board.missing(*unit).iter().eq([*digit]) {
                    return Err(InvalidEvidence);
                }
            }
            Self::NakedSingle { cell, digit, .. } => {
                if !board.candidates(*cell).iter().eq([*digit]) {
                    return Err(InvalidEvidence);
                }
            }
            Self::HiddenSingle {
                unit, cell, digit, ..
            } => {
                if !board.missing(*unit).contains(*digit)
                    || !positions(board, *unit, *digit).eq([*cell])
                {
                    return Err(InvalidEvidence);
                }
            }
            Self::Pointing {
                block,
                line,
                digit,
                positions,
                targets,
            }
            | Self::Claiming {
                block,
                line,
                digit,
                positions,
                targets,
            } => {
                if block.kind() != UnitKind::Block || line.kind() == UnitKind::Block {
                    return Err(InvalidEvidence);
                }
                let (source, destination) = if matches!(self, Self::Pointing { .. }) {
                    (*block, *line)
                } else {
                    (*line, *block)
                };
                verify_lock(board, source, destination, *digit, positions, targets)?;
            }
            Self::NakedPair {
                unit,
                cells,
                digits,
                targets,
            }
            | Self::HiddenPair {
                unit,
                cells,
                digits,
                targets,
            } => {
                let naked = matches!(self, Self::NakedPair { .. });
                if cells[0] >= cells[1] || digits[0] >= digits[1] {
                    return Err(InvalidEvidence);
                }
                if naked {
                    let matching = unit
                        .cells()
                        .into_iter()
                        .filter(|&cell| board.candidates(cell).iter().eq(*digits));
                    if !matching.eq(*cells) {
                        return Err(InvalidEvidence);
                    }
                } else if !digits
                    .iter()
                    .all(|&d| positions(board, *unit, d).eq(*cells))
                {
                    return Err(InvalidEvidence);
                }
                // Naked pairs remove their digits elsewhere. Hidden pairs remove
                // every other digit inside the two cells. Check the entire unit.
                let affected = unit
                    .cells()
                    .into_iter()
                    .filter(|cell| cells.contains(cell) != naked)
                    .flat_map(|cell| {
                        board
                            .candidates(cell)
                            .iter()
                            .filter(|d| digits.contains(d) == naked)
                            .map(move |digit| (cell, digit))
                    });
                if targets.is_empty() || !affected.eq(targets.iter().copied()) {
                    return Err(InvalidEffects);
                }
            }
        }
        if let Some((cell, digit, peers)) = self.placement() {
            if board.value(cell) != Value::Empty || !board.candidates(cell).contains(digit) {
                return Err(InvalidEvidence);
            }
            let affected = Cell::all()
                .filter(|&other| cell.sees(other) && board.candidates(other).contains(digit));
            if !affected.eq(peers.iter().copied()) {
                return Err(InvalidEffects);
            }
        }
        Ok(())
    }
}

fn verify_lock(
    board: &Board,
    source: Unit,
    destination: Unit,
    digit: Digit,
    witnesses: &[Cell],
    targets: &[Cell],
) -> Result<(), StepError> {
    if !(2..=3).contains(&witnesses.len())
        || !positions(board, source, digit).eq(witnesses.iter().copied())
        || !witnesses
            .iter()
            .all(|cell| cell.units().contains(&destination))
    {
        return Err(InvalidEvidence);
    }
    let affected =
        positions(board, destination, digit).filter(|cell| !cell.units().contains(&source));
    if targets.is_empty() || !affected.eq(targets.iter().copied()) {
        return Err(InvalidEffects);
    }
    Ok(())
}
