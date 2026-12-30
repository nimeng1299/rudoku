use crate::{BLUE, RED, Rudoku, View};
use cpui::Ui;
use rudoku::{ChainLimit, Digit, Value};

impl Rudoku {
    pub(super) fn dialogs(&mut self, ui: &mut Ui<'_>) {
        ui.dialog("新建").title("新建数独").children(|ui| {
            ui.text("点击选格或按方向键移动，输入 1 至 9，按 0、退格键或 Delete 清除。")
                .w_fill()
                .line_height(22);
            if self.draft.show(ui) {
                self.input_error = None;
            }
            self.draft_footer(ui, "新建");
        });
        ui.dialog("粘贴题目").title("粘贴题目").children(|ui| {
            ui.text("输入一行 81 格或九行九格，用 0 或英文句点表示空格。")
                .w_fill()
                .line_height(22);
            if ui
                .textarea(&mut self.pasted)
                .aria_label("题面草稿")
                .mono()
                .autofocus()
                .w_fill()
                .multiline(9)
                .placeholder("在这里输入或粘贴题面")
                .changed()
            {
                self.input_error = None;
            }
            self.draft_footer(ui, "粘贴题目");
        });
        ui.dialog("技巧设置").title("启用技巧").children(|ui| {
            ui.text("更改设置会清空列表，保留当前盘面。点击「分析」后使用新设置。")
                .w_fill()
                .muted();
            let mut techniques = self.session.techniques();
            ui.column().w_fill().gap(6).children(|ui| {
                for pair in techniques.options().chunks_mut(2) {
                    ui.row().w_fill().gap(12).children(|ui| {
                        for (kind, enabled) in pair {
                            ui.column().w_fill().children(|ui| {
                                ui.switch(enabled, kind.name());
                            });
                        }
                    });
                }
            });
            ui.row().w_fill().gap(8).children(|ui| {
                let n = techniques.chain_limit.length();
                ui.text(format_args!("链长上限  {n} 段")).font_semibold();
                ui.spacer();
                for (label, length) in [("缩短", n - 2), ("加长", n + 2)] {
                    let limit = ChainLimit::new(length);
                    if ui
                        .button(label)
                        .outline()
                        .small()
                        .disabled(limit.is_none())
                        .clicked()
                        && let Some(limit) = limit
                    {
                        techniques.chain_limit = limit;
                    }
                }
            });
            ui.text("强、弱关系各算一段。X-Chain 从 3 段起，XY-Chain 从 7 段起。")
                .w_fill()
                .text_size(13)
                .muted();
            if techniques != self.session.techniques() {
                self.prepare_analysis(self.current_board().clone(), techniques);
            }
            if ui.button("完成").primary().self_end().clicked() {
                ui.close_dialog("技巧设置");
            }
        });
        ui.dialog("候选来源")
            .title(format_args!("{} · 候选来源", self.selected))
            .children(|ui| self.sources(ui));
        ui.dialog("使用说明").title("Rudoku · 使用说明").children(|ui| {
            for line in [
                "点击「分析」，第 1 步先完善候选数，补上缺少的候选，删除多余的候选。再从当前盘面逐步推理。再次分析会替换列表。",
                "点击选格，按方向键移动。用主键盘或数字小键盘（开启 Num Lock）输入 1 至 9，按 0、退格键或 Delete 清除。修改填数会重算候选并清空推理列表。点放大镜查看候选来源。",
                "点「填数模式」切换到「候选数模式」。选中空格后，按 1 至 9 增删候选，按 0 清空候选。冲突的候选会标红，仍可编辑。编辑候选不影响推理。",
                "点击任一步查看依据，对照执行前后的盘面。绿色标记表示依据或待填格，删除线表示待删候选。隐藏候选时仍会显示本步涉及的数字。",
                "XY-Wing 的连线标出中心、两翼和删数格。简单着色用绿圈和紫框区分两组。",
                "链中实线表示两项恰有一项成立，虚线表示不能同时成立。方框标出两个端点，红线连到共同影响的格子。",
                "用「上一步」「下一步」浏览，点击「结束盘面」查看结果。按 Esc 回到本次分析的起点，点击「重新开始」回到原题。",
            ] {
                ui.text(line).w_fill().line_height(23);
            }
            if ui.button("知道了").primary().self_end().clicked() {
                ui.close_dialog("使用说明");
            }
        });
    }

    fn draft_footer(&mut self, ui: &mut Ui<'_>, id: &str) {
        if let Some(error) = self.input_error {
            ui.text(error).text_color(RED).w_fill().line_height(22);
        } else {
            ui.text("成功载入后将替换当前题目并清空推理列表。")
                .w_fill()
                .muted()
                .line_height(22);
        }
        ui.row().w_fill().justify_end().gap(8).children(|ui| {
            if ui.button("关闭").outline().clicked() {
                ui.close_dialog(id);
            }
            if ui.button("载入题目").primary().clicked() {
                let board = if id == "新建" {
                    self.draft.board()
                } else {
                    self.pasted.parse()
                };
                match board {
                    Ok(board) => {
                        self.load(board);
                        self.sample = false;
                        ui.close_dialog(id);
                    }
                    Err(error) => self.input_error = Some(error),
                }
            }
        });
    }

    fn sources(&mut self, ui: &mut Ui<'_>) {
        let cell = self.selected;
        let board = self.current_board();
        let start = self.analysis_start().step_count();
        let mut jump = None;
        match board.value(cell) {
            Value::Given(digit) => {
                ui.text(format_args!("题目给定了数字 {digit}。"));
            }
            Value::Placed { digit, step } if step <= start => {
                ui.text(format_args!("分析前已填入 {digit}。"));
            }
            Value::Placed { digit, step } => {
                let index = step - start;
                if ui
                    .button(format_args!("第 {} 步填入了 {digit}", index + 1))
                    .outline()
                    .clicked()
                {
                    jump = Some(index);
                }
            }
            Value::Empty => {
                ui.column().w_fill().gap(6).children(|ui| {
                    for digit in Digit::all() {
                        ui.row().w_fill().gap(12).h(30).children(|ui| {
                            ui.text(digit).font_semibold().text_color(BLUE);
                            let blockers = board
                                .blockers(cell, digit)
                                .map(|c| c.to_string())
                                .collect::<Vec<_>>();
                            if !blockers.is_empty() {
                                ui.text(format_args!("{} 已有 {digit}", blockers.join("、")))
                                    .muted();
                            } else if let Some(step) = board.excluded_by(cell, digit) {
                                if step <= start {
                                    ui.text(format_args!("分析前已删除候选 {digit}")).muted();
                                    return;
                                }
                                let index = step - start;
                                if ui
                                    .button(format_args!("第 {} 步删除了候选 {digit}", index + 1))
                                    .outline()
                                    .small()
                                    .clicked()
                                {
                                    jump = Some(index);
                                }
                            } else {
                                ui.text("仍可填入");
                            }
                        });
                    }
                });
            }
        }
        if let Some(index) = jump {
            self.select(View::Step(usize::from(index)));
            ui.close_dialog("候选来源");
        }
        if ui.button("关闭").outline().self_end().clicked() {
            ui.close_dialog("候选来源");
        }
    }
}
