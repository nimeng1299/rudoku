use cpui::{Color, CursorIcon, Font, FontWeight, Key, Painter, Rect, Response, Ui};

use crate::panels::list;
use crate::play::Explanation;
use crate::{BLUE, GREEN, INK, MUTED, PALE_BLUE, RED, WHITE};
use rudoku::{Board, Candidates, Cell, Contradiction, Digit, InputError, Step, Value};

const AXIS: f32 = 22.0;
const PURPLE: Color = Color::hex(0x7535ac);
const DIGITS: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];

pub fn handle_cell_input(ui: &Ui<'_>, grid: &Response, edit: impl FnOnce(Option<Digit>)) {
    if ui.key_pressed_on(grid, Key::Backspace) || ui.key_pressed_on(grid, Key::Delete) {
        edit(None);
    } else if let Some(ime) = ui.ime_on(grid)
        && let [digit @ b'0'..=b'9'] = ime.text().as_bytes()
    {
        // CPUI delivers both numpad and number-row digits as text. Zero clears the cell.
        edit(Digit::new(digit - b'0'));
    }
}

#[derive(Default)]
pub struct Draft {
    selected: Cell,
    cells: [[Option<Digit>; 9]; 9],
}

impl Draft {
    pub fn board(&self) -> Result<Board, InputError> {
        Board::from_givens(std::array::from_fn(|i| self.cells[i / 9][i % 9]))
    }

    pub fn show(&mut self, ui: &mut Ui<'_>) -> bool {
        let width = (ui.window_size().1 - 262.0).clamp(280.0, 396.0);
        let grid = Grid::with_width(ui.available_width().min(width));
        let response = ui
            .column()
            .self_center()
            .children(|ui| grid.show(ui, &mut self.selected, Content::Draft(&self.cells)));
        ui.focus_on_open(&response);
        let slot = &mut self.cells[self.selected.row()][self.selected.col()];
        let before = *slot;
        handle_cell_input(ui, &response, |digit| *slot = digit);
        before != *slot
    }
}

/// Each digit follows the automatic display until explicitly shown or hidden.
#[derive(Clone, Copy, Default)]
pub struct CandidateEdits([Option<bool>; 9]);

/// The keypad, the cell description and the canvas must agree on which digits are present.
#[derive(Clone, Copy)]
pub struct CellCandidates {
    available: Candidates,
    automatic: Candidates,
    pub visible: Candidates,
}

impl CandidateEdits {
    fn visible(self, automatic: Candidates) -> Candidates {
        Digit::all()
            .filter(|&d| self.0[d.index()].unwrap_or(automatic.contains(d)))
            .collect()
    }

    pub fn edit(&mut self, notes: CellCandidates, digit: Option<Digit>) {
        for d in Digit::all() {
            let show = match digit {
                Some(target) if target == d => !notes.visible.contains(d),
                None if notes.visible.contains(d) => false,
                _ => continue,
            };
            // Toggling back restores the default, including future switch changes.
            self.0[d.index()] = (show != notes.automatic.contains(d)).then_some(show);
        }
    }
}

/// Compare the starting notes with the effective candidates, including prior deductions.
#[derive(Clone, Copy)]
pub struct CandidateCheck<'a> {
    pub board: &'a Board,
    pub edits: &'a [CandidateEdits; 81],
    pub show_candidates: bool,
    pub after: bool,
}

impl CandidateCheck<'_> {
    fn changes_at(self, cell: Cell) -> (Candidates, Candidates) {
        let valid = self.board.candidates(cell);
        let automatic = if self.show_candidates {
            valid
        } else {
            Candidates::EMPTY
        };
        let before = self.edits[cell.index()].visible(automatic);
        (valid.difference(before), before.difference(valid))
    }

    pub fn changes(self) -> impl Iterator<Item = (Cell, Candidates, Candidates)> {
        Cell::all().filter_map(move |cell| {
            let (add, remove) = self.changes_at(cell);
            (!add.is_empty() || !remove.is_empty()).then_some((cell, add, remove))
        })
    }

    fn mark(self, cell: Cell) -> Mark {
        let (add, remove) = self.changes_at(cell);
        if self.after && !add.is_empty() {
            Mark::Notes {
                highlighted: add,
                square: None,
                removed: Candidates::EMPTY,
            }
        } else if !self.after && !remove.is_empty() {
            Mark::Notes {
                highlighted: Candidates::EMPTY,
                square: None,
                removed: remove,
            }
        } else if !add.is_empty() || !remove.is_empty() {
            Mark::Changed
        } else {
            Mark::None
        }
    }
}

#[derive(Clone, Copy)]
pub enum Content<'a> {
    Puzzle {
        board: &'a Board,
        show_candidates: bool,
        candidate_mode: bool,
        candidate_edits: &'a [CandidateEdits; 81],
        check: Option<CandidateCheck<'a>>,
        explanation: Option<Explanation<'a>>,
        conflict: Option<Contradiction>,
    },
    Draft(&'a [[Option<Digit>; 9]; 9]),
}

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    None,
    Blocker,
    Notes {
        highlighted: Candidates,
        square: Option<Digit>,
        removed: Candidates,
    },
    Place(Digit),
    Changed,
    Conflict,
}

impl Mark {
    fn automatic_candidates(self, available: Candidates, show_candidates: bool) -> Candidates {
        if show_candidates {
            return available;
        }
        // Step evidence is visible by default even when automatic candidates are off.
        match self {
            Self::Place(d) => [d].into_iter().collect(),
            Self::Notes {
                highlighted,
                removed,
                ..
            } => highlighted.iter().chain(removed.iter()).collect(),
            _ => Candidates::EMPTY,
        }
    }
}

impl Explanation<'_> {
    fn mark(self, cell: Cell) -> Mark {
        let mut highlighted = Candidates::EMPTY;
        let mut square = None;
        let mut removed = Candidates::EMPTY;
        // Hidden groups can have both witnesses and removals in one cell.
        let mut mark_group = |cells: &[Cell], digits: &[Digit], targets: &[(Cell, Digit)]| {
            if cells.contains(&cell) {
                highlighted = self
                    .before
                    .candidates(cell)
                    .intersection(digits.iter().copied().collect());
            }
            removed = targets
                .iter()
                .filter_map(|&(c, d)| (c == cell).then_some(d))
                .collect();
        };
        match self.step {
            Step::Pointing { digit, targets, .. }
            | Step::Claiming { digit, targets, .. }
            | Step::XWing { digit, targets, .. } => {
                // For locks and X-Wing every position on the source units is evidence.
                let units = cell.units();
                if self.before.candidates(cell).contains(*digit)
                    && self.step.focus_units().iter().any(|u| units.contains(u))
                {
                    highlighted = [*digit].into_iter().collect();
                }
                if targets.contains(&cell) {
                    removed = [*digit].into_iter().collect();
                }
            }
            Step::XYWing {
                pivot,
                wings,
                digits: [_, _, z],
                targets,
            } => {
                if cell == *pivot || wings.contains(&cell) {
                    highlighted = self.before.candidates(cell);
                }
                if targets.contains(&cell) {
                    removed = [*z].into_iter().collect();
                }
            }
            Step::SimpleColoring {
                digit,
                colors,
                targets,
                ..
            } => {
                square = colors[1].contains(&cell).then_some(*digit);
                if square.is_some() || colors[0].contains(&cell) {
                    highlighted = [*digit].into_iter().collect();
                }
                if targets.contains(&cell) {
                    removed = [*digit].into_iter().collect();
                }
            }
            Step::XChain {
                digit,
                links,
                targets,
            }
            | Step::XYChain {
                digit,
                links,
                targets,
            } => {
                highlighted = links
                    .iter()
                    .flat_map(|link| link.ends())
                    .filter_map(|(c, d)| (c == cell).then_some(d))
                    .collect();
                if links[0].ends()[0].0 == cell || links.last().unwrap().ends()[1].0 == cell {
                    square = Some(*digit);
                }
                if targets.contains(&cell) {
                    removed = [*digit].into_iter().collect();
                }
            }
            Step::FullHouse {
                cell: target,
                digit,
                peers,
                ..
            }
            | Step::HiddenSingle {
                cell: target,
                digit,
                peers,
                ..
            }
            | Step::NakedSingle {
                cell: target,
                digit,
                peers,
            } => {
                if cell == *target {
                    return if self.after {
                        Mark::Changed
                    } else {
                        Mark::Place(*digit)
                    };
                }
                if peers.contains(&cell) {
                    removed = [*digit].into_iter().collect();
                }
            }
            Step::NakedPair {
                cells,
                digits,
                targets,
                ..
            }
            | Step::HiddenPair {
                cells,
                digits,
                targets,
                ..
            } => mark_group(cells, digits, targets),
            Step::NakedTriple {
                cells,
                digits,
                targets,
                ..
            }
            | Step::HiddenTriple {
                cells,
                digits,
                targets,
                ..
            } => mark_group(cells, digits, targets),
        }
        if self.after {
            return if removed.is_empty() {
                Mark::None
            } else {
                Mark::Changed
            };
        }
        if !highlighted.is_empty() || !removed.is_empty() {
            Mark::Notes {
                highlighted,
                square,
                removed,
            }
        } else if self.support.blockers.contains(&cell) {
            Mark::Blocker
        } else {
            Mark::None
        }
    }
}

impl Content<'_> {
    pub fn candidates(self, cell: Cell) -> CellCandidates {
        self.candidates_with_mark(cell, self.mark(cell))
    }

    fn candidates_with_mark(self, cell: Cell, mark: Mark) -> CellCandidates {
        let Self::Puzzle {
            board,
            show_candidates,
            candidate_edits,
            check,
            ..
        } = self
        else {
            return CellCandidates {
                available: Candidates::EMPTY,
                automatic: Candidates::EMPTY,
                visible: Candidates::EMPTY,
            };
        };
        let available = board.candidates(cell);
        // The entire candidate set is evidence for the result of step one.
        let automatic = match check {
            Some(check) if check.after => available,
            Some(_) if !show_candidates => Candidates::EMPTY,
            _ => mark.automatic_candidates(available, show_candidates),
        };
        let edits = candidate_edits[cell.index()];
        // Manual notes can conflict with the current snapshot, even if it has no legal moves.
        let visible = if board.value(cell) == Value::Empty {
            edits.visible(automatic)
        } else {
            Candidates::EMPTY
        };
        CellCandidates {
            available,
            automatic,
            visible,
        }
    }

    fn mark(self, cell: Cell) -> Mark {
        match self {
            Self::Puzzle {
                check: Some(check), ..
            } => check.mark(cell),
            Self::Puzzle {
                explanation: Some(explanation),
                ..
            } => explanation.mark(cell),
            Self::Puzzle {
                conflict: Some(reason),
                ..
            } => {
                let involved = match reason {
                    Contradiction::Duplicate { first, second, .. } => {
                        cell == first || cell == second
                    }
                    Contradiction::NoCandidates(target) => cell == target,
                    Contradiction::NoPosition(unit, _) => cell.units().contains(&unit),
                };
                if involved { Mark::Conflict } else { Mark::None }
            }
            _ => Mark::None,
        }
    }

    fn value(self, cell: Cell) -> Value {
        match self {
            Self::Puzzle { board, .. } => board.value(cell),
            Self::Draft(cells) => cells[cell.row()][cell.col()].map_or(Value::Empty, Value::Given),
        }
    }

    pub fn description(self, cell: Cell) -> String {
        match self.value(cell) {
            Value::Given(d) => format!("题面数字 {d}"),
            Value::Placed { digit, .. } => format!("推导数字 {digit}"),
            Value::Empty => match self {
                Self::Draft(_) => "空格".to_string(),
                Self::Puzzle {
                    candidate_mode,
                    show_candidates,
                    ..
                } => {
                    let notes = self.candidates(cell);
                    if !notes.visible.is_empty() {
                        format!("候选 {}", list(notes.visible.iter()))
                    } else if notes.available.is_empty() {
                        "无候选".to_owned()
                    } else if !candidate_mode && !show_candidates {
                        // In fill mode the heading still lists legal choices with notes hidden.
                        format!("候选 {}", list(notes.available.iter()))
                    } else {
                        "未显示候选".to_owned()
                    }
                }
            },
        }
    }
}

/// Canvas dimensions, drawing and hit testing all use CPUI's logical pixels.
#[derive(Clone, Copy)]
pub struct Grid {
    side: f32,
}

impl Grid {
    pub fn with_width(width: f32) -> Self {
        Self {
            side: width - 2.0 * AXIS,
        }
    }

    pub fn width(self) -> f32 {
        self.side + 2.0 * AXIS
    }

    fn pitch(self) -> f32 {
        self.side / 9.0
    }

    fn hit(self, (x, y): (f32, f32)) -> Option<Cell> {
        let (x, y) = (x - AXIS, y - AXIS);
        let inside = 0.0..self.side;
        if !inside.contains(&x) || !inside.contains(&y) {
            return None;
        }
        Cell::new((y / self.pitch()) as usize, (x / self.pitch()) as usize)
    }

    pub fn show(self, ui: &mut Ui<'_>, selected: &mut Cell, content: Content<'_>) -> Response {
        let pointer = ui.pointer();
        let hit = |rect: Rect| pointer.and_then(|(x, y)| self.hit((x - rect.x, y - rect.y)));
        let response = ui
            .canvas(self.width(), self.side + AXIS + 3.0)
            .ime()
            .aria_label(match content {
                Content::Draft(_) => "题面草稿",
                Content::Puzzle { .. } => "数独棋盘",
            })
            .track_pointer()
            .aria_description("用方向键移动选中格，按 1 至 9 输入，按 0、退格键或 Delete 清除")
            .aria_value(format_args!(
                "{selected}，{}",
                content.description(*selected)
            ))
            .paint(|p| {
                let response = p.response();
                let hover = hit(response.rect()).filter(|_| response.hovered());
                self.draw(p, content, *selected, hover);
            });

        if response.hovered()
            && let Some(cell) = hit(response.rect())
        {
            ui.set_cursor(CursorIcon::Pointer);
            if response.clicked() {
                *selected = cell;
            }
        }
        let (mut r, mut c) = (selected.row(), selected.col());
        if ui.key_pressed_on(&response, Key::Left) {
            c = c.saturating_sub(1);
        }
        if ui.key_pressed_on(&response, Key::Right) {
            c = (c + 1).min(8);
        }
        if ui.key_pressed_on(&response, Key::Up) {
            r = r.saturating_sub(1);
        }
        if ui.key_pressed_on(&response, Key::Down) {
            r = (r + 1).min(8);
        }
        *selected = Cell::new(r, c).unwrap();
        response
    }

    fn draw(self, p: &mut Painter<'_>, content: Content<'_>, selected: Cell, hover: Option<Cell>) {
        let pitch = self.pitch();
        let axis = |index: usize| AXIS + index as f32 * pitch;

        for (i, label) in DIGITS.iter().enumerate() {
            let pos = axis(i) + pitch / 2.0;
            let font = Font::ui(13.0).weight(FontWeight::SEMIBOLD);
            centered(
                p,
                font,
                (pos, 8.0),
                label,
                if i == selected.col() { BLUE } else { MUTED },
            );
            centered(
                p,
                font,
                (8.0, pos),
                label,
                if i == selected.row() { BLUE } else { MUTED },
            );
        }

        // Connectors go above backgrounds but below the digits and strikes.
        let mut marks = [Mark::None; 81];
        for cell in Cell::all() {
            let (x, y) = (axis(cell.col()), axis(cell.row()));
            let mark = content.mark(cell);
            marks[cell.index()] = mark;
            let bg = match mark {
                Mark::Conflict => Color::hex(0xffedf0),
                Mark::Notes { highlighted, .. } if highlighted.is_empty() => Color::hex(0xffedf0),
                Mark::Notes {
                    square: Some(_), ..
                } => Color::hex(0xf4ebff),
                Mark::Blocker | Mark::Notes { .. } | Mark::Place(_) | Mark::Changed => {
                    Color::hex(0xe3f7f0)
                }
                _ if cell == selected => PALE_BLUE,
                _ if Some(cell) == hover => Color::hex(0xf1f5fb),
                _ => WHITE,
            };
            p.rect(Rect::new(x, y, pitch, pitch), bg);
            if cell == selected {
                outline(p, x + 1.5, y + 1.5, pitch - 3.0, 2.3, BLUE);
            }
            match mark {
                Mark::Blocker | Mark::Place(_) | Mark::Changed => {
                    outline(p, x + 4.0, y + 4.0, pitch - 8.0, 1.8, GREEN)
                }
                Mark::Conflict => outline(p, x + 4.0, y + 4.0, pitch - 8.0, 1.8, RED),
                _ => {}
            }
        }
        if let Content::Puzzle {
            explanation: Some(exp),
            ..
        } = content
            && !exp.after
        {
            self.draw_links(p, exp);
        }
        let font = Font::ui(pitch * 0.54);
        for cell in Cell::all() {
            let (x, y) = (axis(cell.col()), axis(cell.row()));
            let center = (x + pitch / 2.0, y + pitch / 2.0);
            match content.value(cell) {
                Value::Given(d) => centered(p, font.bold(), center, DIGITS[d.index()], INK),
                Value::Placed { digit, .. } => {
                    centered(p, font, center, DIGITS[digit.index()], BLUE)
                }
                Value::Empty => {
                    let mark = marks[cell.index()];
                    let notes = content.candidates_with_mark(cell, mark);
                    draw_notes(p, (x, y), pitch, notes, mark);
                }
            }
        }

        for i in 0..=9 {
            let (width, color) = if i % 3 == 0 {
                (2.4, Color::hex(0x354462))
            } else {
                (1.0, Color::hex(0xc1cada))
            };
            let t = axis(i);
            p.line((t, AXIS), (t, axis(9)), width, color);
            p.line((AXIS, t), (axis(9), t), width, color);
        }
        if let Content::Puzzle {
            explanation: Some(exp),
            ..
        } = content
            && !exp.after
        {
            for unit in exp.step.focus_units() {
                let cells = unit.cells();
                let (left, top) = (axis(cells[0].col()) + 1.0, axis(cells[0].row()) + 1.0);
                let (right, bottom) = (
                    axis(cells[8].col() + 1) - 1.0,
                    axis(cells[8].row() + 1) - 1.0,
                );
                for x in [left, right] {
                    p.line((x, top), (x, bottom), 3.0, GREEN);
                }
                for y in [top, bottom] {
                    p.line((left, y), (right, y), 3.0, GREEN);
                }
            }
        }
    }

    fn draw_links(self, p: &mut Painter<'_>, exp: Explanation<'_>) {
        let pitch = self.pitch();
        let at = |cell: Cell, digit| {
            note_center(
                (
                    AXIS + cell.col() as f32 * pitch,
                    AXIS + cell.row() as f32 * pitch,
                ),
                pitch,
                digit,
            )
        };
        let mut connect = |(a, x_digit), (b, y_digit), color: Color, dashed| {
            let (x, y) = at(a, x_digit);
            let (u, v) = at(b, y_digit);
            let distance = (u - x).hypot(v - y);
            // Leave a visible segment even between adjacent notes within a cell.
            let inset = (pitch * 0.16 / distance).min(0.28);
            let (dx, dy) = ((u - x) * inset, (v - y) * inset);
            if dashed {
                let count = (distance * (1.0 - 2.0 * inset) / 9.0).ceil() as usize;
                let point = |i: usize| {
                    let t = inset + i as f32 / (2 * count - 1) as f32 * (1.0 - 2.0 * inset);
                    (x + t * (u - x), y + t * (v - y))
                };
                for i in 0..count {
                    p.line(point(2 * i), point(2 * i + 1), 2.0, color.alpha(0.8));
                }
            } else {
                let opacity = if a == b { 0.86 } else { 0.48 };
                p.line(
                    (x + dx, y + dy),
                    (u - dx, v - dy),
                    2.0,
                    color.alpha(opacity),
                );
            }
        };
        match exp.step {
            Step::XYWing {
                pivot,
                wings: [a, b],
                digits: [x, y, z],
                targets,
            } => {
                let mut link = |a, b, digit, color| connect((a, digit), (b, digit), color, false);
                link(*pivot, *a, *x, GREEN);
                link(*pivot, *b, *y, GREEN);
                for &target in targets {
                    link(target, *a, *z, BLUE);
                    link(target, *b, *z, BLUE);
                }
            }
            Step::SimpleColoring { digit, links, .. } => {
                for &unit in links {
                    let mut pair = exp.before.positions(unit, *digit);
                    if let (Some(a), Some(b)) = (pair.next(), pair.next()) {
                        connect((a, *digit), (b, *digit), BLUE, false);
                    }
                }
            }
            Step::XChain {
                digit,
                links,
                targets,
            }
            | Step::XYChain {
                digit,
                links,
                targets,
            } => {
                let mut previous = None;
                for link in links {
                    let [entry, exit] = link.ends();
                    if let Some(prev) = previous {
                        connect(prev, entry, BLUE, true);
                    }
                    connect(entry, exit, GREEN, false);
                    previous = Some(exit);
                }
                for &target in targets {
                    connect((target, *digit), links[0].ends()[0], RED, false);
                    connect((target, *digit), previous.unwrap(), RED, false);
                }
            }
            _ => {}
        }
    }
}

fn note_center((x, y): (f32, f32), pitch: f32, digit: Digit) -> (f32, f32) {
    let idx = digit.index();
    let small = pitch / 3.0;
    (
        x + (0.5 + (idx % 3) as f32) * small,
        y + (0.5 + (idx / 3) as f32) * small,
    )
}

fn draw_notes(
    p: &mut Painter<'_>,
    (x, y): (f32, f32),
    pitch: f32,
    notes: CellCandidates,
    mark: Mark,
) {
    let small = pitch / 3.0;
    let font = Font::ui((small * 0.70).max(11.0)).weight(FontWeight::MEDIUM);
    for digit in notes.visible.iter() {
        let square = matches!(mark, Mark::Notes { square: Some(d), .. } if d == digit);
        let color = match mark {
            _ if !notes.available.contains(digit) => RED,
            Mark::Place(d) if digit == d => GREEN,
            // A coloring contradiction can strike a witness. Keep its group
            // color on the digit and draw the red deletion line over it.
            Mark::Notes { highlighted, .. } if highlighted.contains(digit) => {
                if square {
                    PURPLE
                } else {
                    GREEN
                }
            }
            Mark::Notes { removed, .. } if removed.contains(digit) => RED,
            _ => Color::hex(0x596b87),
        };
        let at = note_center((x, y), pitch, digit);
        centered(p, font, at, DIGITS[digit.index()], color);
        let radius = small * 0.46;
        if let Mark::Notes {
            highlighted,
            removed,
            ..
        } = mark
        {
            if highlighted.contains(digit) {
                if square {
                    outline(p, at.0 - radius, at.1 - radius, radius * 2.0, 1.6, PURPLE);
                } else {
                    p.circle(at, radius, 1.6, GREEN);
                }
            }
            if removed.contains(digit) {
                p.line((at.0 - radius, at.1), (at.0 + radius, at.1), 1.9, RED);
            }
        }
    }
}

fn outline(p: &mut Painter<'_>, x: f32, y: f32, side: f32, width: f32, color: Color) {
    for t in [0.0, side] {
        p.line((x + t, y), (x + t, y + side), width, color);
        p.line((x, y + t), (x + side, y + t), width, color);
    }
}

fn centered(p: &mut Painter<'_>, font: Font, (x, y): (f32, f32), text: &str, color: Color) {
    let w = p.measure(font, text);
    p.text(font, (x - w / 2.0, y - font.size * 0.64), text, color);
}

pub fn legend(ui: &mut Ui<'_>, content: Content<'_>) {
    let items = match content {
        Content::Puzzle {
            check: Some(check), ..
        } if check.after => [("已校正", GREEN), ("题面数字", INK), ("选中格", PALE_BLUE)],
        Content::Puzzle { check: Some(_), .. } => [
            ("缺少候选", GREEN),
            ("待删候选", RED),
            ("选中格", PALE_BLUE),
        ],
        Content::Puzzle {
            conflict: Some(_), ..
        } => [("局部矛盾", RED), ("题面数字", INK), ("选中格", PALE_BLUE)],
        Content::Puzzle {
            explanation: Some(exp),
            ..
        } if exp.after => [("已变化", GREEN), ("填入数字", BLUE), ("选中格", PALE_BLUE)],
        Content::Puzzle {
            explanation: Some(exp),
            ..
        } if matches!(exp.step, Step::XYWing { .. }) => {
            [("中心与两翼", GREEN), ("目标连线", BLUE), ("待删候选", RED)]
        }
        Content::Puzzle {
            explanation: Some(exp),
            ..
        } if exp.step.chain_length().is_some() => [
            ("实线强关系", GREEN),
            ("虚线弱关系", BLUE),
            ("方框端点", PURPLE),
        ],
        Content::Puzzle {
            explanation: Some(exp),
            ..
        } if matches!(exp.step, Step::SimpleColoring { .. }) => {
            [("圆圈组", GREEN), ("方框组", PURPLE), ("待删候选", RED)]
        }
        Content::Puzzle {
            explanation: Some(_),
            ..
        } => [
            ("依据 / 待填", GREEN),
            ("待删候选", RED),
            ("选中格", PALE_BLUE),
        ],
        _ => [("题面数字", INK), ("填入数字", BLUE), ("选中格", PALE_BLUE)],
    };
    ui.row().w_fill().justify_center().gap(16).children(|ui| {
        for (label, color) in items {
            ui.row().gap(6).h(20).children(|ui| {
                ui.column()
                    .size(12, 12)
                    .rounded(3)
                    .bg(color)
                    .when(color == PALE_BLUE, |b| b.border(1.5, BLUE))
                    .children(|_| {});
                ui.text(label).muted().text_size(13);
            });
        }
    });
}
