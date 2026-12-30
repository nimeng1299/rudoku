use crate::board::CandidateCheck;
use crate::play::{Explanation, Outcome, View};
use crate::{BLUE, FOOTER, GREEN, HEADER, PALE_BLUE, RED, Rudoku, tag, technique_names};
use cpui::{IconName as Icon, Response, Sizing, Ui};
use rudoku::{ChainLimit, Digit, Step, Techniques};
use std::fmt::{Display, Write};

const ROW_HEIGHT: f32 = 38.0;
const ROW_GAP: f32 = 4.0;
const KEYPAD_DIGITS: [Digit; 9] = [
    Digit::new(7).unwrap(),
    Digit::new(8).unwrap(),
    Digit::new(9).unwrap(),
    Digit::new(4).unwrap(),
    Digit::new(5).unwrap(),
    Digit::new(6).unwrap(),
    Digit::new(1).unwrap(),
    Digit::new(2).unwrap(),
    Digit::new(3).unwrap(),
];

pub(super) fn list(items: impl IntoIterator<Item = impl Display>) -> String {
    items
        .into_iter()
        .map(|item| item.to_string())
        .collect::<Vec<_>>()
        .join("、")
}

impl CandidateCheck<'_> {
    fn show(self, ui: &mut Ui<'_>) {
        let mut added = 0;
        let mut removed = 0;
        let mut details = String::new();
        for (cell, add, remove) in self.changes() {
            added += add.len();
            removed += remove.len();
            if !details.is_empty() {
                details.push('\n');
            }
            if !add.is_empty() {
                write!(details, "{cell} 补上候选 {}。", list(add.iter())).unwrap();
            }
            if !remove.is_empty() {
                write!(details, "{cell} 删除候选 {}。", list(remove.iter())).unwrap();
            }
        }
        let summary = match (added, removed) {
            (0, 0) => "候选数已完整，无需修改。".to_owned(),
            (0, _) => format!("删除 {removed} 个多余候选。"),
            (_, 0) => format!("补上 {added} 个候选。"),
            _ => format!("补上 {added} 个候选，删除 {removed} 个多余候选。"),
        };
        ui.text(summary).w_fill().font_semibold().text_color(BLUE);
        ui.text("逐格核对候选，排除同行、同列、同宫已有的数字，以及此前推理已排除的数字。")
            .w_fill()
            .line_height(22);
        if !details.is_empty() {
            ui.text(details)
                .w_fill()
                .text_size(14)
                .line_height(22)
                .muted();
        }
    }
}

impl Explanation<'_> {
    fn details(self) -> String {
        let mut text = String::new();
        let support = self.support;
        match self.step {
            Step::FullHouse { .. } => {
                let mut filled = support
                    .occupied
                    .iter()
                    .filter_map(|&c| self.before.value(c).digit())
                    .collect::<Vec<_>>();
                filled.sort_unstable();
                write!(text, "已填数字为 {}。", list(filled)).unwrap();
            }
            Step::Pointing { block, digit, .. } => {
                for row in block.cells().as_chunks::<3>().0 {
                    if row.iter().all(|c| support.occupied.contains(c)) {
                        write!(text, "第 {} 行在宫内已填满。", row[0].row() + 1).unwrap();
                    } else {
                        for &c in row.iter().filter(|c| support.occupied.contains(c)) {
                            write!(text, "{c} 已填 {}。", self.before.value(c).digit().unwrap())
                                .unwrap();
                        }
                    }
                }
                for by in &support.blockers {
                    let blocked = block
                        .cells()
                        .into_iter()
                        .filter(|c| by.sees(*c) && !support.occupied.contains(c));
                    write!(text, "{by} 已有 {digit}，排除了 {}。", list(blocked)).unwrap();
                }
            }
            Step::NakedSingle { .. } if !support.blockers.is_empty() => {
                let blocked = support
                    .blockers
                    .iter()
                    .filter_map(|c| self.before.value(*c).digit());
                write!(text, "同行、同列或同宫已有 {}。", list(blocked)).unwrap();
            }
            Step::NakedTriple { cells, .. } => {
                for &cell in cells {
                    let digits = self.before.candidates(cell);
                    write!(text, "{cell} 只剩 {{{}}}。", list(digits.iter())).unwrap();
                }
            }
            Step::HiddenTriple { unit, digits, .. } => {
                write!(text, "{unit}中，").unwrap();
                for &digit in digits {
                    let cells = self.before.positions(*unit, digit);
                    write!(text, "{digit} 只能放在 {}。", list(cells)).unwrap();
                }
            }
            Step::XWing { bases, digit, .. } => {
                for &base in bases {
                    let cells = self.before.positions(base, *digit);
                    write!(text, "{base}的 {digit} 只能放在 {}。", list(cells)).unwrap();
                }
            }
            Step::XYWing { pivot, wings, .. } => {
                for &wing in wings {
                    let digits = self.before.candidates(wing);
                    let unit = pivot.shared_unit(wing).expect("verified XY-Wing");
                    write!(
                        text,
                        "{wing} 只剩 {{{}}}，与 {pivot} 同在{unit}。",
                        list(digits.iter())
                    )
                    .unwrap();
                }
            }
            Step::SimpleColoring {
                digit,
                colors,
                links,
                ..
            } => {
                write!(text, "以下单元各有两格能放 {digit}。").unwrap();
                for &unit in links {
                    write!(
                        text,
                        "{unit}只有 {}。",
                        list(self.before.positions(unit, *digit))
                    )
                    .unwrap();
                }
                write!(
                    text,
                    "圆圈组为 {}，方框组为 {}。",
                    list(&colors[0]),
                    list(&colors[1])
                )
                .unwrap();
            }
            Step::XChain { .. } | Step::XYChain { .. } => {
                let length = self.step.chain_length().unwrap();
                let limit = self.chain_limit.length();
                write!(
                    text,
                    "本链 {length} 段，检查上限 {limit} 段。实线表示二选一，虚线表示不能同时成立。"
                )
                .unwrap();
            }
            Step::HiddenSingle { .. }
            | Step::Claiming { .. }
            | Step::NakedPair { .. }
            | Step::HiddenPair { .. } => {
                if !support.occupied.is_empty() {
                    write!(text, "{} 已填数。", list(&support.occupied)).unwrap();
                }
                for &cell in &support.blockers {
                    let digit = self.before.value(cell).digit().unwrap();
                    write!(text, "{cell} 已有 {digit}。").unwrap();
                }
            }
            _ => {}
        }
        for (cell, digit, step) in &support.exclusions {
            match step.saturating_sub(self.start_step) {
                0 => write!(text, "分析前已删除 {cell} 的候选 {digit}。"),
                n => write!(text, "第 {} 步已删除 {cell} 的候选 {digit}。", n + 1),
            }
            .unwrap();
        }
        text
    }

    fn effects(self) -> String {
        if let Some((_, digit, peers)) = self.step.placement() {
            if peers.is_empty() {
                return "其他格的候选不变。".to_owned();
            }
            return format!(
                "{} 同步删除候选 {digit}，共 {} 处。",
                list(peers),
                peers.len()
            );
        }
        let removals = self.step.eliminations();
        let mut visibility = String::new();
        for &(target, _) in &removals {
            let [a, b] = match self.step {
                Step::XYWing { wings, .. } => *wings,
                Step::XChain { links, .. } | Step::XYChain { links, .. } => {
                    [links[0].ends()[0].0, links.last().unwrap().ends()[1].0]
                }
                Step::SimpleColoring { colors, .. }
                    if !colors.iter().any(|side| side.contains(&target)) =>
                {
                    colors.each_ref().map(|side| {
                        *side
                            .iter()
                            .find(|&&c| target.sees(c))
                            .expect("verified color trap")
                    })
                }
                _ => continue,
            };
            write!(
                visibility,
                "{target} 与 {a} 同在{}，与 {b} 同在{}。",
                target.shared_unit(a).expect("verified visibility"),
                target.shared_unit(b).expect("verified visibility")
            )
            .unwrap();
        }
        let changes = removals.chunk_by(|a, b| a.0 == b.0).map(|group| {
            let cell = group[0].0;
            let digits = self.before.candidates(cell);
            let remaining = digits.iter().filter(|&d| !group.contains(&(cell, d)));
            format!(
                "{cell} 从 {{{}}} 变为 {{{}}}",
                list(digits.iter()),
                list(remaining)
            )
        });
        format!(
            "{visibility}{}。本步不填数。",
            changes.collect::<Vec<_>>().join("，")
        )
    }

    fn show(self, ui: &mut Ui<'_>) {
        let details = self.details();
        if !details.is_empty() {
            ui.text(details)
                .w_fill()
                .text_size(14)
                .line_height(22)
                .muted();
        }
        ui.text(self.step.reason()).w_fill().line_height(23);
        ui.column()
            .w_fill()
            .p(12)
            .gap(6)
            .rounded(10)
            .bg(PALE_BLUE)
            .children(|ui| {
                ui.text(self.step.action())
                    .w_fill()
                    .font_semibold()
                    .text_color(BLUE)
                    .line_height(23);
                ui.text(self.effects())
                    .w_fill()
                    .text_size(14)
                    .line_height(21);
            });
    }
}

impl Rudoku {
    pub(super) fn steps(&mut self, ui: &mut Ui<'_>, height: f32, board: &Response) {
        let count = self.step_count();
        // Let the summary use the remaining space when all rows fit.
        let rows = count as f32 * (ROW_HEIGHT + ROW_GAP);
        let short = rows <= height / 6.0;
        ui.column()
            .w_fill()
            .h(height)
            .p(16)
            .gap(8)
            .rounded(16)
            .bg_surface()
            .bordered()
            .children(|ui| {
                ui.row().w_fill().gap(8).children(|ui| {
                    ui.icon(Icon::ListOrdered).size(21).text_color(BLUE);
                    ui.heading("推理列表").text_size(18);
                    if self.outcome != Outcome::Pending {
                        tag(ui, &format!("共 {count} 步"));
                    }
                    ui.spacer();
                    let compact = ui.available_width() < 372.0;
                    if ui
                        .button("技巧设置")
                        .small()
                        .outline()
                        .icon(Icon::Settings)
                        .when(compact, |b| b.icon_only().tooltip("技巧设置"))
                        .clicked()
                    {
                        ui.open_dialog("技巧设置");
                    }
                    if ui.button("分析").small().primary().clicked() {
                        self.analyze();
                    }
                });
                if self.outcome != Outcome::Pending {
                    self.step_list(
                        ui,
                        if short {
                            Sizing::Fixed(rows)
                        } else {
                            Sizing::FILL
                        },
                    );
                }
                ui.separator();
                if let View::Step(index) = self.view {
                    self.step_detail(ui, index);
                } else if count == 0 {
                    self.summary(ui);
                    ui.spacer();
                } else {
                    ui.scroll()
                        .fill()
                        .when(!short, |s| s.max_h(104))
                        .gap(8)
                        .scrollbar_gutter()
                        .children(|ui| self.summary(ui));
                }
                ui.separator();
                self.keypad(ui, board);
            });
    }

    fn keypad(&mut self, ui: &mut Ui<'_>, board: &Response) {
        let compact = ui.window_size().0 < 920.0;
        let refocus_board = |ui: &mut Ui<'_>| {
            // Focusing an offscreen board would scroll the keypad out of reach.
            let rect = board.rect();
            if rect.y >= HEADER && rect.bottom() <= ui.window_size().1 - FOOTER {
                ui.focus(board);
            }
        };
        let current = self.current_board().value(self.selected).digit();
        let notes = self.board_content().candidates(self.selected);
        let editing_candidates = self.candidate_mode;
        ui.row().w_fill().gap(8).children(|ui| {
            ui.icon(Icon::Keyboard).size(18).text_color(BLUE);
            ui.text("小键盘").font_semibold();
            ui.text(self.selected).font_semibold().text_color(BLUE);
            ui.spacer();
            let hint = if !editing_candidates {
                "修改盘面会清空推理列表"
            } else if current.is_some() {
                "请选择空格编辑候选数"
            } else {
                "按数字增删，冲突标红"
            };
            ui.text(hint).text_size(13).muted();
        });
        ui.grid_cols(3).w_fill().gap(6).children(|ui| {
            for digit in KEYPAD_DIGITS {
                let active = !editing_candidates && current == Some(digit);
                let disabled = active || (editing_candidates && current.is_some());
                if ui
                    .button(digit)
                    .when(compact, |b| b.small())
                    .w_fill()
                    .when(active, |b| b.primary())
                    .disabled(disabled)
                    .clicked()
                {
                    self.edit_selected(Some(digit));
                    refocus_board(ui);
                }
            }
        });
        ui.grid_cols(2).w_fill().gap(6).children(|ui| {
            let (mode, tooltip, erase, can_erase) = if editing_candidates {
                (
                    "候选数模式",
                    "切换到填数",
                    "清空候选",
                    !notes.visible.is_empty(),
                )
            } else {
                ("填数模式", "切换到候选数模式", "删除", current.is_some())
            };
            if ui
                .button(mode)
                .icon(Icon::ArrowLeftRight)
                .outline()
                .when(editing_candidates, |b| b.primary())
                .when(compact, |b| b.small())
                .w_fill()
                .tooltip(tooltip)
                .clicked()
            {
                self.candidate_mode = !editing_candidates;
                refocus_board(ui);
            }
            if ui
                .button(erase)
                .icon(Icon::Eraser)
                .outline()
                .when(compact, |b| b.small())
                .w_fill()
                .disabled(!can_erase)
                .clicked()
            {
                self.edit_selected(None);
                refocus_board(ui);
            }
        });
    }

    fn step_list(&mut self, ui: &mut Ui<'_>, rows_height: Sizing) {
        let mut chosen = self.view;
        let reveal = std::mem::take(&mut self.reveal);
        let history = self.session.history();
        let mut theme = ui.theme();
        theme.row_height = ROW_HEIGHT;
        theme.muted = PALE_BLUE;
        ui.with_theme(theme, |ui| {
            let filled = self.analysis_start().filled_count();
            ui.sidebar_item(&mut chosen, View::Initial, self.start_label())
                .badge(format_args!("已填 {filled} 格"));
            if self.step_count() == 0 {
                return;
            }
            // Keep both endpoints accessible even for long solutions.
            let (_, rows) = ui
                .scroll()
                .w_fill()
                .h(rows_height)
                .gap(ROW_GAP)
                .scrollbar_gutter()
                .children_with_response(|ui| {
                    for index in 0..self.step_count() {
                        let (action, badge) = if index == 0 {
                            ("完善候选数".to_owned(), "候选检查")
                        } else {
                            let step = &history[index - 1].step;
                            (step.action(), step.technique())
                        };
                        ui.key(index, |ui| {
                            let item = ui
                                .sidebar_item(
                                    &mut chosen,
                                    View::Step(index),
                                    format_args!("{}.  {action}", index + 1),
                                )
                                .badge(badge)
                                .response();
                            if reveal && self.view == View::Step(index) {
                                ui.scroll_into_view(&item);
                            }
                        });
                    }
                });
            if reveal {
                match self.view {
                    View::Initial => ui.set_scroll_offset(&rows, 0),
                    View::End => ui.scroll_to_end(&rows),
                    View::Step(_) => {}
                }
            }
            ui.sidebar_item(&mut chosen, View::End, "结束盘面")
                .badge(format_args!(
                    "{} · 已填 {} 格",
                    self.outcome.label(),
                    self.session.board().filled_count()
                ));
        });
        if chosen != self.view {
            self.select(chosen);
        }
    }

    fn step_detail(&mut self, ui: &mut Ui<'_>, index: usize) {
        ui.row().w_fill().gap(8).children(|ui| {
            ui.heading(format_args!("第 {} 步", index + 1))
                .text_size(17);
            let label = if index == 0 {
                "完善候选数"
            } else {
                self.session.history()[index - 1].step.technique()
            };
            tag(ui, label);
            ui.spacer();
            let toggle = if self.after {
                "查看执行前"
            } else {
                "查看执行后"
            };
            if ui.button(toggle).small().outline().clicked() {
                self.after = !self.after;
            }
        });
        ui.key(("detail", index), |ui| {
            ui.scroll().fill().gap(8).scrollbar_gutter().children(|ui| {
                if let Some(explanation) = self.explanation() {
                    explanation.show(ui);
                } else {
                    self.candidate_check().show(ui);
                }
            });
        });
    }

    fn summary(&self, ui: &mut Ui<'_>) {
        match self.outcome {
            Outcome::Pending => {
                ui.text("点击「分析」，先完善候选数，再逐步推理。")
                    .w_fill()
                    .muted()
                    .line_height(22);
            }
            Outcome::Complete => {
                let history = self.session.history();
                ui.text("已完成，全部 27 个单元均符合规则。")
                    .w_fill()
                    .text_color(GREEN);
                if !history.is_empty() {
                    let counts = Techniques::default().enabled().filter_map(|kind| {
                        let count = history.iter().filter(|r| r.step.kind() == kind).count();
                        (count > 0).then(|| format!("{} {count} 步", kind.name()))
                    });
                    ui.text(format_args!("完善候选数 1 步、{}。", list(counts)))
                        .muted()
                        .w_fill()
                        .line_height(22);
                }
            }
            Outcome::Conflict(reason) => {
                ui.text(format_args!("局部矛盾 · {reason}。"))
                    .text_color(RED)
                    .w_fill()
                    .line_height(23);
            }
            Outcome::Stuck => {
                let techniques = self.session.techniques();
                if techniques.enabled().next().is_some() {
                    ui.text("目前启用的技巧找不到下一步。").w_fill();
                    let limit = techniques.chain_limit.length();
                    let mut checked = techniques;
                    checked.xy_chain &= limit >= ChainLimit::XY_MIN;
                    if checked.enabled().next().is_some() {
                        ui.text(format_args!(
                            "已检查的技巧为{}。可在「技巧设置」中调整。",
                            technique_names(checked)
                        ))
                        .w_fill()
                        .muted()
                        .line_height(22);
                    }
                    if techniques.x_chain || techniques.xy_chain {
                        let mut scope = format!("链长上限为 {limit} 段，未检查更长的链。");
                        if techniques.xy_chain && !checked.xy_chain {
                            scope.push_str("XY-Chain 至少需要 7 段，本次已跳过。");
                        }
                        ui.text(scope).w_fill().line_height(22);
                    }
                } else {
                    ui.text("尚未启用技巧。请在「技巧设置」中选择至少一项。")
                        .w_fill()
                        .line_height(22);
                }
            }
            Outcome::Failed(error) => {
                ui.text(error).text_color(RED).w_fill().line_height(22);
            }
        }
    }
}
