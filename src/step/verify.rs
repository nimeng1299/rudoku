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
            } => verify_subset(
                board,
                *unit,
                cells,
                digits,
                targets,
                matches!(self, Self::NakedPair { .. }),
            )?,
            Self::NakedTriple {
                unit,
                cells,
                digits,
                targets,
            }
            | Self::HiddenTriple {
                unit,
                cells,
                digits,
                targets,
            } => {
                verify_subset(
                    board,
                    *unit,
                    cells,
                    digits,
                    targets,
                    matches!(self, Self::NakedTriple { .. }),
                )?;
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

fn verify_subset<const N: usize>(
    board: &Board,
    unit: Unit,
    cells: &[Cell; N],
    digits: &[Digit; N],
    targets: &[(Cell, Digit)],
    naked: bool,
) -> Result<(), StepError> {
    if !cells.is_sorted_by(|a, b| a < b)
        || !digits.is_sorted_by(|a, b| a < b)
        || !cells.iter().all(|c| c.units().contains(&unit))
    {
        return Err(InvalidEvidence);
    }
    if naked {
        // Check every candidate of each witness and the exact union. An extra
        // cell confined to this group would lose all of its candidates.
        for cell in unit.cells() {
            let set = board.candidates(cell);
            let confined = !set.is_empty() && set.iter().all(|d| digits.contains(&d));
            if confined != cells.contains(&cell) || (confined && set.len() < 2) {
                return Err(InvalidEvidence);
            }
        }
        if !digits
            .iter()
            .all(|&d| cells.iter().any(|&c| board.candidates(c).contains(d)))
        {
            return Err(InvalidEvidence);
        }
    } else {
        // Reconstruct each digit's positions, including any outside the claim.
        for &digit in digits {
            let mut count = 0;
            for cell in positions(board, unit, digit) {
                if !cells.contains(&cell) {
                    return Err(InvalidEvidence);
                }
                count += 1;
            }
            if count < 2 {
                return Err(InvalidEvidence);
            }
        }
        if !cells
            .iter()
            .all(|&c| digits.iter().any(|&d| board.candidates(c).contains(d)))
        {
            return Err(InvalidEvidence);
        }
    }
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
    Ok(())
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
