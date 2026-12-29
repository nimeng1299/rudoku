//! Read-only recognition. Stop at the first enabled technique that makes progress.

use crate::{Board, Cell, Digit, Step, Unit, UnitKind};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Technique {
    FullHouse,
    NakedSingle,
    HiddenSingle,
    Pointing,
    Claiming,
    NakedPair,
    HiddenPair,
}

impl Technique {
    pub fn name(self) -> &'static str {
        match self {
            Self::FullHouse => "最后一格",
            Self::NakedSingle => "唯一候选",
            Self::HiddenSingle => "唯一位置",
            Self::Pointing => "宫内锁定",
            Self::Claiming => "行列指向宫",
            Self::NakedPair => "显性数对",
            Self::HiddenPair => "隐性数对",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Techniques {
    pub full_house: bool,
    pub naked_single: bool,
    pub hidden_single: bool,
    pub pointing: bool,
    pub claiming: bool,
    pub naked_pair: bool,
    pub hidden_pair: bool,
}

impl Default for Techniques {
    fn default() -> Self {
        Self {
            full_house: true,
            naked_single: true,
            hidden_single: true,
            pointing: true,
            claiming: true,
            naked_pair: true,
            hidden_pair: true,
        }
    }
}

impl Techniques {
    pub const NONE: Self = Self {
        full_house: false,
        naked_single: false,
        hidden_single: false,
        pointing: false,
        claiming: false,
        naked_pair: false,
        hidden_pair: false,
    };

    /// One order for the settings dialog, search and reporting.
    pub fn options(&mut self) -> [(Technique, &mut bool); 7] {
        [
            (Technique::FullHouse, &mut self.full_house),
            (Technique::NakedSingle, &mut self.naked_single),
            (Technique::HiddenSingle, &mut self.hidden_single),
            (Technique::Pointing, &mut self.pointing),
            (Technique::Claiming, &mut self.claiming),
            (Technique::NakedPair, &mut self.naked_pair),
            (Technique::HiddenPair, &mut self.hidden_pair),
        ]
    }

    pub fn enabled(mut self) -> impl Iterator<Item = Technique> {
        self.options()
            .map(|(kind, enabled)| enabled.then_some(kind))
            .into_iter()
            .flatten()
    }

    pub(crate) fn find(self, board: &Board) -> Option<Step> {
        self.enabled().find_map(|kind| match kind {
            Technique::FullHouse => full_house(board),
            Technique::NakedSingle => naked_single(board),
            Technique::HiddenSingle => hidden_single(board),
            Technique::Pointing | Technique::Claiming => locked(board, kind),
            Technique::NakedPair | Technique::HiddenPair => pair(board, kind),
        })
    }
}

// Presentation order differs from the storage order of Board's indices.
fn units() -> impl Iterator<Item = Unit> {
    [UnitKind::Block, UnitKind::Row, UnitKind::Column]
        .into_iter()
        .flat_map(|kind| (0..9).map(move |i| Unit::new(kind, i).unwrap()))
}

fn affected_peers(board: &Board, cell: Cell, digit: Digit) -> Vec<Cell> {
    cell.peers()
        .filter(|&peer| board.candidates(peer).contains(digit))
        .collect()
}

fn full_house(board: &Board) -> Option<Step> {
    units().find_map(|unit| {
        let digit = board.missing(unit).single()?;
        let cell = board.positions(unit, digit).next()?;
        Some(Step::FullHouse {
            unit,
            cell,
            digit,
            peers: affected_peers(board, cell, digit),
        })
    })
}

fn naked_single(board: &Board) -> Option<Step> {
    let (digit, cell) = Cell::all()
        .filter_map(|cell| board.candidates(cell).single().map(|digit| (digit, cell)))
        .min()?;
    Some(Step::NakedSingle {
        cell,
        digit,
        peers: affected_peers(board, cell, digit),
    })
}

fn hidden_single(board: &Board) -> Option<Step> {
    for unit in units() {
        for digit in board.missing(unit).iter() {
            let mut positions = board.positions(unit, digit);
            if let Some(cell) = positions.next()
                && positions.next().is_none()
            {
                return Some(Step::HiddenSingle {
                    unit,
                    digit,
                    cell,
                    peers: affected_peers(board, cell, digit),
                });
            }
        }
    }
    None
}

fn locked(board: &Board, kind: Technique) -> Option<Step> {
    let pointing = kind == Technique::Pointing;
    let mut best = None;
    for source in units().filter(|u| (u.kind() == UnitKind::Block) == pointing) {
        for digit in board.missing(source).iter() {
            let positions: Vec<_> = board.positions(source, digit).collect();
            // One position is a hidden single, even if that technique is disabled.
            if !(2..=3).contains(&positions.len()) {
                continue;
            }
            let Some(destination) = positions[0].units().into_iter().find(|unit| {
                (unit.kind() == UnitKind::Block) != pointing
                    && positions.iter().all(|c| c.units().contains(unit))
            }) else {
                continue;
            };
            let targets: Vec<_> = board
                .positions(destination, digit)
                .filter(|c| !c.units().contains(&source))
                .collect();
            if targets.is_empty() {
                continue;
            }
            // Prefer two witnesses to three, then source unit and digit order.
            let two = positions.len() == 2;
            let step = if pointing {
                Step::Pointing {
                    block: source,
                    line: destination,
                    digit,
                    positions,
                    targets,
                }
            } else {
                Step::Claiming {
                    line: source,
                    block: destination,
                    digit,
                    positions,
                    targets,
                }
            };
            if two {
                return Some(step);
            }
            best.get_or_insert(step);
        }
    }
    best
}

fn exactly_two(mut cells: impl Iterator<Item = Cell>) -> Option<[Cell; 2]> {
    let pair = [cells.next()?, cells.next()?];
    cells.next().is_none().then_some(pair)
}

fn pair(board: &Board, kind: Technique) -> Option<Step> {
    for unit in units() {
        let missing = board.missing(unit);
        for first in missing.iter() {
            for second in missing.iter().filter(|&d| d > first) {
                let digits = [first, second];
                if kind == Technique::NakedPair {
                    let Some(cells) = exactly_two(board.positions(unit, first).filter(|&cell| {
                        let set = board.candidates(cell);
                        set.len() == 2 && set.contains(second)
                    })) else {
                        continue;
                    };
                    let mut targets = Vec::new();
                    for cell in unit.cells().into_iter().filter(|c| !cells.contains(c)) {
                        for digit in digits {
                            if board.candidates(cell).contains(digit) {
                                targets.push((cell, digit));
                            }
                        }
                    }
                    if !targets.is_empty() {
                        return Some(Step::NakedPair {
                            unit,
                            cells,
                            digits,
                            targets,
                        });
                    }
                } else {
                    let Some(cells) = exactly_two(board.positions(unit, first)) else {
                        continue;
                    };
                    if !board.positions(unit, second).eq(cells) {
                        continue;
                    }
                    let mut targets = Vec::new();
                    for cell in cells {
                        for digit in board
                            .candidates(cell)
                            .iter()
                            .filter(|d| !digits.contains(d))
                        {
                            targets.push((cell, digit));
                        }
                    }
                    if !targets.is_empty() {
                        return Some(Step::HiddenPair {
                            unit,
                            cells,
                            digits,
                            targets,
                        });
                    }
                }
            }
        }
    }
    None
}
