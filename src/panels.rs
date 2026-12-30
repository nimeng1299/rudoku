use crate::play::{Explanation, Layer, View};
use crate::{BLUE, GREEN, PALE_BLUE, RED, Rudoku, tag, technique_names};
use cpui::{IconName as Icon, Ui};
use rudoku::{ChainLimit, Step, Techniques};
use std::fmt::{Display, Write};

fn list(items: impl IntoIterator<Item = impl Display>) -> String {
    items
        .into_iter()
        .map(|item| item.to_string())
        .collect::<Vec<_>>()
        .join("、")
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
            write!(text, "第 {step} 步已删除 {cell} 的候选 {digit}。").unwrap();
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
        if self.layer == Layer::Direction {
            ui.text(self.step.hint()).w_fill().line_height(24);
            return;
        }
        let details = self.details();
        if !details.is_empty() {
            ui.text(details)
                .w_fill()
                .text_size(14)
                .line_height(22)
                .muted();
        }
        ui.text(self.step.reason()).w_fill().line_height(23);
        if self.layer == Layer::Conclusion {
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
}

impl Rudoku {
    pub(super) fn steps(&mut self, ui: &mut Ui<'_>) {
        ui.column().w_fill().gap(16).children(|ui| {
            ui.column()
                .w_fill()
                .p(20)
                .gap(14)
                .rounded(16)
                .bg_surface()
                .bordered()
                .children(|ui| {
                    self.heading(ui);
                    self.hint_panel(ui);
                });
            self.history(ui);
        });
    }

    fn heading(&self, ui: &mut Ui<'_>) {
        ui.row().w_fill().gap(9).children(|ui| {
            if let View::Review { index, after } = self.view {
                ui.icon(Icon::History).size(21).text_color(BLUE);
                let when = if after { "执行后" } else { "执行前" };
                ui.heading(format_args!("第 {} 步 · {when}", index + 1))
                    .text_size(18);
                ui.spacer();
                tag(ui, self.session.history()[index].step.technique());
            } else {
                ui.icon(Icon::Lightbulb).size(21).text_color(BLUE);
                ui.heading("逐步提示").text_size(18);
                ui.spacer();
                if ui
                    .button("技巧设置")
                    .small()
                    .outline()
                    .icon(Icon::Settings)
                    .clicked()
                {
                    ui.open_dialog("技巧设置");
                }
            }
        });
    }

    fn hint_panel(&mut self, ui: &mut Ui<'_>) {
        match self.view {
            View::Preview { layer, .. } => self.preview(ui, layer),
            View::Review { index, after } => self.replay(ui, index, after),
            View::Complete => {
                let history = self.session.history();
                ui.text("已完成，全部 27 个单元均符合规则。")
                    .w_fill()
                    .text_color(GREEN);
                if !history.is_empty() {
                    let counts = Techniques::default().enabled().filter_map(|kind| {
                        let count = history.iter().filter(|r| r.step.kind() == kind).count();
                        (count > 0).then(|| format!("{} {count} 步", kind.name()))
                    });
                    ui.text(format_args!("{}。", list(counts)))
                        .muted()
                        .w_fill()
                        .line_height(22);
                }
            }
            View::Conflict(reason) => {
                ui.text(format_args!("局部矛盾 · {reason}。"))
                    .text_color(RED)
                    .w_fill()
                    .line_height(23);
            }
            View::Stuck => {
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
            View::Ready | View::Failed(_) => {
                if let View::Failed(error) = self.view {
                    ui.text(error).text_color(RED).w_fill().line_height(22);
                } else {
                    ui.text("先观察盘面，再逐层查看证据和结论。只有点击「应用本步」才会改变盘面。")
                        .w_fill()
                        .muted()
                        .line_height(23);
                }
                if ui
                    .button("提示")
                    .icon(Icon::Lightbulb)
                    .primary()
                    .large()
                    .w_fill()
                    .clicked()
                {
                    self.request_hint();
                }
            }
        }
    }

    fn preview(&mut self, ui: &mut Ui<'_>, layer: Layer) {
        let (title, next) = match layer {
            Layer::Direction => ("1 / 3   观察哪里", "展开证据"),
            Layer::Evidence => ("2 / 3   为什么", "显示结论"),
            Layer::Conclusion => ("3 / 3   本步改变什么", "应用本步"),
        };
        let explanation = self.explanation().unwrap();
        ui.row().w_fill().gap(8).children(|ui| {
            ui.text(title).font_semibold().text_color(BLUE);
            if layer != Layer::Direction {
                ui.spacer();
                tag(ui, explanation.step.technique());
            }
        });
        explanation.show(ui);
        ui.row().w_fill().gap(10).children(|ui| {
            if ui.button("取消").outline().large().clicked() {
                self.resume();
            }
            let icon = if layer == Layer::Conclusion {
                Icon::Check
            } else {
                Icon::ChevronRight
            };
            if ui
                .button(next)
                .icon_end(icon)
                .primary()
                .large()
                .w_fill()
                .clicked()
            {
                self.advance_preview();
            }
        });
    }

    fn replay(&mut self, ui: &mut Ui<'_>, index: usize, after: bool) {
        self.explanation().unwrap().show(ui);
        ui.row().w_fill().gap(10).children(|ui| {
            let toggle = if after {
                "查看执行前"
            } else {
                "查看执行后"
            };
            if ui.button(toggle).outline().w_fill().clicked() {
                self.view = View::Review {
                    index,
                    after: !after,
                };
            }
            if ui.button("返回当前").primary().w_fill().clicked() {
                self.resume();
            }
        });
    }

    fn history(&mut self, ui: &mut Ui<'_>) {
        ui.column()
            .w_fill()
            .p(20)
            .gap(12)
            .rounded(16)
            .bg_surface()
            .bordered()
            .children(|ui| {
                let history = self.session.history();
                ui.row().w_fill().gap(9).children(|ui| {
                    ui.icon(Icon::ListOrdered).size(21).text_color(BLUE);
                    ui.heading("推理历史").text_size(18);
                    ui.spacer();
                    tag(ui, &format!("共 {} 步", history.len()));
                });
                if history.is_empty() {
                    ui.text("应用第一步后，可在这里回看依据和变化。")
                        .muted()
                        .w_fill()
                        .text_size(14)
                        .line_height(22);
                    return;
                }
                let mut chosen = match self.view {
                    View::Review { index, .. } => Some(index),
                    _ => None,
                };
                let mut clicked = None;
                let mut theme = ui.theme();
                theme.row_height = 44.0;
                theme.muted = PALE_BLUE;
                ui.with_theme(theme, |ui| {
                    ui.scroll()
                        .w_fill()
                        .h(48 * history.len().min(4) as i32)
                        .gap(4)
                        .children(|ui| {
                            for (i, record) in history.iter().enumerate().rev() {
                                ui.key(i, |ui| {
                                    if ui
                                        .sidebar_item(
                                            &mut chosen,
                                            Some(i),
                                            format_args!("{}.  {}", i + 1, record.step.action()),
                                        )
                                        .badge(record.step.technique())
                                        .clicked()
                                    {
                                        clicked = Some(i);
                                    }
                                });
                            }
                        });
                });
                if let Some(index) = clicked {
                    self.review(index);
                }
            });
    }
}
