use super::*;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role, Setup};
use rudoku::{Board, Digit};

#[path = "../tests/fixtures/mod.rs"]
mod fixtures;

const TARGET: Cell = Cell::new(2, 6).unwrap();

fn window(width: u32, height: u32, scale: f32) -> Harness<Rudoku> {
    let setup = Setup::new()
        .size(width as f32, height as f32)
        .scale(scale)
        .theme(theme())
        .fonts(fonts());
    Harness::with(setup, Rudoku::default())
}

fn click(h: &mut Harness<Rudoku>, name: &str) {
    h.click(Role::Button, name);
}

fn cell(row: usize, col: usize) -> Cell {
    Cell::new(row, col).unwrap()
}

fn board_value(h: &Harness<Rudoku>) -> String {
    h.get(Role::Image, "数独棋盘")
        .node
        .value()
        .unwrap()
        .to_owned()
}

#[test]
fn hiding_candidates_keeps_only_the_marks_for_the_current_layer() {
    let mut h = window(1120, 800, 1.0);
    let board = h.get(Role::Image, "数独棋盘").rect();
    let pitch = (board.w - 44.0) / 9.0;
    // Inspect the rendered cell interiors, ignoring grid lines and the selection border.
    let ink = |h: &Harness<Rudoku>, cell: Cell| {
        let image = h.snapshot();
        let x = (board.x + 22.0 + cell.col() as f32 * pitch) as usize;
        let y = (board.y + 22.0 + cell.row() as f32 * pitch) as usize;
        let inner = 5..pitch as usize - 5;
        inner
            .clone()
            .flat_map(|dy| {
                let offset = (y + dy) * image.width as usize + x;
                &image.pixels[offset + inner.start..offset + inner.end]
            })
            .filter(|&&pixel| (pixel >> 8) & 0xff < 170)
            .count()
    };
    assert!(ink(&h, cell(0, 3)) > 0);
    h.click(Role::Switch, "显示候选");
    assert_eq!(ink(&h, cell(0, 3)), 0);
    assert_eq!(ink(&h, TARGET), 0);
    assert_eq!(ink(&h, cell(2, 0)), 0);
    click(&mut h, "提示");
    assert_eq!(ink(&h, cell(2, 0)), 0);
    click(&mut h, "展开证据");
    assert!(ink(&h, cell(2, 0)) > 0);
    assert!(ink(&h, cell(2, 1)) > 0);
    assert_eq!(ink(&h, TARGET), 0);
    click(&mut h, "显示结论");
    assert!(ink(&h, TARGET) > 0);
    assert_eq!(ink(&h, cell(0, 3)), 0);
    click(&mut h, "应用本步");
    assert_eq!(ink(&h, TARGET), 0);
    assert_eq!(ink(&h, cell(2, 0)), 0);
    preview(&mut h);
    for peer in [cell(0, 6), cell(1, 6), cell(2, 0)] {
        assert!(ink(&h, peer) > 0);
    }
    h.key(Key::Escape);
    assert_eq!(ink(&h, TARGET), 0);
    assert_eq!(ink(&h, cell(2, 0)), 0);
}

#[test]
fn select_cells_across_scales_and_resize() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let mut h = window(1120, 800, scale);
        for (w, height) in [(1120, 800), (946, 725)] {
            h.resize(w, height);
            let bounds = h.get(Role::Image, "数独棋盘").rect();
            let side = bounds.w - 44.0;
            let origin = (bounds.x + 22.0, bounds.y + 22.0);
            for (x, y, (r, c)) in [
                (3.0, 3.0, (0, 0)),
                (side - 3.0, 3.0, (0, 8)),
                (3.0, side - 3.0, (8, 0)),
                (side - 3.0, side - 3.0, (8, 8)),
                (side / 2.0, side / 2.0, (4, 4)),
                (side / 3.0 - 2.0, 6.0, (0, 2)),
                (side / 3.0 + 2.0, 6.0, (0, 3)),
            ] {
                h.click_at((origin.0 + x, origin.1 + y));
                assert_eq!(
                    h.app.selected,
                    cell(r, c),
                    "scale {scale}, bounds {bounds:?}"
                );
            }
            h.click_at((origin.0 - 5.0, origin.1 + 5.0));
            assert_eq!(h.app.selected, cell(0, 3));
        }
    }
}

#[test]
fn board_focus_controls_keyboard_selection() {
    let mut h = window(1040, 800, 1.0);
    h.click(Role::Image, "数独棋盘");
    assert_eq!(h.app.selected, cell(4, 4));
    h.key(Key::Left);
    h.key(Key::Up);
    assert_eq!(h.app.selected, cell(3, 3));
    h.click(Role::Switch, "显示候选");
    h.key(Key::Right);
    assert_eq!(h.app.selected, cell(3, 3));
    assert!(h.app.session.history().is_empty());
}

fn preview(h: &mut Harness<Rudoku>) {
    for name in ["提示", "展开证据", "显示结论"] {
        click(h, name);
    }
}

fn apply(h: &mut Harness<Rudoku>) {
    preview(h);
    click(h, "应用本步");
}

fn paste(h: &mut Harness<Rudoku>, text: &str) {
    click(h, "粘贴题目");
    // cpui-test models the text supplied by the host with a paste shortcut.
    h.ctx.input.text.push_str(text);
    h.shortcut(Shortcut::command('v'));
    click(h, "载入题目");
}

fn has_text(h: &Harness<Rudoku>, part: &str) -> bool {
    h.all(Role::Label)
        .iter()
        .any(|node| node.name().is_some_and(|s| s.contains(part)))
}

#[test]
fn preview_reveals_one_layer_at_a_time_and_cancel_preserves_the_board() {
    let mut h = window(1040, 800, 1.0);
    let initial = h.app.current_board().clone();
    assert!(h.get(Role::Button, "撤销").node.is_disabled());
    click(&mut h, "提示");
    assert!(has_text(&h, "看看第 1 宫"));
    assert!(!has_text(&h, "R3C1"));
    assert!(h.find(Role::Button, "应用本步").is_none());
    click(&mut h, "展开证据");
    assert!(has_text(&h, "R3C1、R3C2"));
    assert!(has_text(&h, "R2C4 已有 5"));
    assert!(!has_text(&h, "R3C7"));
    h.click(Role::Switch, "显示候选");
    h.resize(946, 725);
    h.frame();
    click(&mut h, "显示结论");
    assert!(has_text(&h, "删除 R3C7 的候选 5"));
    assert!(has_text(&h, "从 {3、5} 变为 {3}"));
    assert_eq!(h.app.current_board(), &initial);
    click(&mut h, "取消");
    preview(&mut h);
    h.key(Key::Escape);
    assert!(matches!(h.app.view, View::Ready));
    assert!(h.app.session.history().is_empty());
    assert_eq!(h.app.current_board(), &initial);
}

#[test]
fn confirm_undo_and_redo_follow_the_two_step_walkthrough() {
    let mut h = window(1040, 800, 1.0);
    let initial = h.app.current_board().clone();
    preview(&mut h);
    let confirm = h.get(Role::Button, "应用本步").center();
    h.click_at(confirm);
    h.click_at(confirm);
    h.frame();
    let middle = h.app.current_board().clone();
    assert_eq!(h.app.session.history().len(), 1);
    assert_eq!(middle.filled_count(), initial.filled_count());
    assert_eq!(board_value(&h), "R3C7，候选 3");
    assert_eq!(middle.excluded_by(TARGET, Digit::new(5).unwrap()), Some(1));
    preview(&mut h);
    assert!(has_text(&h, "第 1 步已删除 R3C7 的候选 5"));
    assert!(has_text(&h, "R1C7、R2C7、R3C1 同步删除候选 3，共 3 处"));
    click(&mut h, "应用本步");
    assert_eq!(board_value(&h), "R3C7，推导数字 3");
    let history = h.app.session.history().to_vec();
    assert_eq!(history.len(), 2);
    click(&mut h, "撤销");
    assert_eq!(h.app.current_board(), &middle);
    click(&mut h, "撤销");
    assert_eq!(h.app.current_board(), &initial);
    click(&mut h, "重做");
    assert_eq!(h.app.current_board(), &middle);
    click(&mut h, "重做");
    assert!(h.get(Role::Button, "重做").node.is_disabled());
    assert_eq!(h.app.session.history(), history);
}

#[test]
fn history_and_candidate_sources_review_before_and_after_without_seeking() {
    let mut h = window(1040, 800, 1.0);
    apply(&mut h);
    click(&mut h, "候选来源");
    click(&mut h, "第 1 步删除了候选 5");
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
    assert!(h.find(Role::Button, "应用本步").is_none());
    assert!(h.get(Role::Button, "撤销").node.is_disabled());
    click(&mut h, "返回当前");
    apply(&mut h);
    let history = h.app.session.history().to_vec();
    h.click(Role::Link, "1.  删除 R3C7 的候选 5");
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
    assert!(has_text(&h, "R2C4 已有 5"));
    click(&mut h, "查看执行后");
    assert_eq!(board_value(&h), "R3C7，候选 3");
    h.click(Role::Link, "2.  在 R3C7 填入 3");
    assert_eq!(board_value(&h), "R3C7，候选 3");
    assert!(has_text(&h, "共 3 处"));
    click(&mut h, "查看执行后");
    assert_eq!(board_value(&h), "R3C7，推导数字 3");
    click(&mut h, "查看执行前");
    h.click(Role::Switch, "显示候选");
    h.resize(920, 760);
    h.frame();
    assert_eq!(h.app.current_board(), &history[0].after);
    assert_eq!(h.app.session.history(), history);
    h.key(Key::Escape);
    assert_eq!(h.app.current_board(), &history[1].after);
}

#[test]
fn invalid_paste_preserves_progress_and_valid_import_starts_a_new_puzzle() {
    let mut h = window(1040, 800, 1.0);
    apply(&mut h);
    preview(&mut h);
    let history = h.app.session.history().to_vec();
    for (bad, message) in [
        (".".repeat(80), "从 R9C9 起缺失"),
        (".".repeat(82), "从第 82 格起多余"),
        ("98x".to_owned(), "第 1 行第 3 个字符"),
        (format!("99{}", ".".repeat(79)), "R1C1 和 R1C2 重复填写了 9"),
    ] {
        paste(&mut h, &bad);
        assert!(has_text(&h, message));
        assert_eq!(h.app.pasted, bad);
        h.key(Key::Escape);
        assert_eq!(h.app.session.history(), history);
        assert!(h.find(Role::Button, "应用本步").is_some());
    }
    let puzzle = format!("{}\n{}", "123......", ".........\n".repeat(8));
    paste(&mut h, &puzzle);
    assert_eq!(h.app.current_board(), &puzzle.parse::<Board>().unwrap());
    assert_eq!(board_value(&h), "R1C1，题面数字 1");
    assert!(h.app.session.history().is_empty());
    assert!(matches!(h.app.view, View::Ready));
    assert!(!h.app.session.can_redo());
}

#[test]
fn draft_validates_duplicates_then_loads_the_corrected_board() {
    let mut h = window(1120, 800, 1.0);
    click(&mut h, "新建");
    h.type_text("9");
    h.key(Key::Right);
    h.type_text("9");
    assert_eq!(
        h.get(Role::Image, "题面草稿").node.value(),
        Some("R1C2，题面数字 9")
    );
    click(&mut h, "载入题目");
    assert!(has_text(&h, "R1C1 和 R1C2 重复填写了 9"));
    assert!(h.app.sample);
    h.click(Role::Image, "题面草稿");
    for _ in 0..4 {
        h.key(Key::Up);
    }
    for _ in 0..3 {
        h.key(Key::Left);
    }
    h.key(Key::Backspace);
    assert_eq!(
        h.get(Role::Image, "题面草稿").node.value(),
        Some("R1C2，空格")
    );
    h.type_text("7");
    click(&mut h, "载入题目");
    assert!(!h.app.sample);
    assert_eq!(h.app.current_board().filled_count(), 2);
    assert_eq!(board_value(&h), "R1C1，题面数字 9");
}

#[test]
fn technique_changes_navigation_and_restart_discard_old_previews() {
    let mut h = window(1040, 800, 1.0);
    preview(&mut h);
    click(&mut h, "技巧设置");
    for name in [
        "最后一格",
        "唯一位置",
        "宫内锁定",
        "行列指向宫",
        "显性数对",
        "隐性数对",
        "显性三数组",
        "隐性三数组",
        "X-Wing",
        "XY-Wing",
        "简单着色",
        "X-Chain",
        "XY-Chain",
    ] {
        h.click(Role::Switch, name);
    }
    click(&mut h, "完成");
    assert!(matches!(h.app.view, View::Ready));
    click(&mut h, "提示");
    assert!(matches!(h.app.view, View::Stuck));
    assert!(has_text(&h, "已检查的技巧为唯一候选"));
    click(&mut h, "技巧设置");
    h.click(Role::Switch, "宫内锁定");
    click(&mut h, "完成");
    apply(&mut h);
    preview(&mut h);
    click(&mut h, "撤销");
    assert!(matches!(h.app.view, View::Ready));
    preview(&mut h);
    click(&mut h, "重做");
    assert!(matches!(h.app.view, View::Ready));
    preview(&mut h);
    click(&mut h, "重新开始");
    assert!(matches!(h.app.view, View::Ready));
    assert!(!h.app.session.can_redo());
    assert_eq!(
        h.app.current_board(),
        &demo::PUZZLE.parse::<Board>().unwrap()
    );
}

#[test]
fn complete_contradictory_and_empty_puzzles_have_distinct_stops() {
    let mut h = window(1040, 800, 1.0);
    paste(&mut h, &".".repeat(81));
    click(&mut h, "提示");
    assert!(has_text(&h, "目前启用的技巧找不到下一步"));
    paste(&mut h, &format!("12345678.........9{}", ".".repeat(63)));
    assert!(has_text(&h, "R1C9 没有可用候选"));
    assert!(h.find(Role::Button, "提示").is_none());
    paste(&mut h, &format!("123456.........7..{}", ".".repeat(63)));
    assert!(has_text(&h, "第 1 行缺少数字 7，且没有可放位置"));
    paste(
        &mut h,
        "53467891267219534819834256785976142342685379171392485696153728428741963534528617.",
    );
    apply(&mut h);
    assert!(matches!(h.app.view, View::Complete));
    assert!(has_text(&h, "最后一格 1 步"));
    assert!(h.find(Role::Button, "提示").is_none());
    click(&mut h, "重新开始");
    assert_eq!(h.app.current_board().filled_count(), 80);
    assert!(matches!(h.app.view, View::Ready));
}

#[test]
fn rejected_placement_keeps_the_last_trusted_board() {
    let mut h = window(1040, 800, 1.0);
    // The two leading cells both have only 1 left. Placing it in R1C1
    // would remove the last candidate of R1C2.
    paste(&mut h, &format!("..345678.29{}", ".".repeat(70)));
    let initial = h.app.current_board().clone();
    apply(&mut h);
    assert!(has_text(&h, "步骤校验失败，R1C2 没有可用候选"));
    assert!(h.find(Role::Button, "应用本步").is_none());
    assert_eq!(h.app.current_board(), &initial);
    assert!(h.app.session.history().is_empty());
}

#[test]
fn narrow_layout_scrolls_to_preview_and_confirm() {
    let mut h = window(440, 560, 1.0);
    let board = h.get(Role::Image, "数独棋盘").rect();
    assert!(board.x > 0.0 && board.x + board.w <= 440.0);
    for label in ["提示", "展开证据", "显示结论", "应用本步"] {
        h.scroll_at((220.0, 400.0), 0.0, 1400.0);
        h.settle();
        let (_, y) = h.get(Role::Button, label).center();
        assert!((HEADER..560.0 - FOOTER).contains(&y), "{y}");
        click(&mut h, label);
    }
    assert_eq!(h.app.session.history().len(), 1);
}

#[test]
fn scroll_back_to_the_first_of_many_steps_then_return_to_completion() {
    let mut h = window(960, 725, 1.0);
    let puzzle =
        "534678912672195348198342567859761423426853791713924856961537284287419635345286179"
            .replace('9', ".");
    paste(&mut h, &puzzle);
    for _ in 0..9 {
        apply(&mut h);
    }
    assert!(matches!(h.app.view, View::Complete));
    let newest = h.get(Role::Link, "9.  在 R9C9 填入 9").center();
    h.scroll_at(newest, 0.0, 240.0);
    h.settle();
    h.click(Role::Link, "1.  在 R3C2 填入 9");
    assert_eq!(h.app.current_board(), &puzzle.parse::<Board>().unwrap());
    click(&mut h, "查看执行后");
    assert_eq!(h.app.current_board().filled_count(), 73);
    click(&mut h, "返回当前");
    assert!(matches!(h.app.view, View::Complete));
    assert_eq!(h.app.session.history().len(), 9);
}

#[test]
fn enabled_techniques_control_preview_stops_and_completion_counts() {
    let mut h = window(1040, 800, 1.0);
    let all = "最后一格、唯一候选、唯一位置、宫内锁定、行列指向宫、显性数对、隐性数对、显性三数组、隐性三数组、X-Wing、XY-Wing、简单着色、X-Chain、XY-Chain";
    paste(&mut h, &".".repeat(81));
    click(&mut h, "提示");
    assert!(has_text(&h, &format!("已检查的技巧为{all}")));
    click(&mut h, "技巧设置");
    for name in all.split('、') {
        h.click(Role::Switch, name);
    }
    click(&mut h, "完成");
    click(&mut h, "提示");
    assert!(has_text(&h, "尚未启用技巧"));
    click(&mut h, "技巧设置");
    h.click(Role::Switch, "唯一位置");
    click(&mut h, "完成");
    click(&mut h, "提示");
    assert!(has_text(&h, "已检查的技巧为唯一位置。"));
    paste(
        &mut h,
        "53467891267219534819834256785976142342685379171392485696153728428741963534528617.",
    );
    apply(&mut h);
    assert!(has_text(&h, "唯一位置 1 步"));
    assert!(!has_text(&h, "最后一格 1 步"));
}

#[test]
fn hidden_single_uses_a_unit_even_when_the_target_has_all_nine_candidates() {
    let mut h = window(1040, 800, 1.0);
    paste(
        &mut h,
        "000000000000700000000000700070000000000000000000000000007000000000000000000000000",
    );
    click(&mut h, "提示");
    assert!(has_text(&h, "看看第 1 宫，数字 7"));
    click(&mut h, "展开证据");
    assert!(has_text(&h, "只有 R1C1 能放"));
    assert!(has_text(&h, "R2C4 已有 7"));
    assert_eq!(h.app.current_board().candidates(cell(0, 0)).len(), 9);
    click(&mut h, "显示结论");
    assert!(has_text(&h, "在 R1C1 填入 7"));
    click(&mut h, "应用本步");
    assert_eq!(board_value(&h), "R1C1，推导数字 7");
}

#[test]
fn elimination_steps_show_exact_changes_and_replay_the_selected_target() {
    let mut h = window(1120, 900, 1.0);
    for (puzzle, name, evidence, effect, before, after) in [
        (
            fixtures::CLAIMING,
            "行列指向宫",
            "R2C2、R2C3",
            "R3C2 从 {4、7} 变为 {4}",
            "R3C2，候选 4、7",
            "R3C2，候选 4",
        ),
        (
            fixtures::NAKED_PAIR,
            "显性数对",
            "R8C3 和 R8C4",
            "R8C2 从 {3、7} 变为 {7}",
            "R8C2，候选 3、7",
            "R8C2，候选 7",
        ),
        (
            fixtures::HIDDEN_PAIR,
            "隐性数对",
            "R5C9 和 R7C9",
            "R5C9 从 {1、6、9} 变为 {1、9}",
            "R5C9，候选 1、6、9",
            "R5C9，候选 1、9",
        ),
        (
            fixtures::NAKED_TRIPLE,
            "显性三数组",
            "R2C1 只剩 {6、8}。R4C1 只剩 {7、8}。R6C1 只剩 {6、7}。",
            "R3C1 从 {1、6、8、9} 变为 {1、9}",
            "R3C1，候选 1、6、8、9",
            "R3C1，候选 1、9",
        ),
        (
            fixtures::HIDDEN_TRIPLE,
            "隐性三数组",
            "3 只能放在 R9C2、R9C3、R9C4。6 只能放在 R9C2、R9C3。9 只能放在 R9C3、R9C4。",
            "R9C2 从 {2、3、5、6、7、8} 变为 {3、6}",
            "R9C2，候选 2、3、5、6、7、8",
            "R9C2，候选 3、6",
        ),
        (
            fixtures::X_WING_ROWS,
            "X-Wing",
            "第 3 行的 6 只能放在 R3C3、R3C8。第 5 行的 6 只能放在 R5C3、R5C8。",
            "R2C3 从 {2、6、8} 变为 {2、8}，R4C8 从 {2、6} 变为 {2}",
            "R2C3，候选 2、6、8",
            "R2C3，候选 2、8",
        ),
        (
            fixtures::X_WING_COLUMNS,
            "X-Wing",
            "第 4 列的 1 只能放在 R2C4、R5C4。第 9 列的 1 只能放在 R2C9、R5C9。",
            "R2C8 从 {1、4、8} 变为 {4、8}，R5C2 从 {1、2} 变为 {2}",
            "R2C8，候选 1、4、8",
            "R2C8，候选 4、8",
        ),
        (
            fixtures::XY_WING,
            "XY-Wing",
            "R7C4 只剩 {5、7}，与 R4C4 同在第 4 列。R5C5 只剩 {5、8}，与 R4C4 同在第 5 宫。",
            "R5C4 从 {4、5、8} 变为 {4、8}，R7C5 从 {3、5} 变为 {3}",
            "R5C4，候选 4、5、8",
            "R5C4，候选 4、8",
        ),
        (
            fixtures::COLOR_TRAP,
            "简单着色",
            "第 4 宫只有 R4C2、R5C3。第 4 行只有 R4C2、R4C5。",
            "R5C4 从 {3、5、8} 变为 {3、8}，R9C5 从 {5、6、8} 变为 {6、8}",
            "R5C4，候选 3、5、8",
            "R5C4，候选 3、8",
        ),
        (
            fixtures::COLOR_WRAP,
            "简单着色",
            "方框组的 R1C5 和 R4C5 同在第 5 列",
            "R3C8 从 {2、6} 变为 {6}",
            "R1C5，候选 2、6、7",
            "R1C5，候选 6、7",
        ),
    ] {
        paste(&mut h, puzzle);
        click(&mut h, "提示");
        assert!(!has_text(&h, evidence));
        click(&mut h, "展开证据");
        assert!(has_text(&h, name));
        assert!(has_text(&h, evidence));
        assert!(!has_text(&h, effect));
        click(&mut h, "显示结论");
        assert!(has_text(&h, effect));
        click(&mut h, "应用本步");
        assert_eq!(board_value(&h), after);
        let action = h.app.session.history()[0].step.action();
        h.click(Role::Link, &format!("1.  {action}"));
        assert_eq!(board_value(&h), before);
        assert!(has_text(&h, effect));
        click(&mut h, "查看执行后");
        assert_eq!(board_value(&h), after);
        click(&mut h, "返回当前");
    }
}

fn candidate_marked(h: &Harness<Rudoku>, c: Cell, digit: usize, deletion: bool) -> bool {
    candidate_has_color(h, c, digit, |r, g, b| {
        if deletion {
            r.saturating_sub(g) > 80
        } else {
            g.saturating_sub(r) > 60 && g > b
        }
    })
}

fn candidate_has_color(
    h: &Harness<Rudoku>,
    c: Cell,
    digit: usize,
    matches: impl Fn(u8, u8, u8) -> bool,
) -> bool {
    let board = h.get(Role::Image, "数独棋盘").rect();
    let pitch = (board.w - 44.0) / 9.0;
    let size = pitch / 3.0;
    let image = h.snapshot();
    let x = (board.x + 22.0 + c.col() as f32 * pitch + ((digit - 1) % 3) as f32 * size) as usize;
    let y = (board.y + 22.0 + c.row() as f32 * pitch + ((digit - 1) / 3) as f32 * size) as usize;
    // Sample the glyph, excluding selection borders and the inset frame
    // around the XY-Wing pivot in the direction layer.
    let inset = 6;
    (inset..size as usize - inset).any(|dy| {
        let start = (y + dy) * image.width as usize + x;
        image.pixels[start + inset..start + size as usize - inset]
            .iter()
            .any(|&pixel| {
                let [_, r, g, b] = pixel.to_be_bytes();
                matches(r, g, b)
            })
    })
}

#[test]
fn subsets_mark_only_present_witnesses_then_strike_the_targets_with_notes_hidden() {
    let mut h = window(1120, 900, 1.0);
    h.click(Role::Switch, "显示候选");
    for (puzzle, witness, digits, absent, target, removed) in [
        (fixtures::HIDDEN_PAIR, cell(4, 8), [1, 9], 2, cell(4, 8), 6),
        (fixtures::NAKED_TRIPLE, cell(1, 0), [6, 8], 7, cell(2, 0), 8),
        (
            fixtures::HIDDEN_TRIPLE,
            cell(8, 1),
            [3, 6],
            9,
            cell(8, 1),
            5,
        ),
    ] {
        paste(&mut h, puzzle);
        click(&mut h, "提示");
        assert!(!candidate_marked(&h, witness, digits[0], false));
        click(&mut h, "展开证据");
        for (button, show_deletion) in [("显示结论", false), ("应用本步", true)] {
            for digit in digits {
                assert!(candidate_marked(&h, witness, digit, false));
            }
            assert!(!candidate_marked(&h, witness, absent, false));
            assert_eq!(candidate_marked(&h, target, removed, true), show_deletion);
            click(&mut h, button);
        }
        for digit in digits {
            assert!(!candidate_marked(&h, witness, digit, false));
        }
        assert!(!candidate_marked(&h, target, removed, true));
    }
}

#[test]
fn x_wing_reveals_four_corners_before_marking_either_target_with_notes_hidden() {
    let mut h = window(1120, 900, 1.0);
    h.click(Role::Switch, "显示候选");
    for (puzzle, digit, hint, reason, corners, targets) in [
        (
            fixtures::X_WING_ROWS,
            6,
            "看看第 3 行和第 5 行",
            "两个 6 不能同列",
            [cell(2, 2), cell(2, 7), cell(4, 2), cell(4, 7)],
            [cell(1, 2), cell(3, 7)],
        ),
        (
            fixtures::X_WING_COLUMNS,
            1,
            "看看第 4 列和第 9 列",
            "两个 1 不能同行",
            [cell(1, 3), cell(1, 8), cell(4, 3), cell(4, 8)],
            [cell(1, 7), cell(4, 1)],
        ),
    ] {
        paste(&mut h, puzzle);
        click(&mut h, "提示");
        assert!(has_text(&h, hint));
        assert!(!has_text(&h, reason));
        for corner in corners {
            assert!(!candidate_marked(&h, corner, digit, false));
        }
        click(&mut h, "展开证据");
        assert!(has_text(&h, reason));
        for (button, strike) in [("显示结论", false), ("应用本步", true)] {
            for corner in corners {
                assert!(candidate_marked(&h, corner, digit, false));
                assert!(!candidate_marked(&h, corner, digit, true));
            }
            for target in targets {
                assert_eq!(candidate_marked(&h, target, digit, true), strike);
            }
            click(&mut h, button);
        }
        assert_eq!(h.app.session.history().len(), 1);
        click(&mut h, "候选来源");
        click(&mut h, &format!("第 1 步删除了候选 {digit}"));
        assert!(candidate_marked(&h, targets[1], digit, true));
        click(&mut h, "查看执行后");
        assert!(!candidate_marked(&h, targets[1], digit, true));
        click(&mut h, "返回当前");
        preview(&mut h);
        assert!(has_text(&h, &format!("在 {} 填入 2", targets[1])));
    }
}

#[test]
fn enabling_x_wing_after_a_stall_completes_a_puzzle_and_counts_both_directions() {
    let mut h = window(1120, 900, 1.0);
    paste(&mut h, fixtures::X_WING_REPLAY);
    click(&mut h, "技巧设置");
    h.click(Role::Switch, "X-Chain");
    h.click(Role::Switch, "XY-Chain");
    h.click(Role::Switch, "X-Wing");
    click(&mut h, "完成");
    apply(&mut h);
    assert_eq!(
        h.app.session.history()[0].step.kind(),
        rudoku::Technique::HiddenPair
    );
    click(&mut h, "提示");
    assert!(matches!(h.app.view, View::Stuck));
    assert!(!has_text(&h, "X-Wing"));
    click(&mut h, "技巧设置");
    h.click(Role::Switch, "X-Wing");
    click(&mut h, "完成");
    for action in [
        "删除 R3C9、R7C4 的候选 2",
        "删除 R6C2、R6C7、R6C9、R7C5、R7C7 的候选 5",
    ] {
        preview(&mut h);
        assert!(has_text(&h, action));
        click(&mut h, "应用本步");
    }
    for _ in 0..36 {
        apply(&mut h);
    }
    assert!(matches!(h.app.view, View::Complete));
    assert!(has_text(&h, "X-Wing 2 步"));
    assert_eq!(h.app.session.history().len(), 39);
}

#[test]
fn xy_wing_shows_both_sight_lines_and_strikes_only_in_the_conclusion() {
    let mut h = window(1120, 900, 1.0);
    paste(&mut h, fixtures::XY_WING);
    h.click(Role::Switch, "显示候选");
    click(&mut h, "提示");
    let pivot = cell(3, 3);
    assert!(has_text(&h, "看看 R4C4 的两个候选"));
    assert!(!candidate_marked(&h, pivot, 7, false));
    click(&mut h, "展开证据");
    assert!(has_text(&h, "两翼至少有一格是 5"));
    let sight = "R7C5 与 R7C4 同在第 7 行，与 R5C5 同在第 5 列";
    assert!(!has_text(&h, sight));
    for (witness, digits) in [(pivot, [7, 8]), (cell(6, 3), [5, 7]), (cell(4, 4), [5, 8])] {
        for d in digits {
            assert!(candidate_marked(&h, witness, d, false));
        }
    }
    assert!(!candidate_marked(&h, cell(6, 4), 5, true));
    click(&mut h, "显示结论");
    assert!(has_text(&h, sight));
    for target in [cell(4, 3), cell(6, 4)] {
        assert!(candidate_marked(&h, target, 5, true));
    }
    click(&mut h, "取消");
    assert!(h.app.session.history().is_empty());
    assert!(!candidate_marked(&h, pivot, 7, false));
}

#[test]
fn coloring_keeps_both_groups_visible_through_wrap_and_trap_previews() {
    let mut h = window(1120, 1000, 1.0);
    h.click(Role::Switch, "显示候选");
    for (puzzle, reason, digit, circle, square, target) in [
        (
            fixtures::COLOR_WRAP,
            "同色冲突",
            2,
            cell(0, 8),
            cell(0, 4),
            cell(0, 4),
        ),
        (
            fixtures::COLOR_TRAP,
            "异色夹击",
            5,
            cell(3, 1),
            cell(3, 4),
            cell(4, 3),
        ),
    ] {
        let purple = |r: u8, g: u8, b: u8| b.saturating_sub(g) > 80 && r > g;
        paste(&mut h, puzzle);
        click(&mut h, "提示");
        assert!(!has_text(&h, reason));
        assert!(!candidate_has_color(&h, square, digit, purple));
        click(&mut h, "展开证据");
        assert!(has_text(&h, reason));
        assert!(candidate_marked(&h, circle, digit, false));
        assert!(candidate_has_color(&h, square, digit, purple));
        assert!(!candidate_marked(&h, target, digit, true));
        click(&mut h, "显示结论");
        assert!(candidate_marked(&h, target, digit, true));
        assert!(!candidate_marked(&h, circle, digit, true));
        if puzzle == fixtures::COLOR_TRAP {
            assert!(has_text(
                &h,
                "R5C4 与 R7C4 同在第 4 列，与 R4C5 同在第 5 宫"
            ));
        }
        click(&mut h, "应用本步");
        click(&mut h, "候选来源");
        click(&mut h, &format!("第 1 步删除了候选 {digit}"));
        assert!(has_text(&h, reason));
        assert!(candidate_marked(&h, target, digit, true));
        click(&mut h, "查看执行后");
        assert!(!candidate_marked(&h, target, digit, true));
        assert!(!candidate_has_color(&h, square, digit, purple));
        click(&mut h, "返回当前");
    }
}

#[test]
fn enabling_coloring_breaks_a_stall_and_preserves_the_source_for_xy_wing() {
    let mut h = window(1120, 1000, 1.0);
    paste(&mut h, fixtures::COLOR_TRAP);
    click(&mut h, "技巧设置");
    h.click(Role::Switch, "X-Chain");
    h.click(Role::Switch, "XY-Chain");
    h.click(Role::Switch, "简单着色");
    click(&mut h, "完成");
    click(&mut h, "提示");
    assert!(matches!(h.app.view, View::Stuck));
    click(&mut h, "技巧设置");
    h.click(Role::Switch, "简单着色");
    click(&mut h, "完成");
    apply(&mut h);
    preview(&mut h);
    assert!(has_text(&h, "第 1 步已删除 R9C5 的候选 5"));
    assert!(has_text(&h, "删除 R7C2、R9C4 的候选 5"));
    click(&mut h, "应用本步");
    for _ in 0..17 {
        apply(&mut h);
    }
    assert!(matches!(h.app.view, View::Complete));
    assert!(has_text(&h, "XY-Wing 1 步、简单着色 1 步"));
}

#[test]
fn chain_preview_links_both_endpoints_and_strikes_only_common_targets() {
    let mut h = window(1280, 1120, 1.0);
    h.click(Role::Switch, "显示候选");
    for (puzzle, start, end, digit, inner, bridge, target, strong, weak, sight) in [
        (
            fixtures::X_CHAIN,
            cell(6, 3),
            cell(3, 1),
            5,
            cell(8, 4),
            5,
            cell(3, 3),
            "1 强 · 第 8 宫的 5 只能放在 R7C4 或 R9C5",
            "2 弱 · R9C5 和 R9C2 同在第 9 行",
            "R4C4 与 R7C4 同在第 4 列，与 R4C2 同在第 4 行",
        ),
        (
            fixtures::XY_CHAIN,
            cell(6, 2),
            cell(8, 6),
            1,
            cell(6, 2),
            7,
            cell(6, 6),
            "7 强 · R9C7 只剩 6 和 1",
            "4 弱 · R7C6 和 R9C6 同在第 6 列",
            "R7C7 与 R7C3 同在第 7 行，与 R9C7 同在第 7 列",
        ),
    ] {
        let purple = |r: u8, g: u8, b: u8| b.saturating_sub(g) > 80 && r > g;
        paste(&mut h, puzzle);
        click(&mut h, "提示");
        assert!(!has_text(&h, strong));
        assert!(!candidate_has_color(&h, start, digit, purple));
        click(&mut h, "展开证据");
        assert!(has_text(&h, strong) && has_text(&h, weak));
        assert!(has_text(&h, "方框端点"));
        assert!(candidate_has_color(&h, start, digit, purple));
        assert!(candidate_has_color(&h, end, digit, purple));
        assert!(candidate_marked(&h, inner, bridge, false));
        assert!(!has_text(&h, sight));
        assert!(!candidate_marked(&h, target, digit, true));
        click(&mut h, "显示结论");
        assert!(has_text(&h, sight));
        assert!(candidate_marked(&h, target, digit, true));
        assert!(!candidate_marked(&h, end, digit, true));
        if puzzle == fixtures::XY_CHAIN {
            assert!(candidate_marked(&h, cell(8, 2), 1, true));
        }
        click(&mut h, "应用本步");
        assert_eq!(h.app.selected, target);
        click(&mut h, "技巧设置");
        click(&mut h, "缩短");
        click(&mut h, "完成");
        click(&mut h, "候选来源");
        click(&mut h, &format!("第 1 步删除了候选 {digit}"));
        assert!(has_text(&h, strong));
        assert!(has_text(
            &h,
            if puzzle == fixtures::X_CHAIN {
                "检查上限 9 段"
            } else {
                "检查上限 7 段"
            }
        ));
        assert!(candidate_has_color(&h, end, digit, purple));
        click(&mut h, "查看执行后");
        assert!(!candidate_has_color(&h, end, digit, purple));
        assert!(!candidate_marked(&h, target, digit, true));
        click(&mut h, "返回当前");
    }
}

#[test]
fn chain_limit_reports_search_scope_and_cancels_stale_previews() {
    let mut h = window(1120, 1000, 1.0);
    paste(&mut h, fixtures::LONG_XY_CHAIN);
    click(&mut h, "提示");
    assert!(has_text(&h, "链长上限为 9 段，未检查更长的链"));
    click(&mut h, "技巧设置");
    click(&mut h, "加长");
    assert!(h.get(Role::Button, "加长").node.is_disabled());
    click(&mut h, "完成");
    click(&mut h, "提示");
    click(&mut h, "展开证据");
    assert!(has_text(&h, "本链 11 段，检查上限 11 段"));
    assert!(has_text(&h, "11 强 · R9C9 只剩 4 和 9"));
    click(&mut h, "技巧设置");
    for _ in 0..4 {
        click(&mut h, "缩短");
    }
    assert!(h.get(Role::Button, "缩短").node.is_disabled());
    click(&mut h, "完成");
    assert!(matches!(h.app.view, View::Ready));
    assert!(h.app.session.history().is_empty());
    click(&mut h, "提示");
    assert!(has_text(&h, "XY-Chain 至少需要 7 段，本次已跳过"));
    assert!(has_text(&h, "简单着色、X-Chain。"));
    click(&mut h, "技巧设置");
    for kind in Techniques::default().enabled() {
        h.click(Role::Switch, kind.name());
    }
    click(&mut h, "完成");
    click(&mut h, "提示");
    assert!(has_text(&h, "尚未启用技巧"));
    assert!(!has_text(&h, "未检查更长的链"));
}

#[test]
fn enabled_techniques_fit_the_status_bar_at_compact_and_full_widths() {
    let mut h = window(1040, 800, 1.0);
    for width in [640, 959, 960, 1040, 1119, 1120, 1259, 1260, 1280] {
        h.resize(width, 800);
        let labels = h.all(Role::Label);
        let status = labels
            .iter()
            .find(|n| n.name().is_some_and(|s| s.starts_with("启用技巧")))
            .unwrap();
        let rect = status.rect();
        let progress = h.get(Role::Label, "步骤 0 / 0").rect();
        assert!(
            rect.x >= progress.x + progress.w
                && rect.x + rect.w <= width as f32
                && rect.h <= progress.h,
            "{width} {rect:?} {progress:?}"
        );
    }
}

#[test]
fn technique_switches_and_done_button_fit_the_smallest_window() {
    let mut h = window(440, 560, 1.0);
    h.scroll_at((220.0, 400.0), 0.0, 1400.0);
    h.settle();
    click(&mut h, "技巧设置");
    for kind in Techniques::default().enabled() {
        let (x, y) = h.get(Role::Switch, kind.name()).center();
        assert!(
            (0.0..440.0).contains(&x) && (0.0..560.0).contains(&y),
            "{kind:?} at {x}, {y}"
        );
        h.click(Role::Switch, kind.name());
    }
    click(&mut h, "完成");
    assert_eq!(h.app.session.techniques(), Techniques::NONE);
    assert!(h.find(Role::Switch, "隐性数对").is_none());
}

#[test]
fn several_eliminations_per_cell_are_grouped_into_one_step() {
    let mut h = window(1120, 900, 1.0);
    paste(&mut h, fixtures::NAKED_PAIR);
    click(&mut h, "技巧设置");
    h.click(Role::Switch, "显性数对");
    click(&mut h, "完成");
    preview(&mut h);
    for target in ["R8C7", "R8C9"] {
        assert!(has_text(&h, &format!("{target} 的候选 2、7")));
        assert!(has_text(
            &h,
            &format!("{target} 从 {{2、4、5、7}} 变为 {{4、5}}")
        ));
    }
    click(&mut h, "应用本步");
    assert_eq!(h.app.session.history().len(), 1);
    for c in [cell(7, 6), cell(7, 8)] {
        for d in [2, 7] {
            assert_eq!(
                h.app.current_board().excluded_by(c, Digit::new(d).unwrap()),
                Some(1)
            );
        }
    }
    click(&mut h, "撤销");
    assert_eq!(
        h.app.current_board(),
        &fixtures::NAKED_PAIR.parse::<Board>().unwrap()
    );
}
