use cpui::{Color, CursorIcon, Font, FontWeight, Key, Painter, Rect, Response, Ui};

use crate::demo::{self, Cell, Entry};
use crate::{BLUE, INK, MUTED, PALE_BLUE, WHITE};

const AXIS: f32 = 22.0;
const DIGITS: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];

#[derive(Default)]
pub struct Draft {
    selected: Cell,
    cells: [[&'static str; 9]; 9],
}

impl Draft {
    pub fn show(&mut self, ui: &mut Ui<'_>) {
        let grid = Grid::with_width(ui.available_width().min(396.0));
        let response = ui
            .column()
            .self_center()
            .children(|ui| grid.show(ui, &mut self.selected, Content::Draft(&self.cells)));
        ui.focus_on_open(&response);
        let (row, col) = self.selected;
        if ui.key_pressed_on(&response, Key::Backspace) || ui.key_pressed_on(&response, Key::Delete)
        {
            self.cells[row][col] = "";
        } else if let Some(ime) = ui.ime_on(&response)
            && let [digit @ b'1'..=b'9'] = ime.text().as_bytes()
        {
            self.cells[row][col] = DIGITS[(digit - b'1') as usize];
        }
    }
}

#[derive(Clone, Copy)]
pub enum Content<'a> {
    Sample(usize, bool),
    Draft(&'a [[&'static str; 9]; 9]),
}

impl Content<'_> {
    fn entry(self, cell: Cell) -> Entry {
        match self {
            Self::Sample(frame, _) => demo::entry(frame, cell),
            Self::Draft(cells) => match cells[cell.0][cell.1] {
                "" => Entry::Blank,
                d => Entry::Given(d),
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
        (inside.contains(&x) && inside.contains(&y))
            .then(|| ((y / self.pitch()) as usize, (x / self.pitch()) as usize))
    }

    pub fn show(self, ui: &mut Ui<'_>, selected: &mut Cell, content: Content<'_>) -> Response {
        let pointer = ui.pointer();
        let hit = |rect: Rect| pointer.and_then(|(x, y)| self.hit((x - rect.x, y - rect.y)));
        let canvas = ui.canvas(self.width(), self.side + AXIS + 3.0);
        let canvas = match content {
            Content::Draft(_) => canvas.ime().aria_label("题面草稿"),
            Content::Sample(..) => canvas
                .keys(&[Key::Left, Key::Right, Key::Up, Key::Down])
                .aria_label("数独棋盘"),
        };
        let response = canvas
            .track_pointer()
            .aria_description("用方向键移动选中格")
            .aria_value(format_args!(
                "{}，{}",
                demo::coord(*selected),
                content.entry(*selected).description()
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
        let (r, c) = selected;
        if ui.key_pressed_on(&response, Key::Left) {
            *c = c.saturating_sub(1);
        }
        if ui.key_pressed_on(&response, Key::Right) {
            *c = (*c + 1).min(8);
        }
        if ui.key_pressed_on(&response, Key::Up) {
            *r = r.saturating_sub(1);
        }
        if ui.key_pressed_on(&response, Key::Down) {
            *r = (*r + 1).min(8);
        }
        response
    }

    fn draw(self, p: &mut Painter<'_>, content: Content<'_>, selected: Cell, hover: Option<Cell>) {
        let pitch = self.pitch();
        let axis = |index: usize| AXIS + index as f32 * pitch;
        let notes = matches!(content, Content::Sample(_, true));

        for (i, label) in DIGITS.iter().enumerate() {
            let pos = axis(i) + pitch / 2.0;
            let font = Font::ui(13.0).weight(FontWeight::SEMIBOLD);
            centered(
                p,
                font,
                (pos, 8.0),
                label,
                if i == selected.1 { BLUE } else { MUTED },
            );
            centered(
                p,
                font,
                (8.0, pos),
                label,
                if i == selected.0 { BLUE } else { MUTED },
            );
        }

        for row in 0..9 {
            for col in 0..9 {
                let cell = (row, col);
                let (x, y) = (axis(col), axis(row));
                let center = (x + pitch / 2.0, y + pitch / 2.0);
                let bg = if cell == selected {
                    PALE_BLUE
                } else if Some(cell) == hover {
                    Color::hex(0xf1f5fb)
                } else {
                    WHITE
                };
                p.rect(Rect::new(x, y, pitch, pitch), bg);
                if cell == selected {
                    outline(p, x + 1.5, y + 1.5, pitch - 3.0, 2.3, BLUE);
                }
                let font = Font::ui(pitch * 0.54);
                match content.entry(cell) {
                    Entry::Blank => {}
                    Entry::Given(d) => centered(p, font.bold(), center, d, INK),
                    Entry::Placed(d) => centered(p, font, center, d, BLUE),
                    Entry::Notes(digits) if notes => draw_notes(p, (x, y), pitch, digits),
                    Entry::Notes(_) => {}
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
    }
}

fn draw_notes(p: &mut Painter<'_>, (x, y): (f32, f32), pitch: f32, digits: &str) {
    let small = pitch / 3.0;
    let font = Font::ui((small * 0.70).max(11.0)).weight(FontWeight::MEDIUM);
    for digit in digits.bytes() {
        let idx = (digit - b'1') as usize;
        let at = (
            x + (0.5 + (idx % 3) as f32) * small,
            y + (0.5 + (idx / 3) as f32) * small,
        );
        centered(p, font, at, DIGITS[idx], Color::hex(0x596b87));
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

pub fn legend(ui: &mut Ui<'_>) {
    ui.row().w_fill().justify_center().gap(22).children(|ui| {
        for (label, color) in [("题面数字", INK), ("填入数字", BLUE), ("选中格", PALE_BLUE)]
        {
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
