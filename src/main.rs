#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod board;
mod demo;
mod dialogs;
mod panels;
mod play;

use cpui::{
    App, Color, FontSet, IconName as Icon, Key, Locale, Options, Rect, Response, Theme, Ui,
};
use play::{Outcome, View};
use rudoku::{Board, Cell, Digit, InputError, Session, Techniques};

const BLUE: Color = Color::hex(0x365ee8);
const PALE_BLUE: Color = Color::hex(0xeaf0ff);
const INK: Color = Color::hex(0x1b2a46);
const MUTED: Color = Color::hex(0x61718c);
const WHITE: Color = Color::hex(0xffffff);
const BORDER: Color = Color::hex(0xdfe5ef);
const GREEN: Color = Color::hex(0x04785f);
const RED: Color = Color::hex(0xc43646);
const HEADER: f32 = 68.0;
const FOOTER: f32 = 42.0;
const GAP: f32 = 20.0;
const PADDING: f32 = 20.0;

fn theme() -> Theme {
    Theme {
        background: Color::hex(0xf3f6fb),
        foreground: INK,
        muted_foreground: MUTED,
        muted: Color::hex(0xf0f4fa),
        border: BORDER,
        control_height: 36.0,
        control_height_lg: 42.0,
        ..Theme::light().with_accent(BLUE).with_radius(8)
    }
}

fn fonts() -> FontSet {
    let mut fonts = FontSet::default();
    fonts.cjk_language = Some("zh-CN".into());
    fonts
}

fn main() -> Result<(), cpui::Error> {
    let options = Options::new("Rudoku · 数独步骤")
        .size(1040, 800)
        .min_size(440, 560)
        .locale(Locale::zh_cn())
        .fonts(fonts())
        .theme(theme());
    cpui::run(options, Rudoku::default())
}

struct Rudoku {
    selected: Cell,
    show_candidates: bool,
    candidate_mode: bool,
    candidate_edits: [board::CandidateEdits; 81],
    // Edits made after the candidate check must not overwrite the original notes.
    corrected_edits: Option<[board::CandidateEdits; 81]>,
    sample: bool,
    original: [Option<Digit>; 81],
    session: Session,
    outcome: Outcome,
    view: View,
    after: bool,
    reveal: bool,
    pasted: String,
    draft: board::Draft,
    input_error: Option<InputError>,
}

impl Default for Rudoku {
    fn default() -> Self {
        let board: Board = demo::PUZZLE.parse().expect("valid demo puzzle");
        Self {
            selected: Cell::default(),
            show_candidates: true,
            candidate_mode: false,
            candidate_edits: [board::CandidateEdits::default(); 81],
            corrected_edits: None,
            sample: true,
            original: board.givens(),
            session: Session::new(board),
            outcome: Outcome::Pending,
            view: View::Initial,
            after: false,
            reveal: false,
            pasted: String::new(),
            draft: board::Draft::default(),
            input_error: None,
        }
    }
}

impl Rudoku {
    fn toolbar(&mut self, ui: &mut Ui<'_>, width: f32) {
        let compact = width < 960.0;
        ui.row()
            .w_fill()
            .h(HEADER)
            .px(if compact { 12 } else { 26 })
            .bg_surface()
            .gap(if compact { 2 } else { 8 })
            .children(|ui| {
                ui.canvas(36, 36).pointer_events_none().paint(|p| {
                    p.rounded(Rect::new(0.0, 0.0, 36.0, 36.0), 10.0, BLUE);
                    for i in [0, 1, 3, 5, 7, 8] {
                        let x = 7.0 + (i % 3) as f32 * 8.0;
                        let y = 7.0 + (i / 3) as f32 * 8.0;
                        let color = if i == 1 || i == 7 {
                            WHITE.alpha(0.58)
                        } else {
                            WHITE
                        };
                        p.rounded(Rect::new(x, y, 6.0, 6.0), 1.4, color);
                    }
                    p.rounded(Rect::new(15.0, 15.0, 6.0, 6.0), 1.4, Color::hex(0x65efce));
                });
                if width >= 580.0 {
                    ui.text("Rudoku").font_bold().text_size(23).mr(12);
                }
                if !compact {
                    divider(ui);
                }
                if ui
                    .button("新建")
                    .icon(Icon::Plus)
                    .outline()
                    .when(compact, |b| b.icon_only().tooltip("新建"))
                    .clicked()
                {
                    self.draft = board::Draft::default();
                    self.input_error = None;
                    ui.open_dialog("新建");
                }
                if ui
                    .button("粘贴题目")
                    .icon(Icon::Clipboard)
                    .ghost()
                    .when(compact, |b| b.icon_only().tooltip("粘贴题目"))
                    .clicked()
                {
                    self.pasted.clear();
                    self.input_error = None;
                    ui.open_dialog("粘贴题目");
                }
                if ui
                    .button("重新开始")
                    .icon(Icon::RotateCcw)
                    .ghost()
                    .when(compact, |b| b.icon_only().tooltip("重新开始"))
                    .clicked()
                {
                    self.restart();
                }
                let previous = self.previous();
                if ui
                    .button("上一步")
                    .icon(Icon::ChevronLeft)
                    .ghost()
                    .when(compact, |b| b.icon_only().tooltip("上一步"))
                    .disabled(previous.is_none())
                    .clicked()
                    && let Some(view) = previous
                {
                    self.select(view);
                }
                let next = self.next();
                if ui
                    .button("下一步")
                    .icon(Icon::ChevronRight)
                    .ghost()
                    .when(compact, |b| b.icon_only().tooltip("下一步"))
                    .disabled(next.is_none())
                    .clicked()
                    && let Some(view) = next
                {
                    self.select(view);
                }
                ui.spacer();
                ui.switch(&mut self.show_candidates, "显示候选");
                if !compact {
                    divider(ui);
                }
                if ui
                    .button("使用说明")
                    .ghost()
                    .icon(Icon::Help)
                    .icon_only()
                    .tooltip("使用说明")
                    .clicked()
                {
                    ui.open_dialog("使用说明");
                }
            });
        ui.separator();
    }

    fn board_content(&self) -> board::Content<'_> {
        board::Content::Puzzle {
            board: self.current_board(),
            show_candidates: self.show_candidates,
            candidate_mode: self.candidate_mode,
            candidate_edits: self.visible_edits(),
            check: (self.view == View::Step(0)).then(|| self.candidate_check()),
            explanation: self.explanation(),
            conflict: match self.outcome {
                Outcome::Conflict(reason) => Some(reason),
                _ => None,
            },
        }
    }

    fn board_panel(&mut self, ui: &mut Ui<'_>, grid: board::Grid) -> Response {
        let mut selected = self.selected;
        let content = self.board_content();
        let response = ui
            .column()
            .w(grid.width() + PADDING * 2.0)
            .p(PADDING)
            .gap(12)
            .bg_surface()
            .bordered()
            .rounded(16)
            .children(|ui| {
                ui.row().w_fill().h(28).gap(9).children(|ui| {
                    ui.heading("数独棋盘").text_size(18);
                    match self.view {
                        View::Step(index) => tag(ui, &format!("第 {} 步", index + 1)),
                        View::End => tag(ui, "结束盘面"),
                        View::Initial if !self.starts_at_original() => tag(ui, self.start_label()),
                        View::Initial if self.sample => tag(ui, "示例题"),
                        View::Initial => {}
                    }
                    ui.spacer();
                    ui.icon(Icon::Locate).size(16).text_color(BLUE);
                    ui.text(selected.to_string())
                        .font_semibold()
                        .text_color(BLUE);
                    ui.text(content.description(selected))
                        .muted()
                        .text_size(13)
                        .truncate();
                    if ui
                        .button("候选来源")
                        .small()
                        .ghost()
                        .icon(Icon::Search)
                        .icon_only()
                        .tooltip("候选来源")
                        .clicked()
                    {
                        ui.open_dialog("候选来源");
                    }
                });
                let response = grid.show(ui, &mut selected, content);
                board::legend(ui, content);
                response
            });
        self.selected = selected;
        board::handle_cell_input(ui, &response, |digit| self.edit_selected(digit));
        response
    }

    fn workspace(&mut self, ui: &mut Ui<'_>, width: f32, height: f32) {
        let narrow = width < 920.0;
        let inset = if narrow { 12.0 } else { 22.0 };
        let available = width - 2.0 * inset;
        let space = if narrow {
            available.min(680.0)
        } else {
            // The board's heading, legend and axes make it 53 px taller than wide.
            (available - GAP - 360.0)
                .min(height - HEADER - FOOTER - 2.0 * inset - 55.0)
                .clamp(494.0, 812.0)
        };
        let grid = board::Grid::with_width(space - 2.0 * PADDING);
        let rail = (available - space - GAP).min(460.0);
        ui.scroll().fill().py(inset).items_center().children(|ui| {
            if narrow {
                ui.column().w(space).gap(14).children(|ui| {
                    let board = self.board_panel(ui, grid);
                    self.steps(
                        ui,
                        (height - HEADER - FOOTER - 2.0 * inset).clamp(420.0, 680.0),
                        &board,
                    );
                });
            } else {
                ui.row().items_start().gap(GAP).children(|ui| {
                    let board = self.board_panel(ui, grid);
                    ui.column()
                        .w(rail)
                        .children(|ui| self.steps(ui, space + 53.0, &board));
                });
            }
        });
    }

    fn status(&self, ui: &mut Ui<'_>, width: f32) {
        ui.separator();
        ui.row()
            .w_fill()
            .h(FOOTER)
            .px(if width < 600.0 { 16 } else { 26 })
            .bg_surface()
            .gap(12)
            .text_size(13)
            .muted()
            .children(|ui| {
                let count = self.step_count();
                let (label, number) = match self.view {
                    View::Initial if count > 0 => (self.start_label(), 0),
                    View::Step(index) => (if self.after { "执行后" } else { "执行前" }, index + 1),
                    _ => (self.outcome.label(), count),
                };
                ui.row().gap(7).children(|ui| {
                    ui.column()
                        .size(8, 8)
                        .rounded_full()
                        .bg(BLUE)
                        .children(|_| {});
                    ui.text(label).text_color(INK);
                });
                divider(ui);
                ui.text(format_args!(
                    "已填 {} / 81",
                    self.current_board().filled_count()
                ));
                divider(ui);
                ui.text(format_args!("步骤 {number} / {count}"));
                if width >= 640.0 {
                    ui.spacer();
                    let techniques = self.session.techniques();
                    if width < 1260.0 {
                        ui.text(format_args!(
                            "启用技巧  {} 项",
                            techniques.enabled().count()
                        ));
                    } else {
                        ui.text(format_args!("启用技巧  {}", technique_names(techniques)));
                    }
                }
            });
    }
}

fn technique_names(techniques: Techniques) -> String {
    if techniques.enabled().next().is_none() {
        return "无".to_owned();
    }
    techniques
        .enabled()
        .map(|t| t.name())
        .collect::<Vec<_>>()
        .join("、")
}

fn divider(ui: &mut Ui<'_>) {
    ui.column().h(18).w(1).mx(5).bg(BORDER).children(|_| {});
}

fn tag(ui: &mut Ui<'_>, text: &str) {
    ui.row()
        .bg(PALE_BLUE)
        .rounded(6)
        .px(9)
        .py(4)
        .children(|ui| {
            ui.text(text).text_color(BLUE).font_semibold().text_size(12);
        });
}

impl App for Rudoku {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if ui.key_pressed(Key::Escape) && self.view != View::Initial {
            self.select(View::Initial);
        }
        let (width, height) = ui.window_size();
        ui.column().fill().children(|ui| {
            self.toolbar(ui, width);
            self.workspace(ui, width, height);
            self.status(ui, width);
        });
        self.dialogs(ui);
    }
}

#[cfg(test)]
mod tests;
