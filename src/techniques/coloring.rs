//! For one digit, a unit with two positions connects opposite colors.

use super::units;
use crate::{Board, Cell, Digit, Step, Unit};

pub(super) fn find(board: &Board) -> Option<Step> {
    let mut best = None;
    for digit in Digit::all() {
        let edges: Vec<_> = units()
            .enumerate()
            .filter(|(_, unit)| board.position_mask(*unit, digit).count_ones() == 2)
            .map(|(rank, unit)| {
                let mut cells = board.positions(unit, digit);
                (rank, unit, [cells.next().unwrap(), cells.next().unwrap()])
            })
            .collect();
        let mut marks = [None; 81];
        for &(rank, _, [seed, _]) in &edges {
            if marks[seed.index()].is_some() {
                continue;
            }
            let Some((colors, links)) = component(seed, &edges, &mut marks) else {
                continue;
            };
            let conflicts = colors
                .each_ref()
                .map(|side| side.iter().any(|&a| side.iter().any(|&b| a.sees(b))));
            let targets = match conflicts {
                // Color wrap. All occurrences of the conflicting color are false.
                [true, false] => colors[0].clone(),
                [false, true] => colors[1].clone(),
                // Color trap. Do not combine evidence from different components.
                [false, false] => Cell::all()
                    .filter(|&cell| {
                        board.candidates(cell).contains(digit)
                            && colors.iter().all(|side| {
                                !side.contains(&cell) && side.iter().any(|&c| cell.sees(c))
                            })
                    })
                    .collect(),
                [true, true] => continue,
            };
            if let Some(&first) = targets.first() {
                let key = (links.len(), rank, digit, first);
                if best.as_ref().is_none_or(|(old, _)| key < *old) {
                    best = Some((
                        key,
                        Step::SimpleColoring {
                            digit,
                            colors,
                            links,
                            targets,
                        },
                    ));
                }
            }
        }
    }
    best.map(|(_, step)| step)
}

// Keep just the links that introduce a new cell. A second unit linking
// the same pair, or a closing edge in a cycle, needs no extra explanation.
fn component(
    seed: Cell,
    edges: &[(usize, Unit, [Cell; 2])],
    marks: &mut [Option<usize>; 81],
) -> Option<([Vec<Cell>; 2], Vec<Unit>)> {
    let mut colors = [vec![seed], Vec::new()];
    let mut links = Vec::new();
    let mut queue = std::collections::VecDeque::from([(seed, 0)]);
    marks[seed.index()] = Some(0);
    let mut consistent = true;
    while let Some((cell, side)) = queue.pop_front() {
        for &(_, unit, [a, b]) in edges {
            let other = if a == cell {
                b
            } else if b == cell {
                a
            } else {
                continue;
            };
            if let Some(existing) = marks[other.index()] {
                // Finish visiting even an odd cycle so none of it is reused.
                consistent &= existing != side;
            } else {
                marks[other.index()] = Some(1 - side);
                colors[1 - side].push(other);
                links.push(unit);
                queue.push_back((other, 1 - side));
            }
        }
    }
    for side in &mut colors {
        side.sort_unstable();
    }
    consistent.then_some((colors, links))
}
