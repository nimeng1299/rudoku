//! Read-only recognition. Stop at the first enabled technique that makes progress.

use crate::{Board, Candidates, Cell, ChainLimit, Digit, Step, Unit, UnitKind};

mod chains;
mod coloring;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Technique {
    FullHouse,
    NakedSingle,
    HiddenSingle,
    Pointing,
    Claiming,
    NakedPair,
    HiddenPair,
    NakedTriple,
    HiddenTriple,
    XWing,
    XYWing,
    SimpleColoring,
    XChain,
    XYChain,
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
            Self::NakedTriple => "显性三数组",
            Self::HiddenTriple => "隐性三数组",
            Self::XWing => "X-Wing",
            Self::XYWing => "XY-Wing",
            Self::SimpleColoring => "简单着色",
            Self::XChain => "X-Chain",
            Self::XYChain => "XY-Chain",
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
    pub naked_triple: bool,
    pub hidden_triple: bool,
    pub x_wing: bool,
    pub xy_wing: bool,
    pub simple_coloring: bool,
    pub x_chain: bool,
    pub xy_chain: bool,
    pub chain_limit: ChainLimit,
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
            naked_triple: true,
            hidden_triple: true,
            x_wing: true,
            xy_wing: true,
            simple_coloring: true,
            x_chain: true,
            xy_chain: true,
            chain_limit: ChainLimit::DEFAULT,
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
        naked_triple: false,
        hidden_triple: false,
        x_wing: false,
        xy_wing: false,
        simple_coloring: false,
        x_chain: false,
        xy_chain: false,
        chain_limit: ChainLimit::DEFAULT,
    };

    /// One order for the settings dialog, search and reporting.
    pub fn options(&mut self) -> [(Technique, &mut bool); 14] {
        [
            (Technique::FullHouse, &mut self.full_house),
            (Technique::NakedSingle, &mut self.naked_single),
            (Technique::HiddenSingle, &mut self.hidden_single),
            (Technique::Pointing, &mut self.pointing),
            (Technique::Claiming, &mut self.claiming),
            (Technique::NakedPair, &mut self.naked_pair),
            (Technique::HiddenPair, &mut self.hidden_pair),
            (Technique::NakedTriple, &mut self.naked_triple),
            (Technique::HiddenTriple, &mut self.hidden_triple),
            (Technique::XWing, &mut self.x_wing),
            (Technique::XYWing, &mut self.xy_wing),
            (Technique::SimpleColoring, &mut self.simple_coloring),
            (Technique::XChain, &mut self.x_chain),
            (Technique::XYChain, &mut self.xy_chain),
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
            Technique::NakedPair
            | Technique::HiddenPair
            | Technique::NakedTriple
            | Technique::HiddenTriple => subset(board, kind),
            Technique::XWing => x_wing(board),
            Technique::XYWing => xy_wing(board),
            Technique::SimpleColoring => coloring::find(board),
            Technique::XChain | Technique::XYChain => chains::find(board, kind, self.chain_limit),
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

fn subset(board: &Board, kind: Technique) -> Option<Step> {
    let naked = matches!(kind, Technique::NakedPair | Technique::NakedTriple);
    let triple = matches!(kind, Technique::NakedTriple | Technique::HiddenTriple);
    let size = if triple { 3 } else { 2 };
    for unit in units() {
        let missing = board.missing(unit);
        if missing.len() <= size {
            continue; // No other digit or empty cell to eliminate from.
        }
        if naked
            && unit
                .cells()
                .iter()
                .filter(|&&c| (2..=size).contains(&board.candidates(c).len()))
                .count()
                < size
        {
            continue;
        }
        // Enumerating digits in both directions preserves the same tie-break order.
        let eligible: Candidates = missing
            .iter()
            .filter(|&d| naked || (2..=size).contains(&board.positions(unit, d).count()))
            .collect();
        let mut pairs = eligible
            .iter()
            .flat_map(|a| eligible.iter().filter(move |&b| b > a).map(move |b| [a, b]));
        if triple {
            let mut triples = pairs.flat_map(|[a, b]| {
                eligible
                    .iter()
                    .filter(move |&c| c > b)
                    .map(move |c| [a, b, c])
            });
            let Some(Subset {
                cells,
                digits,
                targets,
            }) = triples.find_map(|digits| match_subset(board, unit, digits, naked))
            else {
                continue;
            };
            return Some(if naked {
                Step::NakedTriple {
                    unit,
                    cells,
                    digits,
                    targets,
                }
            } else {
                Step::HiddenTriple {
                    unit,
                    cells,
                    digits,
                    targets,
                }
            });
        }
        let Some(Subset {
            cells,
            digits,
            targets,
        }) = pairs.find_map(|digits| match_subset(board, unit, digits, naked))
        else {
            continue;
        };
        return Some(if naked {
            Step::NakedPair {
                unit,
                cells,
                digits,
                targets,
            }
        } else {
            Step::HiddenPair {
                unit,
                cells,
                digits,
                targets,
            }
        });
    }
    None
}

struct Subset<const N: usize> {
    cells: [Cell; N],
    digits: [Digit; N],
    targets: Vec<(Cell, Digit)>,
}

fn match_subset<const N: usize>(
    board: &Board,
    unit: Unit,
    digits: [Digit; N],
    naked: bool,
) -> Option<Subset<N>> {
    let group: Candidates = digits.into_iter().collect();
    let mut matches = unit.cells().into_iter().filter(|&cell| {
        let set = board.candidates(cell);
        let shared = set.intersection(group);
        if naked {
            !set.is_empty() && shared == set
        } else {
            !shared.is_empty()
        }
    });
    let mut cells = [matches.next()?; N];
    for cell in &mut cells[1..] {
        *cell = matches.next()?;
    }
    if matches.next().is_some() {
        return None;
    }
    // Each naked cell needs at least two choices, and together they must
    // cover the group. Hidden digits were filtered by position count above.
    if naked
        && (cells.iter().any(|&c| board.candidates(c).len() < 2)
            || digits
                .iter()
                .any(|&d| !cells.iter().any(|&c| board.candidates(c).contains(d))))
    {
        return None;
    }

    let mut targets = Vec::new();
    for cell in unit.cells() {
        if naked && !cells.contains(&cell) {
            for digit in digits {
                if board.candidates(cell).contains(digit) {
                    targets.push((cell, digit));
                }
            }
        } else if !naked && cells.contains(&cell) {
            for digit in board
                .candidates(cell)
                .iter()
                .filter(|&d| !group.contains(d))
            {
                targets.push((cell, digit));
            }
        }
    }
    (!targets.is_empty()).then_some(Subset {
        cells,
        digits,
        targets,
    })
}

fn x_wing(board: &Board) -> Option<Step> {
    use UnitKind::{Column, Row};

    // Compare complete position masks in base-pair order, then digit order.
    for (base, cover) in [(Row, Column), (Column, Row)] {
        let lines: [Unit; 9] = std::array::from_fn(|i| Unit::new(base, i).unwrap());
        for (i, &first) in lines.iter().enumerate() {
            for &second in &lines[i + 1..] {
                for digit in board.missing(first).iter() {
                    let mask = board.position_mask(first, digit);
                    if mask.count_ones() != 2 || board.position_mask(second, digit) != mask {
                        continue;
                    }
                    // With exactly two bits set, the lowest and highest bits are the covers.
                    let covers = [mask.trailing_zeros(), mask.ilog2()]
                        .map(|i| Unit::new(cover, i as usize).unwrap());
                    let mut targets: Vec<_> = covers
                        .into_iter()
                        .flat_map(|line| board.positions(line, digit))
                        .filter(|c| !c.units().contains(&first) && !c.units().contains(&second))
                        .collect();
                    if !targets.is_empty() {
                        targets.sort_unstable();
                        return Some(Step::XWing {
                            bases: [first, second],
                            covers,
                            digit,
                            targets,
                        });
                    }
                }
            }
        }
    }
    None
}

fn xy_wing(board: &Board) -> Option<Step> {
    let pairs: Vec<_> = Cell::all()
        .filter(|&c| board.candidates(c).len() == 2)
        .collect();
    let mut best = None;
    for &pivot in &pairs {
        let mut digits = board.candidates(pivot).iter();
        let (x, y) = (digits.next()?, digits.next()?);
        // Once the XZ wing is known, the other wing must be exactly YZ.
        let wings = pairs.iter().copied().filter(|&c| pivot.sees(c));
        for a in wings.clone() {
            let set = board.candidates(a);
            if !set.contains(x) || set.contains(y) {
                continue;
            }
            let z = set.iter().find(|&d| d != x)?;
            let yz = [y, z].into_iter().collect();
            for b in wings.clone().filter(|&c| board.candidates(c) == yz) {
                let targets: Vec<_> = a
                    .peers()
                    .filter(|&c| b.sees(c) && board.candidates(c).contains(z))
                    .collect();
                if let Some(&first) = targets.first() {
                    let key = (z, first, pivot, a, b);
                    if best.as_ref().is_none_or(|(old, _)| key < *old) {
                        best = Some((
                            key,
                            Step::XYWing {
                                pivot,
                                wings: [a, b],
                                digits: [x, y, z],
                                targets,
                            },
                        ));
                    }
                }
            }
        }
    }
    best.map(|(_, step)| step)
}
