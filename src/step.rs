use std::fmt::{self, Write};

use crate::{
    Board, Cell, Change, ChangeError, Digit, StepId, StrongLink, Technique, Unit, UnitKind, Value,
};

mod verify;

/// Evidence and all effects of one deduction. Targets are in row-major order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Step {
    FullHouse {
        unit: Unit,
        cell: Cell,
        digit: Digit,
        peers: Vec<Cell>,
    },
    NakedSingle {
        cell: Cell,
        digit: Digit,
        /// Peers losing this candidate as a direct result of the placement.
        peers: Vec<Cell>,
    },
    HiddenSingle {
        unit: Unit,
        cell: Cell,
        digit: Digit,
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
    Claiming {
        line: Unit,
        block: Unit,
        digit: Digit,
        /// All positions on the line, with removals confined to the rest of the block.
        positions: Vec<Cell>,
        targets: Vec<Cell>,
    },
    NakedPair {
        unit: Unit,
        cells: [Cell; 2],
        digits: [Digit; 2],
        /// Other cells losing either or both pair digits, ordered by cell then digit.
        targets: Vec<(Cell, Digit)>,
    },
    HiddenPair {
        unit: Unit,
        cells: [Cell; 2],
        digits: [Digit; 2],
        /// Non-pair digits removed from the two cells, ordered by cell then digit.
        targets: Vec<(Cell, Digit)>,
    },
    NakedTriple {
        unit: Unit,
        cells: [Cell; 3],
        /// Union of the three cells' candidates.
        digits: [Digit; 3],
        targets: Vec<(Cell, Digit)>,
    },
    HiddenTriple {
        unit: Unit,
        /// Union of the three digits' possible positions.
        cells: [Cell; 3],
        digits: [Digit; 3],
        targets: Vec<(Cell, Digit)>,
    },
    XWing {
        /// Two rows (or columns) with exactly the same two possible positions.
        bases: [Unit; 2],
        /// Perpendicular lines through those four corners, in index order.
        covers: [Unit; 2],
        digit: Digit,
        /// All remaining positions on the covers outside the bases.
        targets: Vec<Cell>,
    },
    XYWing {
        pivot: Cell,
        /// In X, Y order. Both wings see the pivot.
        wings: [Cell; 2],
        /// Pivot XY (X < Y), wings XZ and YZ.
        digits: [Digit; 3],
        targets: Vec<Cell>,
    },
    SimpleColoring {
        digit: Digit,
        /// The two sides of one connected component, each in row-major order.
        colors: [Vec<Cell>; 2],
        /// Each unit has exactly two positions. After the first pair,
        /// each link adds one cell of the opposite color.
        links: Vec<Unit>,
        /// A conflicting color, or outside cells seeing both colors.
        targets: Vec<Cell>,
    },
    XChain {
        digit: Digit,
        /// Ordered conjugate pairs of this digit, joined by visibility.
        links: Vec<StrongLink>,
        targets: Vec<Cell>,
    },
    XYChain {
        /// The digit at both outer ends of the chain.
        digit: Digit,
        /// Ordered bivalue cells. Each exit sees the next entry of the same digit.
        links: Vec<StrongLink>,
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
    fn restrict_positions(
        &mut self,
        board: &Board,
        unit: Unit,
        positions: &[Cell],
        digits: &[Digit],
    ) {
        for cell in unit.cells() {
            if board.value(cell) != Value::Empty {
                self.occupied.push(cell);
            } else if !positions.contains(&cell) {
                for &digit in digits {
                    self.explain_absence(board, cell, digit);
                }
            }
        }
    }

    fn restrict_digits(&mut self, board: &Board, cells: &[Cell], digits: &[Digit]) {
        for &cell in cells {
            for other in Digit::all().filter(|d| !digits.contains(d)) {
                self.explain_absence(board, cell, other);
            }
        }
    }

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

fn chain_reason(links: &[StrongLink], digit: Digit) -> String {
    let mut text = String::new();
    let mut previous: Option<Cell> = None;
    for (i, &link) in links.iter().enumerate() {
        let [(a, x), (b, y)] = link.ends();
        if let Some(prev) = previous
            && let Some(unit) = prev.shared_unit(a)
        {
            writeln!(
                text,
                "{} 弱 · {prev} 和 {a} 同在{unit}，不能都填 {x}。",
                i * 2
            )
            .unwrap();
        }
        let n = i * 2 + 1;
        match link {
            StrongLink::Unit { unit, .. } => {
                writeln!(text, "{n} 强 · {unit}的 {x} 只能放在 {a} 或 {b}。").unwrap();
            }
            StrongLink::Cell { .. } => {
                writeln!(text, "{n} 强 · {a} 只剩 {x} 和 {y}。").unwrap();
            }
        }
        previous = Some(b);
    }
    if let (Some(first), Some(last)) = (links.first(), previous) {
        let start = first.ends()[0].0;
        write!(text, "若起点 {start} 不填 {digit}，每段强关系的后一项就必须成立，随后的弱关系排除下一项，直到终点 {last} 必填 {digit}。因此两个端点至少有一个填 {digit}，链外同时看见两端的格子都不能填 {digit}。").unwrap();
    }
    text
}

impl Step {
    /// Collect one witness for each exclusion on the verified, unchanged board.
    pub(crate) fn support(&self, board: &Board) -> Support {
        let mut support = Support::default();
        match self {
            Self::FullHouse { unit, cell, .. } => {
                support.restrict_positions(board, *unit, &[*cell], &[]);
            }
            Self::NakedSingle { cell, digit, .. } => {
                support.restrict_digits(board, &[*cell], &[*digit]);
            }
            Self::HiddenSingle {
                unit, cell, digit, ..
            } => {
                support.restrict_positions(board, *unit, &[*cell], &[*digit]);
            }
            Self::Pointing {
                block: unit,
                digit,
                positions,
                ..
            }
            | Self::Claiming {
                line: unit,
                digit,
                positions,
                ..
            } => {
                support.restrict_positions(board, *unit, positions, &[*digit]);
            }
            Self::NakedPair { cells, digits, .. } => {
                support.restrict_digits(board, cells, digits);
            }
            Self::NakedTriple { cells, digits, .. } => {
                support.restrict_digits(board, cells, digits);
            }
            Self::HiddenPair {
                unit,
                cells,
                digits,
                ..
            } => {
                support.restrict_positions(board, *unit, cells, digits);
            }
            Self::HiddenTriple {
                unit,
                cells,
                digits,
                ..
            } => {
                support.restrict_positions(board, *unit, cells, digits);
            }
            Self::XWing {
                bases,
                covers,
                digit,
                ..
            } => {
                for &base in bases {
                    let cells = base.cells();
                    let corners = covers.map(|cover| cells[cover.index()]);
                    support.restrict_positions(board, base, &corners, &[*digit]);
                }
            }
            Self::XYWing {
                pivot,
                wings: [a, b],
                digits: [x, y, z],
                ..
            } => {
                support.restrict_digits(board, &[*pivot], &[*x, *y]);
                support.restrict_digits(board, &[*a], &[*x, *z]);
                support.restrict_digits(board, &[*b], &[*y, *z]);
            }
            Self::SimpleColoring { links, digit, .. } => {
                for &unit in links {
                    let pair: Vec<_> = board.positions(unit, *digit).collect();
                    support.restrict_positions(board, unit, &pair, &[*digit]);
                }
            }
            Self::XChain { links, .. } | Self::XYChain { links, .. } => {
                for &link in links {
                    match link {
                        StrongLink::Unit { unit, cells, digit } => {
                            support.restrict_positions(board, unit, &cells, &[digit]);
                        }
                        StrongLink::Cell { cell, digits } => {
                            support.restrict_digits(board, &[cell], &digits);
                        }
                    }
                }
            }
        }
        // A row and a block can cite the same absence.
        if matches!(self, Self::SimpleColoring { .. } | Self::XChain { .. }) {
            support.occupied.sort_unstable();
            support.occupied.dedup();
            support.exclusions.sort_unstable();
            support.exclusions.dedup();
        }
        support
    }

    pub fn kind(&self) -> Technique {
        match self {
            Self::FullHouse { .. } => Technique::FullHouse,
            Self::NakedSingle { .. } => Technique::NakedSingle,
            Self::HiddenSingle { .. } => Technique::HiddenSingle,
            Self::Pointing { .. } => Technique::Pointing,
            Self::Claiming { .. } => Technique::Claiming,
            Self::NakedPair { .. } => Technique::NakedPair,
            Self::HiddenPair { .. } => Technique::HiddenPair,
            Self::NakedTriple { .. } => Technique::NakedTriple,
            Self::HiddenTriple { .. } => Technique::HiddenTriple,
            Self::XWing { .. } => Technique::XWing,
            Self::XYWing { .. } => Technique::XYWing,
            Self::SimpleColoring { .. } => Technique::SimpleColoring,
            Self::XChain { .. } => Technique::XChain,
            Self::XYChain { .. } => Technique::XYChain,
        }
    }

    pub fn technique(&self) -> &'static str {
        self.kind().name()
    }

    pub fn chain_length(&self) -> Option<usize> {
        match self {
            Self::XChain { links, .. } | Self::XYChain { links, .. } => {
                (links.len() * 2).checked_sub(1)
            }
            _ => None,
        }
    }

    /// Unit to inspect first, if the hint starts with a unit.
    pub fn focus_unit(&self) -> Option<Unit> {
        self.focus_units().first().copied()
    }

    /// All units to outline before revealing the evidence.
    pub fn focus_units(&self) -> &[Unit] {
        match self {
            Self::NakedSingle { .. } | Self::XYWing { .. } | Self::XYChain { .. } => &[],
            Self::FullHouse { unit, .. }
            | Self::HiddenSingle { unit, .. }
            | Self::NakedPair { unit, .. }
            | Self::HiddenPair { unit, .. }
            | Self::NakedTriple { unit, .. }
            | Self::HiddenTriple { unit, .. }
            | Self::Pointing { block: unit, .. }
            | Self::Claiming { line: unit, .. } => std::slice::from_ref(unit),
            Self::XWing { bases, .. } => bases,
            Self::SimpleColoring { links, .. } => links.get(..1).unwrap_or_default(),
            Self::XChain { links, .. } => match links.first() {
                Some(StrongLink::Unit { unit, .. }) => std::slice::from_ref(unit),
                _ => &[],
            },
        }
    }

    /// A placement and its ordinary peer removals, distinct from logical exclusions.
    pub fn placement(&self) -> Option<(Cell, Digit, &[Cell])> {
        match self {
            Self::FullHouse {
                cell, digit, peers, ..
            }
            | Self::NakedSingle { cell, digit, peers }
            | Self::HiddenSingle {
                cell, digit, peers, ..
            } => Some((*cell, *digit, peers)),
            _ => None,
        }
    }

    /// Explicit logical exclusions only, grouped by cell in row-major order.
    pub fn eliminations(&self) -> Vec<(Cell, Digit)> {
        match self {
            Self::Pointing { digit, targets, .. }
            | Self::Claiming { digit, targets, .. }
            | Self::XYWing {
                digits: [_, _, digit],
                targets,
                ..
            }
            | Self::SimpleColoring { digit, targets, .. }
            | Self::XChain { digit, targets, .. }
            | Self::XYChain { digit, targets, .. }
            | Self::XWing { digit, targets, .. } => {
                targets.iter().map(|&cell| (cell, *digit)).collect()
            }
            Self::NakedPair { targets, .. }
            | Self::HiddenPair { targets, .. }
            | Self::NakedTriple { targets, .. }
            | Self::HiddenTriple { targets, .. } => targets.clone(),
            _ => Vec::new(),
        }
    }

    /// Direct attention to the evidence without naming the conclusion.
    pub fn hint(&self) -> String {
        match self {
            Self::FullHouse { unit, .. } => format!("看看{unit}，最后一个空格还缺哪个数字？"),
            Self::NakedSingle { cell, .. } => format!("看看 {cell}，还剩几个候选？"),
            Self::HiddenSingle { unit, digit, .. } => {
                format!("看看{unit}，数字 {digit} 还有几处可放？")
            }
            Self::Pointing { block, digit, .. } => format!("看看{block}，哪些格子还能放 {digit}？"),
            Self::Claiming { line, digit, .. } => {
                format!("看看{line}，能放 {digit} 的格子在哪几个宫？")
            }
            Self::NakedPair { unit, .. } => format!("看看{unit}，哪两格都只剩相同的两个候选？"),
            Self::HiddenPair { unit, .. } => {
                format!("看看{unit}，哪两个数字都只能放在相同的两格？")
            }
            Self::NakedTriple { unit, .. } => {
                format!("看看{unit}，哪三格的候选合起来只有三个数字？")
            }
            Self::HiddenTriple { unit, .. } => {
                format!("看看{unit}，哪三个数字的可放位置合起来只有三格？")
            }
            Self::XWing {
                bases: [a, b],
                digit,
                ..
            } => {
                format!("看看{a}和{b}，数字 {digit} 的可放位置有什么共同点？")
            }
            Self::XYWing { pivot, .. } => {
                format!("看看 {pivot} 的两个候选。它能看到哪些也只有两个候选的格子？")
            }
            Self::SimpleColoring { links, digit, .. } => match links.first() {
                Some(unit) => format!(
                    "看看{unit}，{digit} 只能放在哪两格？沿着这两格找找，还有哪些单元也只剩两个位置？"
                ),
                None => format!("找找数字 {digit} 只剩两个位置的单元。"),
            },
            Self::XChain { digit, .. } => match self.focus_unit() {
                Some(unit) => {
                    format!("看看{unit}，{digit} 只剩哪两个位置？从其中一格能看到下一对吗？")
                }
                None => format!("找找 {digit} 只剩两个位置的单元。"),
            },
            Self::XYChain { links, .. } => match links.first() {
                Some(StrongLink::Cell { cell, .. }) => {
                    format!("从 {cell} 的两个候选出发，哪些双候选格能通过相同的数字连起来？")
                }
                _ => "找找能通过相同数字连接的双候选格。".to_owned(),
            },
        }
    }

    pub fn reason(&self) -> String {
        match self {
            Self::FullHouse {
                unit, cell, digit, ..
            } => {
                format!("{unit}只有 {cell} 还空着，已有的八个数字中只缺 {digit}。")
            }
            Self::NakedSingle { cell, digit, .. } => format!("{cell} 只剩候选 {digit}。"),
            Self::HiddenSingle {
                unit, cell, digit, ..
            } => {
                format!("{unit}必须有一个 {digit}，只有 {cell} 能放。")
            }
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
            Self::Claiming {
                line,
                block,
                digit,
                positions,
                ..
            } => format!(
                "{line}必须有一个 {digit}，只有 {} 能放。它们都在{block}，所以{block}的 {digit} 也只能放在{line}。",
                coordinates(positions)
            ),
            Self::NakedPair {
                unit,
                cells: [a, b],
                digits: [x, y],
                ..
            } => format!(
                "{unit}的 {a} 和 {b} 都只剩 {x}、{y}。两格不能填相同的数字，因此这两个数都不能再放在本单元的其他格。"
            ),
            Self::HiddenPair {
                unit,
                cells: [a, b],
                digits: [x, y],
                ..
            } => format!(
                "{unit}的 {x} 和 {y} 都只能放在 {a} 和 {b}。这两个数各占一格，因此这两格不能再放其他数字。"
            ),
            Self::NakedTriple {
                unit,
                cells,
                digits: [x, y, z],
                ..
            } => format!(
                "{unit}中，{} 的候选合起来只有 {x}、{y}、{z}。三格必须填不同的数，正好用完这三个数，所以本单元的其他格都不能填它们。",
                coordinates(cells)
            ),
            Self::HiddenTriple {
                unit,
                cells,
                digits: [x, y, z],
                ..
            } => format!(
                "{unit}的 {x}、{y}、{z} 只能放在 {} 这三格里。每个数都要占一格，所以这三格不能再填其他数字。",
                coordinates(cells)
            ),
            Self::XWing {
                bases: [a, b],
                covers: [x, y],
                digit,
                ..
            } => {
                let (base, cover) = if a.kind() == UnitKind::Row {
                    ("行", "列")
                } else {
                    ("列", "行")
                };
                format!(
                    "{a}和{b}各要放一个 {digit}，都只能选{x}或{y}。两个 {digit} 不能同{cover}，所以这两{cover}各有一个 {digit} 落在这两{base}内。"
                )
            }
            Self::XYWing {
                pivot,
                wings: [a, b],
                digits: [x, y, z],
                ..
            } => format!(
                "中心格 {pivot} 只剩 {x}、{y}。中心填 {x} 时，{a} 只能填 {z}。中心填 {y} 时，{b} 只能填 {z}。两翼至少有一格是 {z}，同时看见两翼的格子都不能填 {z}。"
            ),
            Self::SimpleColoring { digit, colors, .. } => {
                let premise = format!(
                    "每条连线的两端恰有一格填 {digit}。沿线交替标记后，一组全是 {digit}，另一组都不能填 {digit}。"
                );
                for (side, name) in colors.iter().zip(["圆圈组", "方框组"]) {
                    for &a in side {
                        if let Some((b, unit)) = side
                            .iter()
                            .find_map(|&b| a.shared_unit(b).map(|unit| (b, unit)))
                        {
                            return format!(
                                "{premise}这里有同色冲突。{name}的 {a} 和 {b} 同在{unit}，不能都填 {digit}，所以整组都不能填 {digit}。"
                            );
                        }
                    }
                }
                format!(
                    "{premise}未标记格若能同时看见一个圆圈和一个方框，就会受到异色夹击，不能填 {digit}。"
                )
            }
            Self::XChain { digit, links, .. } | Self::XYChain { digit, links, .. } => {
                chain_reason(links, *digit)
            }
        }
    }

    pub fn action(&self) -> String {
        match self {
            Self::FullHouse { cell, digit, .. }
            | Self::NakedSingle { cell, digit, .. }
            | Self::HiddenSingle { cell, digit, .. } => format!("在 {cell} 填入 {digit}"),
            Self::Pointing { digit, targets, .. }
            | Self::Claiming { digit, targets, .. }
            | Self::XYWing {
                digits: [_, _, digit],
                targets,
                ..
            }
            | Self::SimpleColoring { digit, targets, .. }
            | Self::XChain { digit, targets, .. }
            | Self::XYChain { digit, targets, .. }
            | Self::XWing { digit, targets, .. } => {
                format!("删除 {} 的候选 {digit}", coordinates(targets))
            }
            Self::NakedPair { targets, .. }
            | Self::HiddenPair { targets, .. }
            | Self::NakedTriple { targets, .. }
            | Self::HiddenTriple { targets, .. } => {
                let changes = targets
                    .chunk_by(|a, b| a.0 == b.0)
                    .map(|group| {
                        let digits = group
                            .iter()
                            .map(|(_, d)| d.to_string())
                            .collect::<Vec<_>>()
                            .join("、");
                        format!("{} 的候选 {digits}", group[0].0)
                    })
                    .collect::<Vec<_>>();
                format!("删除 {}", changes.join("，"))
            }
        }
    }

    pub(crate) fn apply(&self, board: &Board) -> Result<Board, StepError> {
        self.verify(board)?;
        if let Some((cell, digit, _)) = self.placement() {
            board.after(Change::Place(cell, digit))
        } else {
            board.after(Change::Eliminate(&self.eliminations()))
        }
        .map_err(StepError::Change)
    }
}
