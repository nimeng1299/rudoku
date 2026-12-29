#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod board;
mod demo;
mod panels;

use cpui::{App, Color, FontSet, IconName as Icon, Locale, Options, Rect, Theme, Ui};
use demo::{Cell, STEPS, TARGET};

const BLUE: Color = Color::hex(0x365ee8);
const PALE_BLUE: Color = Color::hex(0xeaf0ff);
const INK: Color = Color::hex(0x1b2a46);
const MUTED: Color = Color::hex(0x61718c);
const WHITE: Color = Color::hex(0xffffff);
const BORDER: Color = Color::hex(0xdfe5ef);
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
    notes: bool,
    // Frame 0 is the initial board. Each step selects its resulting snapshot.
    current: usize,
    pasted: String,
    draft: board::Draft,
}

impl Default for Rudoku {
    fn default() -> Self {
        Self {
            selected: TARGET,
            notes: true,
            current: 0,
            pasted: String::new(),
            draft: board::Draft::default(),
        }
    }
}

impl Rudoku {
    fn go_to(&mut self, frame: usize) {
        self.current = frame;
        self.selected = if frame == 0 {
            TARGET
        } else {
            STEPS[frame - 1].cell
        };
    }

    fn toolbar(&mut self, ui: &mut Ui<'_>, width: f32) {
        let compact = width < 840.0;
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
                    ui.open_dialog("粘贴题目");
                }
                if ui
                    .button("重新开始")
                    .icon(Icon::RotateCcw)
                    .ghost()
                    .when(compact, |b| b.icon_only().tooltip("重新开始"))
                    .clicked()
                {
                    self.go_to(0);
                }
                ui.spacer();
                ui.switch(&mut self.notes, "显示候选");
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

    fn board_panel(&mut self, ui: &mut Ui<'_>, grid: board::Grid) {
        let selected = self.selected;
        ui.column()
            .w(grid.width() + PADDING * 2.0)
            .p(PADDING)
            .gap(12)
            .bg_surface()
            .bordered()
            .rounded(16)
            .children(|ui| {
                ui.row().w_fill().h(28).gap(9).children(|ui| {
                    ui.heading("数独棋盘").text_size(18);
                    tag(ui, "示例题");
                    ui.spacer();
                    ui.icon(Icon::Locate).size(16).text_color(BLUE);
                    ui.text(demo::coord(selected))
                        .font_semibold()
                        .text_color(BLUE);
                    ui.text(demo::entry(self.current, selected).description())
                        .muted()
                        .text_size(13);
                });
                grid.show(
                    ui,
                    &mut self.selected,
                    board::Content::Sample(self.current, self.notes),
                );
                board::legend(ui);
            });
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
                    self.board_panel(ui, grid);
                    self.steps(ui);
                });
            } else {
                ui.row().items_start().gap(GAP).children(|ui| {
                    self.board_panel(ui, grid);
                    ui.column().w(rail).children(|ui| self.steps(ui));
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
                let status = if self.current == 0 {
                    "初始盘面"
                } else {
                    "步骤回放"
                };
                ui.row().gap(7).children(|ui| {
                    ui.column()
                        .size(8, 8)
                        .rounded_full()
                        .bg(BLUE)
                        .children(|_| {});
                    ui.text(status).text_color(INK);
                });
                divider(ui);
                ui.text(format_args!("已填 {} / 81", demo::FILLED[self.current]));
                divider(ui);
                ui.text(format_args!("步骤 {} / {}", self.current, STEPS.len()));
                if width >= 640.0 {
                    ui.spacer();
                    ui.icon(Icon::Keyboard).size(16).text_color(MUTED);
                    ui.text("方向键移动选中格");
                }
            });
    }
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
