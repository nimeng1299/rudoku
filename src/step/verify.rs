use crate::{Board, Cell, ChainLimit, Digit, Step, StepError, StrongLink, Unit, UnitKind, Value};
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
            Self::XWing {
                bases,
                covers,
                digit,
                targets,
            } => verify_x_wing(board, *bases, *covers, *digit, targets)?,
            Self::XYWing {
                pivot,
                wings: [a, b],
                digits: [x, y, z],
                targets,
            } => {
                if x >= y
                    || x == z
                    || y == z
                    || !pivot.sees(*a)
                    || !pivot.sees(*b)
                    || board.candidates(*pivot) != [*x, *y].into_iter().collect()
                    || board.candidates(*a) != [*x, *z].into_iter().collect()
                    || board.candidates(*b) != [*y, *z].into_iter().collect()
                {
                    return Err(InvalidEvidence);
                }
                let affected = Cell::all()
                    .filter(|&c| c.sees(*a) && c.sees(*b) && board.candidates(c).contains(*z));
                if targets.is_empty() || !affected.eq(targets.iter().copied()) {
                    return Err(InvalidEffects);
                }
            }
            Self::SimpleColoring {
                digit,
                colors,
                links,
                targets,
            } => {
                verify_coloring(board, *digit, colors, links, targets)?;
            }
            Self::XChain {
                digit,
                links,
                targets,
            }
            | Self::XYChain {
                digit,
                links,
                targets,
            } => {
                verify_chain(
                    board,
                    *digit,
                    links,
                    targets,
                    matches!(self, Self::XYChain { .. }),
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

fn verify_chain(
    board: &Board,
    digit: Digit,
    links: &[StrongLink],
    targets: &[Cell],
    xy: bool,
) -> Result<(), StepError> {
    let min = if xy {
        ChainLimit::XY_MIN
    } else {
        ChainLimit::MIN
    };
    if !(min.div_ceil(2)..=ChainLimit::MAX.div_ceil(2)).contains(&links.len()) {
        return Err(InvalidEvidence);
    }
    let (first, start_digit) = links[0].ends()[0];
    let (last, end_digit) = links[links.len() - 1].ends()[1];
    if start_digit != digit || end_digit != digit {
        return Err(InvalidEvidence);
    }
    let mut seen = [false; 81];
    let mut previous: Option<(Cell, Digit)> = None;
    for &link in links {
        let [entry, exit] = link.ends();
        if let Some((cell, d)) = previous
            && (d != entry.1 || !cell.sees(entry.0))
        {
            return Err(InvalidEvidence);
        }
        match link {
            StrongLink::Unit {
                unit,
                cells: [a, b],
                digit: d,
            } if !xy => {
                if d != digit
                    || a == b
                    || seen[a.index()]
                    || seen[b.index()]
                    || !positions(board, unit, digit).eq([a.min(b), a.max(b)])
                {
                    return Err(InvalidEvidence);
                }
                seen[a.index()] = true;
                seen[b.index()] = true;
            }
            StrongLink::Cell {
                cell,
                digits: [a, b],
            } if xy => {
                if seen[cell.index()]
                    || a == b
                    || !board.candidates(cell).iter().eq([a.min(b), a.max(b)])
                {
                    return Err(InvalidEvidence);
                }
                seen[cell.index()] = true;
            }
            _ => return Err(InvalidEvidence),
        }
        previous = Some(exit);
    }
    let affected = Cell::all().filter(|&c| {
        !seen[c.index()] && c.sees(first) && c.sees(last) && board.candidates(c).contains(digit)
    });
    if targets.is_empty() || !affected.eq(targets.iter().copied()) {
        return Err(InvalidEffects);
    }
    Ok(())
}

fn verify_coloring(
    board: &Board,
    digit: Digit,
    colors: &[Vec<Cell>; 2],
    links: &[Unit],
    targets: &[Cell],
) -> Result<(), StepError> {
    // Rebuild the component from the cited units alone. Each additional
    // pair must extend the proof, never start a separate component.
    let pair = |unit| {
        let mut cells = positions(board, unit, digit);
        let ends = (cells.next()?, cells.next()?);
        cells.next().is_none().then_some(ends)
    };
    let mut marks = [None; 81];
    for (i, &unit) in links.iter().enumerate() {
        let (a, b) = pair(unit).ok_or(InvalidEvidence)?;
        match (marks[a.index()], marks[b.index()]) {
            (None, None) if i == 0 => {
                marks[a.index()] = Some(0);
                marks[b.index()] = Some(1);
            }
            (Some(side), None) => marks[b.index()] = Some(1 - side),
            (None, Some(side)) => marks[a.index()] = Some(1 - side),
            _ => return Err(InvalidEvidence),
        }
    }
    for (side, cells) in colors.iter().enumerate() {
        let actual = Cell::all().filter(|c| marks[c.index()] == Some(side));
        if cells.is_empty() || !actual.eq(cells.iter().copied()) {
            return Err(InvalidEvidence);
        }
    }
    // Check all other units for missing branches, odd cycles and same-color conflicts.
    let mut conflict = [false; 2];
    for unit in Unit::all() {
        if let Some((a, b)) = pair(unit) {
            match (marks[a.index()], marks[b.index()]) {
                (None, None) | (Some(0), Some(1)) | (Some(1), Some(0)) => {}
                _ => return Err(InvalidEvidence),
            }
        }
        let mut seen = [false; 2];
        for cell in unit.cells() {
            if let Some(side) = marks[cell.index()] {
                conflict[side] |= seen[side];
                seen[side] = true;
            }
        }
    }
    if conflict == [true, true] {
        return Err(InvalidEvidence);
    }
    let affected = Cell::all().filter(|&cell| {
        if let Some(side) = marks[cell.index()] {
            return conflict[side];
        }
        if conflict != [false, false] || !board.candidates(cell).contains(digit) {
            return false;
        }
        let mut visible = [false; 2];
        for peer in cell.peers() {
            if let Some(side) = marks[peer.index()] {
                visible[side] = true;
            }
        }
        visible == [true, true]
    });
    if targets.is_empty() || !affected.eq(targets.iter().copied()) {
        return Err(InvalidEffects);
    }
    Ok(())
}

fn verify_x_wing(
    board: &Board,
    bases: [Unit; 2],
    covers: [Unit; 2],
    digit: Digit,
    targets: &[Cell],
) -> Result<(), StepError> {
    use UnitKind::{Column, Row};

    let ordered_pair = |[a, b]: [Unit; 2]| a.kind() == b.kind() && a.index() < b.index();
    if !ordered_pair(bases)
        || !ordered_pair(covers)
        || !matches!(
            (bases[0].kind(), covers[0].kind()),
            (Row, Column) | (Column, Row)
        )
    {
        return Err(InvalidEvidence);
    }

    // Check all 18 cells, including any additional position outside the rectangle.
    let on_cover = |cell: Cell| cell.units().iter().any(|unit| covers.contains(unit));
    for base in bases {
        for cell in base.cells() {
            if board.candidates(cell).contains(digit) != on_cover(cell) {
                return Err(InvalidEvidence);
            }
        }
    }
    let affected = Cell::all().filter(|&cell| {
        on_cover(cell)
            && !cell.units().iter().any(|unit| bases.contains(unit))
            && board.candidates(cell).contains(digit)
    });
    if targets.is_empty() || !affected.eq(targets.iter().copied()) {
        return Err(InvalidEffects);
    }
    Ok(())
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
