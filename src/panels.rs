use crate::demo::STEPS;
use crate::{BLUE, PALE_BLUE, Rudoku, tag};
use cpui::{IconName as Icon, Ui};

impl Rudoku {
    pub(super) fn steps(&mut self, ui: &mut Ui<'_>) {
        ui.column()
            .w_fill()
            .p(20)
            .gap(16)
            .rounded(16)
            .bg_surface()
            .bordered()
            .children(|ui| {
                ui.row().w_fill().gap(9).children(|ui| {
                    ui.icon(Icon::ListOrdered).size(21).text_color(BLUE);
                    ui.heading("解题步骤").text_size(18);
                    ui.spacer();
                    tag(ui, &format!("共 {} 步", STEPS.len()));
                });
                ui.separator();

                let mut theme = ui.theme();
                theme.row_height = 50.0;
                theme.muted = PALE_BLUE;
                let mut frame = self.current;
                ui.with_theme(theme, |ui| {
                    ui.column().w_fill().gap(5).children(|ui| {
                        ui.sidebar_item(&mut frame, 0, "初始盘面").icon(Icon::Table);
                        for (i, step) in STEPS.iter().enumerate() {
                            ui.sidebar_item(
                                &mut frame,
                                i + 1,
                                format_args!("{}.  {}", i + 1, step.action),
                            )
                            .badge(step.technique);
                        }
                    });
                });
                ui.separator();
                ui.row().w_fill().gap(10).children(|ui| {
                    if ui
                        .button("上一步")
                        .outline()
                        .large()
                        .w_fill()
                        .icon(Icon::ChevronLeft)
                        .disabled(frame == 0)
                        .clicked()
                    {
                        frame -= 1;
                    }
                    if ui
                        .button("下一步")
                        .primary()
                        .large()
                        .w_fill()
                        .icon_end(Icon::ChevronRight)
                        .disabled(frame == STEPS.len())
                        .clicked()
                    {
                        frame += 1;
                    }
                });
                if frame != self.current {
                    self.go_to(frame);
                }
            });
    }

    pub(super) fn dialogs(&mut self, ui: &mut Ui<'_>) {
        ui.dialog("新建").title("新建数独").children(|ui| {
            ui.text("点击选格或按方向键移动，输入 1 至 9，按退格键清除。")
                .w_fill();
            self.draft.show(ui);
            draft_footer(ui, "新建");
        });
        ui.dialog("粘贴题目").title("粘贴题目").children(|ui| {
            ui.text("输入 81 个数字或九行九列的题面，用 0 或英文句点表示空格。")
                .w_fill()
                .line_height(22);
            ui.textarea(&mut self.pasted)
                .aria_label("题面草稿")
                .mono()
                .autofocus()
                .w_fill()
                .multiline(9)
                .placeholder("在这里输入或粘贴题面");
            draft_footer(ui, "粘贴题目");
        });
        ui.dialog("使用说明")
            .title("Rudoku · 示例模式")
            .children(|ui| {
                for line in [
                    "选择步骤或使用「上一步」「下一步」切换示例盘面。「重新开始」回到初始盘面。",
                    "点击棋盘选格，按方向键移动。使用「显示候选」开关控制小数字的显示。",
                    "目前仅演示两个固定步骤，新建和粘贴的题目只供试填。",
                ] {
                    ui.text(line).w_fill().line_height(23);
                }
                if ui.button("知道了").primary().self_end().clicked() {
                    ui.close_dialog("使用说明");
                }
            });
    }
}

fn draft_footer(ui: &mut Ui<'_>, id: &str) {
    ui.text("当前仅供试填，尚未接入校验和导入。关闭后将丢弃草稿，示例进度不变。")
        .w_fill()
        .muted()
        .line_height(22);
    ui.row().w_fill().justify_end().gap(8).children(|ui| {
        if ui.button("关闭").outline().clicked() {
            ui.close_dialog(id);
        }
        ui.button("载入题目").primary().disabled(true);
    });
}
