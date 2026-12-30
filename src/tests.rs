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

fn first_deduction(h: &mut Harness<Rudoku>) {
    click(h, "下一步");
    assert_eq!(h.app.view, View::Step(0));
    click(h, "下一步");
    assert_eq!(h.app.view, View::Step(1));
}

fn cell(row: usize, col: usize) -> Cell {
    Cell::new(row, col).unwrap()
}

fn click_cell(h: &mut Harness<Rudoku>, target: Cell) {
    let rect = h.get(Role::Image, "数独棋盘").rect();
    let pitch = (rect.w - 44.0) / 9.0;
    h.click_at((
        rect.x + 22.0 + (target.col() as f32 + 0.5) * pitch,
        rect.y + 22.0 + (target.row() as f32 + 0.5) * pitch,
    ));
    assert_eq!(h.app.selected, target);
}

fn board_value(h: &Harness<Rudoku>) -> String {
    h.get(Role::Image, "数独棋盘")
        .node
        .value()
        .unwrap()
        .to_owned()
}

#[test]
fn hiding_candidates_keeps_only_the_marks_for_the_selected_step() {
    let mut h = window(1120, 800, 1.0);
    click(&mut h, "分析");
    let board = h.get(Role::Image, "数独棋盘").rect();
    let pitch = (board.w - 44.0) / 9.0;
    // Stay inside the grid, selection and changed-cell outlines.
    let ink = |h: &Harness<Rudoku>, cell: Cell| {
        let image = h.snapshot();
        let x = (board.x + 22.0 + cell.col() as f32 * pitch) as usize;
        let y = (board.y + 22.0 + cell.row() as f32 * pitch) as usize;
        let inner = 7..pitch as usize - 7;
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
    first_deduction(&mut h);
    assert!(ink(&h, cell(2, 0)) > 0);
    assert!(ink(&h, cell(2, 1)) > 0);
    assert!(ink(&h, TARGET) > 0);
    assert_eq!(ink(&h, cell(0, 3)), 0);
    click(&mut h, "查看执行后");
    assert_eq!(ink(&h, TARGET), 0);
    assert_eq!(ink(&h, cell(2, 0)), 0);
    click(&mut h, "下一步");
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
    assert_eq!(h.app.view, View::Initial);
    assert_eq!(h.app.current_board().step_count(), 0);
}

#[test]
fn keyboard_digits_edit_and_clear_the_selected_cell() {
    let mut h = window(1040, 800, 1.0);
    let original = h.app.current_board().clone();
    click(&mut h, "分析");
    click_cell(&mut h, TARGET);
    h.shortcut(Shortcut::new('3'));
    assert_eq!(h.app.current_board().value(TARGET).digit(), Digit::new(3));
    assert_pending(&h);
    h.shortcut(Shortcut::new('5'));
    assert_eq!(h.app.current_board().value(TARGET).digit(), Digit::new(5));
    h.shortcut(Shortcut::new('0'));
    assert_eq!(h.app.current_board(), &original);

    h.key(Key::Up);
    let above = cell(1, 6);
    assert_eq!(h.app.selected, above);
    for key in [Key::Backspace, Key::Delete] {
        h.type_text("9");
        assert_eq!(h.app.current_board().value(above).digit(), Digit::new(9));
        h.key(key);
        assert_eq!(h.app.current_board(), &original);
    }
}

#[test]
fn keyboard_and_screen_keypad_share_candidate_mode_and_focus() {
    let mut h = window(1040, 800, 1.0);
    click(&mut h, "分析");
    let original = h.app.current_board().clone();
    click_cell(&mut h, TARGET);
    click(&mut h, "填数模式");
    h.shortcut(Shortcut::new('5'));
    assert_eq!(board_value(&h), "R3C7，候选 3");
    h.shortcut(Shortcut::new('5'));
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
    click(&mut h, "1");
    h.shortcut(Shortcut::new('0'));
    assert_eq!(board_value(&h), "R3C7，未显示候选");
    assert_eq!(h.app.current_board(), &original);
    assert_eq!(h.app.session.history().len(), 33);
}

#[test]
fn keyboard_input_stays_with_the_focused_grid_or_text_box() {
    let mut h = window(1040, 800, 1.0);
    let original = h.app.current_board().clone();
    click_cell(&mut h, TARGET);
    h.type_text("12");
    h.shortcut(Shortcut::new('+'));
    h.click(Role::Switch, "显示候选");
    h.shortcut(Shortcut::new('3'));
    assert_eq!(h.app.current_board(), &original);

    click_cell(&mut h, TARGET);
    click(&mut h, "粘贴题目");
    h.shortcut(Shortcut::new('3'));
    assert_eq!(h.app.pasted, "3");
    click(&mut h, "关闭");
    click(&mut h, "新建");
    h.shortcut(Shortcut::new('7'));
    assert_eq!(h.app.draft.board().unwrap().filled_count(), 1);
    h.shortcut(Shortcut::new('0'));
    assert_eq!(h.app.draft.board().unwrap().filled_count(), 0);
    assert_eq!(h.app.current_board(), &original);
}

fn paste(h: &mut Harness<Rudoku>, text: &str) {
    click(h, "粘贴题目");
    // cpui-test models the text supplied by the host with a paste shortcut.
    h.ctx.input.text.push_str(text);
    h.shortcut(Shortcut::command('v'));
    click(h, "载入题目");
}

fn paste_and_analyze(h: &mut Harness<Rudoku>, text: &str) {
    paste(h, text);
    assert_pending(h);
    click(h, "分析");
}

fn assert_pending(h: &Harness<Rudoku>) {
    assert_eq!(h.app.outcome, Outcome::Pending);
    assert!(h.app.session.history().is_empty());
    assert!(h.all(Role::Link).is_empty());
    assert!(h.get(Role::Button, "上一步").node.is_disabled());
    assert!(h.get(Role::Button, "下一步").node.is_disabled());
    assert!(!h.get(Role::Button, "分析").node.is_disabled());
    assert!(has_text(h, "待分析"));
    assert!(!has_text(h, "找不到下一步"));
}

fn has_text(h: &Harness<Rudoku>, part: &str) -> bool {
    h.all(Role::Label)
        .iter()
        .any(|node| node.name().is_some_and(|s| s.contains(part)))
}

#[test]
fn keypad_fills_replaces_and_erases_only_the_selected_cell() {
    let mut h = window(1040, 800, 1.0);
    click(&mut h, "技巧设置");
    h.click(Role::Switch, "X-Chain");
    click(&mut h, "完成");
    let techniques = h.app.session.techniques();
    let original = h.app.current_board().clone();
    click(&mut h, "分析");
    click_cell(&mut h, TARGET);
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
    let delete = h.get(Role::Button, "删除");
    assert!(delete.node.is_disabled());
    h.click_at(delete.center());
    assert_eq!(h.app.session.history().len(), 33);

    let conflicting = h.get(Role::Button, "1");
    assert!(!conflicting.node.is_disabled());
    h.click_at(conflicting.center());
    assert!(matches!(
        h.app.outcome,
        Outcome::Conflict(rudoku::Contradiction::Duplicate { .. })
    ));
    assert_eq!(h.app.current_board().value(TARGET).digit(), Digit::new(1));
    click(&mut h, "删除");
    assert_pending(&h);
    click(&mut h, "3");
    assert_pending(&h);
    assert_eq!(h.app.selected, TARGET);
    assert_eq!(h.app.current_board().value(TARGET).digit(), Digit::new(3));
    assert!(
        !h.app
            .current_board()
            .candidates(cell(0, 6))
            .contains(Digit::new(3).unwrap())
    );
    assert_eq!(h.app.session.techniques(), techniques);

    click(&mut h, "分析");
    assert_eq!(h.app.current_board().filled_count(), 50);
    let same = h.get(Role::Button, "3");
    assert!(same.node.is_disabled());
    h.click_at(same.center());
    assert_eq!(h.app.outcome, Outcome::Complete);
    click(&mut h, "5");
    assert_pending(&h);
    assert_eq!(h.app.current_board().value(TARGET).digit(), Digit::new(5));
    click(&mut h, "删除");
    assert_pending(&h);
    assert_eq!(h.app.current_board(), &original);
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
}

fn candidate_visible(h: &Harness<Rudoku>, cell: Cell, digit: usize) -> bool {
    candidate_has_color(h, cell, digit, |_, g, _| g < 170)
}

fn candidate_is_red(h: &Harness<Rudoku>, cell: Cell, digit: usize) -> bool {
    candidate_has_color(h, cell, digit, |r, g, _| r.saturating_sub(g) > 80)
}

#[test]
fn keypad_removes_and_restores_visible_candidates_in_one_cell() {
    let mut h = window(1120, 900, 1.0);
    click_cell(&mut h, TARGET);
    let original = h.app.current_board().clone();
    click(&mut h, "填数模式");
    for digit in Digit::all() {
        assert!(!h.get(Role::Button, &digit.to_string()).node.is_disabled());
    }
    click(&mut h, "1");
    assert_eq!(board_value(&h), "R3C7，候选 1、3、5");
    assert!(candidate_is_red(&h, TARGET, 1));
    assert!(!candidate_is_red(&h, TARGET, 3));
    click(&mut h, "1");
    assert!(!candidate_visible(&h, TARGET, 1));
    assert!(candidate_visible(&h, TARGET, 5));
    click(&mut h, "5");
    assert!(!candidate_visible(&h, TARGET, 5));
    assert!(candidate_visible(&h, TARGET, 3));
    assert!(candidate_visible(&h, cell(0, 6), 5));
    assert_eq!(board_value(&h), "R3C7，候选 3");
    assert!(!h.get(Role::Button, "5").node.is_disabled());
    click(&mut h, "5");
    assert!(candidate_visible(&h, TARGET, 5));
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
    click(&mut h, "1");
    click(&mut h, "清空候选");
    assert_eq!(board_value(&h), "R3C7，未显示候选");
    assert!(!candidate_visible(&h, TARGET, 1));
    assert!(!candidate_visible(&h, TARGET, 3));
    assert!(!candidate_visible(&h, TARGET, 5));
    assert!(h.get(Role::Button, "清空候选").node.is_disabled());
    click(&mut h, "3");
    click(&mut h, "候选数模式");
    click_cell(&mut h, cell(0, 6));
    click_cell(&mut h, TARGET);
    assert!(candidate_visible(&h, TARGET, 3));
    assert!(!candidate_visible(&h, TARGET, 5));
    assert_eq!(h.app.current_board(), &original);
}

#[test]
fn keypad_accepts_conflicting_notes_even_when_no_digit_is_legal() {
    let mut h = window(1120, 900, 1.0);
    paste_and_analyze(&mut h, &format!("12345678.........9{}", ".".repeat(63)));
    let target = cell(0, 8);
    click_cell(&mut h, target);
    click(&mut h, "填数模式");
    assert_eq!(board_value(&h), "R1C9，无候选");
    click(&mut h, "9");
    assert_eq!(board_value(&h), "R1C9，候选 9");
    assert!(candidate_is_red(&h, target, 9));
    click(&mut h, "分析");
    assert!(candidate_is_red(&h, target, 9));
    assert!(has_text(&h, "R1C9 没有可用候选"));
    click(&mut h, "9");
    assert_eq!(board_value(&h), "R1C9，无候选");
    assert!(!candidate_visible(&h, target, 9));
}

#[test]
fn candidate_edits_survive_switching_auto_display_without_changing_other_digits() {
    let mut h = window(1120, 900, 1.0);
    click_cell(&mut h, TARGET);
    click(&mut h, "填数模式");
    click(&mut h, "5");
    h.click(Role::Switch, "显示候选");
    assert!(!candidate_visible(&h, TARGET, 3));
    assert!(!candidate_visible(&h, TARGET, 5));
    click(&mut h, "3");
    for _ in 0..2 {
        h.click(Role::Switch, "显示候选");
        assert!(candidate_visible(&h, TARGET, 3));
        assert!(!candidate_visible(&h, TARGET, 5));
    }
    h.click(Role::Switch, "显示候选");
    click(&mut h, "重新开始");
    click_cell(&mut h, TARGET);
    assert!(candidate_visible(&h, TARGET, 5));
    h.click(Role::Switch, "显示候选");
    assert!(!candidate_visible(&h, TARGET, 3));
}

#[test]
fn candidate_check_completes_manual_notes_with_auto_display_off() {
    let mut h = window(1120, 900, 1.0);
    click_cell(&mut h, TARGET);
    let original = h.app.current_board().clone();
    h.click(Role::Switch, "显示候选");
    click(&mut h, "填数模式");
    assert!(h.get(Role::Button, "清空候选").node.is_disabled());
    assert_eq!(board_value(&h), "R3C7，未显示候选");
    assert!(!candidate_visible(&h, TARGET, 5));
    click(&mut h, "5");
    click(&mut h, "3");
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
    assert!(candidate_visible(&h, TARGET, 3));
    click(&mut h, "3");
    assert_eq!(board_value(&h), "R3C7，候选 5");
    assert!(candidate_visible(&h, TARGET, 5));
    assert!(!candidate_visible(&h, TARGET, 3));
    click(&mut h, "5");
    assert!(!candidate_visible(&h, TARGET, 5));
    assert_eq!(board_value(&h), "R3C7，未显示候选");
    click(&mut h, "5");

    click(&mut h, "分析");
    assert_eq!(h.app.session.history().len(), 33);
    click(&mut h, "下一步");
    click_cell(&mut h, TARGET);
    assert_eq!(board_value(&h), "R3C7，候选 5");
    assert!(has_text(&h, "R3C7 补上候选 3。"));
    click(&mut h, "查看执行后");
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
    assert!(candidate_marked(&h, TARGET, 3, false));
    assert!(!candidate_marked(&h, TARGET, 5, false));
    assert!(!h.app.show_candidates);
    for c in Cell::all() {
        assert_eq!(
            h.app.board_content().candidates(c).visible,
            original.candidates(c)
        );
    }
    click(&mut h, "下一步");
    assert!(candidate_marked(&h, TARGET, 5, true));
    click(&mut h, "查看执行后");
    assert!(!candidate_visible(&h, TARGET, 5));
    assert!(!h.get(Role::Button, "5").node.is_disabled());
    click(&mut h, "5");
    assert!(candidate_is_red(&h, TARGET, 5));
    click(&mut h, "查看执行前");
    assert_eq!(board_value(&h), "R3C7，候选 5");
    click(&mut h, "清空候选");
    assert!(!candidate_visible(&h, TARGET, 5));
    assert_eq!(h.app.view, View::Step(1));
    assert_eq!(h.app.session.history().len(), 33);
    assert_eq!(h.app.current_board(), &original);
    h.key(Key::Escape);
    click_cell(&mut h, TARGET);
    assert_eq!(board_value(&h), "R3C7，候选 5");
}

#[test]
fn candidate_check_fixes_missing_and_extra_notes_without_changing_solver_history() {
    let mut h = window(1120, 900, 1.0);
    click(&mut h, "填数模式");
    click_cell(&mut h, cell(0, 6));
    click(&mut h, "3");
    click_cell(&mut h, TARGET);
    click(&mut h, "5");
    click(&mut h, "1");
    let board = h.app.current_board().clone();
    click(&mut h, "分析");
    assert_eq!(board_value(&h), "R3C7，候选 1、3");
    h.click(Role::Link, "1.  完善候选数");
    assert_eq!(h.app.selected, cell(0, 6));
    assert!(has_text(&h, "补上 2 个候选，删除 1 个多余候选"));
    assert!(has_text(&h, "R1C7 补上候选 3。"));
    assert!(has_text(&h, "R3C7 补上候选 5。R3C7 删除候选 1。"));
    assert!(candidate_is_red(&h, TARGET, 1));
    assert!(!candidate_visible(&h, TARGET, 5));
    click(&mut h, "查看执行后");
    assert_eq!(h.app.current_board(), &board);
    assert!(candidate_marked(&h, cell(0, 6), 3, false));
    assert!(candidate_marked(&h, TARGET, 5, false));
    assert!(!candidate_visible(&h, TARGET, 1));
    for c in Cell::all() {
        assert_eq!(
            h.app.board_content().candidates(c).visible,
            board.candidates(c)
        );
    }
    click(&mut h, "下一步");
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
    assert!(candidate_marked(&h, TARGET, 5, true));
    click(&mut h, "查看执行后");
    assert_eq!(board_value(&h), "R3C7，候选 3");
    assert_eq!(h.app.current_board().step_count(), 1);
    click(&mut h, "上一步");
    click_cell(&mut h, TARGET);
    assert_eq!(board_value(&h), "R3C7，候选 1、3");
    click(&mut h, "查看执行后");
    click(&mut h, "分析");
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
    click(&mut h, "下一步");
    assert!(has_text(&h, "候选数已完整，无需修改"));
}

#[test]
fn candidate_check_respects_previously_proven_eliminations_on_reanalysis() {
    let mut h = window(1040, 800, 1.0);
    click(&mut h, "分析");
    first_deduction(&mut h);
    click(&mut h, "查看执行后");
    click(&mut h, "填数模式");
    click(&mut h, "5");
    click(&mut h, "3");
    click(&mut h, "分析");
    click(&mut h, "下一步");
    assert_eq!(board_value(&h), "R3C7，候选 5");
    assert!(has_text(&h, "R3C7 补上候选 3。R3C7 删除候选 5。"));
    click(&mut h, "查看执行后");
    assert_eq!(board_value(&h), "R3C7，候选 3");
    click(&mut h, "下一步");
    assert!(has_text(&h, "分析前已删除 R3C7 的候选 5"));
    click(&mut h, "查看执行后");
    assert_eq!(board_value(&h), "R3C7，推导数字 3");
}

#[test]
fn keypad_candidates_are_local_to_empty_cells_and_reset_with_the_puzzle() {
    let mut h = window(1040, 800, 1.0);
    h.click(Role::Switch, "显示候选");
    click(&mut h, "填数模式");
    for digit in Digit::all() {
        assert!(h.get(Role::Button, &digit.to_string()).node.is_disabled());
    }
    assert!(h.get(Role::Button, "清空候选").node.is_disabled());

    let peer = cell(0, 6);
    click_cell(&mut h, peer);
    click(&mut h, "3");
    click(&mut h, "5");
    click_cell(&mut h, TARGET);
    click(&mut h, "3");
    click(&mut h, "候选数模式");
    assert_eq!(board_value(&h), "R3C7，候选 3");
    click(&mut h, "3");
    assert_eq!(board_value(&h), "R3C7，题面数字 3");
    assert!(candidate_is_red(&h, peer, 3));
    assert!(!candidate_is_red(&h, peer, 5));
    click(&mut h, "删除");
    assert!(!candidate_visible(&h, TARGET, 3));
    click_cell(&mut h, peer);
    assert!(candidate_visible(&h, peer, 5));
    assert!(candidate_visible(&h, peer, 3));
    assert!(!candidate_is_red(&h, peer, 3));

    click(&mut h, "填数模式");
    click(&mut h, "重新开始");
    click_cell(&mut h, peer);
    assert!(!candidate_visible(&h, peer, 5));
    click(&mut h, "填数模式");
    click(&mut h, "3");
    paste(&mut h, demo::PUZZLE);
    click_cell(&mut h, peer);
    assert!(!candidate_visible(&h, peer, 3));
    assert!(h.find(Role::Button, "填数模式").is_some());
}

#[test]
fn keypad_edits_the_visible_step_and_discards_stale_deductions() {
    let mut h = window(920, 725, 1.0);
    click(&mut h, "分析");
    // At this height the placement is below the first two visible rows.
    first_deduction(&mut h);
    click(&mut h, "下一步");
    click(&mut h, "查看执行后");
    let visible = h.app.current_board().clone();
    assert_eq!(visible.value(TARGET).digit(), Digit::new(3));
    let five = Digit::new(5).unwrap();
    assert_eq!(visible.excluded_by(TARGET, five), Some(1));
    click_cell(&mut h, cell(0, 0));
    click(&mut h, "删除");
    assert_pending(&h);
    assert_eq!(h.app.view, View::Initial);
    assert!(!h.app.after);
    let mut expected = visible.digits();
    expected[0] = None;
    assert_eq!(h.app.current_board().digits(), expected);
    assert_eq!(h.app.current_board().step_count(), 0);
    assert_eq!(h.app.current_board().excluded_by(TARGET, five), None);
    click(&mut h, "分析");
    assert_eq!(h.app.analysis_start().digits(), expected);
}

#[test]
fn keypad_erases_a_solved_digit_and_restart_restores_the_import() {
    let mut h = window(1040, 800, 1.25);
    paste_and_analyze(&mut h, fixtures::XY_WING);
    h.click(Role::Link, "结束盘面");
    click_cell(&mut h, cell(3, 3));
    assert_eq!(h.app.current_board().filled_count(), 81);
    click(&mut h, "删除");
    assert_pending(&h);
    assert_eq!(h.app.current_board().filled_count(), 80);
    click(&mut h, "分析");
    assert_eq!(h.app.session.history().len(), 1);
    assert_eq!(h.app.outcome, Outcome::Complete);
    click(&mut h, "重新开始");
    assert_pending(&h);
    assert_eq!(
        h.app.current_board(),
        &fixtures::XY_WING.parse::<Board>().unwrap()
    );
}

#[test]
fn keypad_is_reachable_below_the_list_in_the_smallest_window() {
    let mut h = window(440, 560, 1.0);
    click_cell(&mut h, TARGET);
    h.scroll_at((220.0, 400.0), 0.0, 1400.0);
    h.settle();
    click(&mut h, "分析");
    h.scroll_at((220.0, 280.0), 0.0, 1400.0);
    h.settle();
    let end = h.get(Role::Link, "结束盘面").rect();
    for name in [
        "1",
        "2",
        "3",
        "4",
        "5",
        "6",
        "7",
        "8",
        "9",
        "填数模式",
        "删除",
    ] {
        let key = h.get(Role::Button, name).rect();
        assert!(key.x >= 0.0 && key.x + key.w <= 440.0, "{name} {key:?}");
        assert!(
            key.y >= end.y + end.h && key.y + key.h <= 560.0 - FOOTER,
            "{name} {key:?}"
        );
    }
    click(&mut h, "填数模式");
    click(&mut h, "3");
    click(&mut h, "清空候选");
    click(&mut h, "候选数模式");
    assert_eq!(h.app.session.history().len(), 33);
    click(&mut h, "3");
    assert_pending(&h);
    assert_eq!(h.app.current_board().value(TARGET).digit(), Digit::new(3));
    click(&mut h, "删除");
    assert_eq!(h.app.current_board().value(TARGET).digit(), None);
}

#[test]
fn demo_lists_verified_steps_only_after_analysis() {
    let mut h = window(1040, 800, 1.0);
    assert!(h.find(Role::Heading, "推理列表").is_some());
    assert_pending(&h);
    assert_eq!(
        h.app.session.board(),
        &demo::PUZZLE.parse::<Board>().unwrap()
    );
    click(&mut h, "分析");
    assert!(h.find(Role::Heading, "推理历史").is_none());
    assert!(h.find(Role::Heading, "逐步提示").is_none());
    for old in ["提示", "展开证据", "显示结论", "应用本步"] {
        assert!(h.find(Role::Button, old).is_none());
    }
    assert_eq!(h.app.view, View::Initial);
    assert_eq!(
        h.app.current_board(),
        &demo::PUZZLE.parse::<Board>().unwrap()
    );
    assert_eq!(h.app.outcome, Outcome::Complete);
    assert_eq!(h.app.session.board().filled_count(), 81);
    let records = h.app.session.history();
    assert_eq!(records.len(), 33);
    assert!(has_text(&h, "共 34 步"));
    let links = h.all(Role::Link);
    assert_eq!(links.len(), records.len() + 3);
    assert_eq!(links[0].name(), Some("初始盘面"));
    assert_eq!(links[1].name(), Some("1.  完善候选数"));
    for (i, record) in records.iter().enumerate() {
        let label = format!("{}.  {}", i + 2, record.step.action());
        assert_eq!(links[i + 2].name(), Some(label.as_str()));
        record
            .step
            .verify(h.app.session.snapshot(i).unwrap())
            .unwrap();
        assert_eq!(h.app.session.snapshot(i + 1), Some(&record.after));
    }
    assert_eq!(links.last().unwrap().name(), Some("结束盘面"));
}

#[test]
fn navigation_and_comparison_preserve_the_complete_line() {
    let mut h = window(1040, 800, 1.0);
    click(&mut h, "分析");
    let initial = h.app.current_board().clone();
    let history = h.app.session.history().to_vec();
    assert!(h.get(Role::Button, "上一步").node.is_disabled());
    click(&mut h, "下一步");
    assert!(has_text(&h, "候选数已完整，无需修改"));
    assert!(has_text(&h, "步骤 1 / 34"));
    click(&mut h, "查看执行后");
    assert_eq!(h.app.current_board(), &initial);
    click(&mut h, "下一步");
    assert_eq!(h.app.current_board(), &initial);
    assert!(has_text(&h, "R3C1、R3C2"));
    assert!(has_text(&h, "R2C4 已有 5"));
    assert!(has_text(&h, "删除 R3C7 的候选 5"));
    assert!(has_text(&h, "从 {3、5} 变为 {3}"));
    h.click(Role::Switch, "显示候选");
    h.resize(946, 725);
    h.frame();
    click(&mut h, "查看执行后");
    let middle = h.app.current_board().clone();
    assert_eq!(middle.filled_count(), initial.filled_count());
    assert_eq!(board_value(&h), "R3C7，候选 3");
    assert_eq!(middle.excluded_by(TARGET, Digit::new(5).unwrap()), Some(1));
    click(&mut h, "下一步");
    assert_eq!(h.app.current_board(), &middle);
    assert!(has_text(&h, "第 2 步已删除 R3C7 的候选 5"));
    assert!(has_text(&h, "R1C7、R2C7、R3C1 同步删除候选 3，共 3 处"));
    click(&mut h, "查看执行后");
    assert_eq!(board_value(&h), "R3C7，推导数字 3");
    click(&mut h, "上一步");
    assert_eq!(h.app.view, View::Step(1));
    click(&mut h, "上一步");
    assert_eq!(h.app.view, View::Step(0));
    assert_eq!(h.app.current_board(), &initial);
    click(&mut h, "上一步");
    assert_eq!(h.app.view, View::Initial);
    assert_eq!(h.app.session.history(), history);
}

#[test]
fn reanalysis_starts_at_the_displayed_snapshot_and_renumbers_sources() {
    let mut h = window(1040, 800, 1.0);
    click(&mut h, "分析");
    let history = h.app.session.history().to_vec();
    h.click(Role::Link, "3.  在 R3C7 填入 3");
    // Before the placement, the previous elimination must still hold.
    click(&mut h, "分析");
    assert_eq!(h.app.view, View::Initial);
    assert_eq!(h.app.current_board(), &history[0].after);
    assert_eq!(h.app.session.history(), &history[1..]);
    assert_eq!(board_value(&h), "R3C7，候选 3");
    assert!(has_text(&h, "共 33 步"));
    click(&mut h, "候选来源");
    assert!(has_text(&h, "分析前已删除候选 5"));
    click(&mut h, "关闭");
    h.click(Role::Link, "2.  在 R3C7 填入 3");
    assert!(has_text(&h, "分析前已删除 R3C7 的候选 5"));
    click(&mut h, "查看执行后");
    click(&mut h, "候选来源");
    click(&mut h, "第 2 步填入了 3");
    assert_eq!(h.app.view, View::Step(1));

    click(&mut h, "查看执行后");
    click(&mut h, "分析");
    assert!(!h.app.after);
    assert_eq!(h.app.current_board(), &history[1].after);
    assert_eq!(h.app.session.history(), &history[2..]);
    click(&mut h, "候选来源");
    assert!(has_text(&h, "分析前已填入 3"));
    click(&mut h, "关闭");
    click(&mut h, "下一步");
    h.key(Key::Escape);
    assert_eq!(h.app.current_board(), &history[1].after);

    h.click(Role::Link, "结束盘面");
    click(&mut h, "分析");
    assert_eq!(h.app.outcome, Outcome::Complete);
    assert_eq!(h.app.current_board(), &history.last().unwrap().after);
    assert!(h.app.session.history().is_empty());
    assert!(has_text(&h, "共 0 步"));
    click(&mut h, "重新开始");
    assert_pending(&h);
    assert_eq!(
        h.app.current_board(),
        &demo::PUZZLE.parse::<Board>().unwrap()
    );
}

#[test]
fn changing_techniques_keeps_the_visible_eliminations_for_the_next_analysis() {
    let mut h = window(1040, 800, 1.0);
    click(&mut h, "分析");
    first_deduction(&mut h);
    click(&mut h, "查看执行后");
    let visible = h.app.current_board().clone();
    click(&mut h, "技巧设置");
    h.click(Role::Switch, "宫内锁定");
    click(&mut h, "完成");
    assert_pending(&h);
    assert_eq!(h.app.current_board(), &visible);
    click(&mut h, "分析");
    assert_eq!(h.app.analysis_start(), &visible);
    h.click(Role::Link, "2.  在 R3C7 填入 3");
    assert_eq!(h.app.current_board(), &visible);
}

#[test]
fn candidate_sources_jump_to_the_step_behind_a_deletion_or_placement() {
    let mut h = window(1040, 800, 1.0);
    click(&mut h, "分析");
    let history = h.app.session.history().to_vec();
    h.click(Role::Link, "2.  删除 R3C7 的候选 5");
    click(&mut h, "查看执行后");
    click(&mut h, "候选来源");
    click(&mut h, "第 2 步删除了候选 5");
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
    assert!(has_text(&h, "R2C4 已有 5"));
    h.click(Role::Link, "3.  在 R3C7 填入 3");
    assert_eq!(board_value(&h), "R3C7，候选 3");
    assert!(has_text(&h, "共 3 处"));
    click(&mut h, "查看执行后");
    assert_eq!(board_value(&h), "R3C7，推导数字 3");
    click(&mut h, "查看执行前");
    h.click(Role::Switch, "显示候选");
    h.resize(920, 760);
    h.frame();
    assert_eq!(h.app.current_board(), &history[0].after);
    h.click(Role::Link, "结束盘面");
    assert_eq!(h.app.current_board(), &history.last().unwrap().after);
    click(&mut h, "候选来源");
    click(&mut h, "第 3 步填入了 3");
    assert_eq!(h.app.view, View::Step(2));
    assert_eq!(h.app.current_board(), &history[0].after);
    assert_eq!(h.app.session.history(), history);
    h.key(Key::Escape);
    assert_eq!(h.app.view, View::Initial);
}

#[test]
fn invalid_paste_preserves_progress_and_valid_import_starts_a_new_puzzle() {
    let mut h = window(1040, 800, 1.0);
    click(&mut h, "分析");
    first_deduction(&mut h);
    click(&mut h, "查看执行后");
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
        assert_eq!(h.app.view, View::Step(1));
        assert!(h.app.after);
    }
    let puzzle = format!("{}\n{}", "123......", ".........\n".repeat(8));
    paste(&mut h, &puzzle);
    assert_eq!(h.app.current_board(), &puzzle.parse::<Board>().unwrap());
    assert_eq!(board_value(&h), "R1C1，题面数字 1");
    assert!(h.app.session.history().is_empty());
    assert_eq!(h.app.view, View::Initial);
    assert_pending(&h);
    click(&mut h, "分析");
    assert_eq!(h.app.outcome, Outcome::Stuck);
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
    assert_pending(&h);
    assert_eq!(h.app.current_board().filled_count(), 2);
    assert_eq!(board_value(&h), "R1C1，题面数字 9");
}

#[test]
fn technique_changes_wait_for_analysis_and_restart_preserves_the_list_from_givens() {
    let mut h = window(1040, 800, 1.0);
    click(&mut h, "分析");
    click(&mut h, "下一步");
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
    assert_eq!(h.app.view, View::Initial);
    assert_pending(&h);
    click(&mut h, "分析");
    assert_eq!(h.app.outcome, Outcome::Stuck);
    assert!(h.app.session.history().is_empty());
    assert!(has_text(&h, "已检查的技巧为唯一候选"));
    click(&mut h, "技巧设置");
    h.click(Role::Switch, "宫内锁定");
    click(&mut h, "完成");
    assert_pending(&h);
    click(&mut h, "分析");
    let history = h.app.session.history().to_vec();
    assert!(history.len() >= 2);
    first_deduction(&mut h);
    click(&mut h, "下一步");
    assert_eq!(h.app.current_board(), &history[0].after);
    click(&mut h, "重新开始");
    assert_eq!(h.app.view, View::Initial);
    assert_eq!(h.app.session.history(), history);
    assert_eq!(
        h.app.current_board(),
        &demo::PUZZLE.parse::<Board>().unwrap()
    );
}

#[test]
fn complete_contradictory_and_empty_puzzles_have_distinct_stops() {
    let mut h = window(1040, 800, 1.0);
    paste_and_analyze(&mut h, &".".repeat(81));
    assert!(has_text(&h, "共 1 步"));
    assert!(has_text(&h, "目前启用的技巧找不到下一步"));
    click(&mut h, "下一步");
    assert_eq!(h.app.view, View::Step(0));
    click(&mut h, "下一步");
    assert_eq!(h.app.view, View::End);
    assert!(h.get(Role::Button, "下一步").node.is_disabled());
    paste_and_analyze(&mut h, &format!("12345678.........9{}", ".".repeat(63)));
    assert!(has_text(&h, "R1C9 没有可用候选"));
    assert!(h.find(Role::Button, "提示").is_none());
    paste_and_analyze(&mut h, &format!("123456.........7..{}", ".".repeat(63)));
    assert!(has_text(&h, "第 1 行缺少数字 7，且没有可放位置"));
    paste_and_analyze(
        &mut h,
        "53467891267219534819834256785976142342685379171392485696153728428741963534528617.",
    );
    assert_eq!(h.app.outcome, Outcome::Complete);
    h.click(Role::Link, "结束盘面");
    assert_eq!(h.app.current_board().filled_count(), 81);
    assert!(has_text(&h, "最后一格 1 步"));
    assert!(h.find(Role::Button, "提示").is_none());
    click(&mut h, "重新开始");
    assert_eq!(h.app.current_board().filled_count(), 80);
    assert_eq!(h.app.view, View::Initial);
    paste_and_analyze(
        &mut h,
        "534678912672195348198342567859761423426853791713924856961537284287419635345286179",
    );
    assert_eq!(h.app.outcome, Outcome::Complete);
    assert!(has_text(&h, "共 0 步"));
    assert!(h.get(Role::Button, "下一步").node.is_disabled());
}

#[test]
fn rejected_placement_keeps_the_last_trusted_board() {
    let mut h = window(1040, 800, 1.0);
    // The two leading cells both have only 1 left. Placing it in R1C1
    // would remove the last candidate of R1C2.
    paste_and_analyze(&mut h, &format!("..345678.29{}", ".".repeat(70)));
    let initial = h.app.current_board().clone();
    assert!(matches!(h.app.outcome, Outcome::Failed(_)));
    assert!(has_text(&h, "步骤校验失败，R1C2 没有可用候选"));
    assert!(h.find(Role::Button, "应用本步").is_none());
    assert_eq!(h.app.current_board(), &initial);
    assert!(h.app.session.history().is_empty());
}

#[test]
fn candidate_check_is_usable_when_no_deduction_fits_in_a_small_window() {
    let mut h = window(1040, 800, 1.0);
    h.click(Role::Switch, "显示候选");
    paste_and_analyze(&mut h, &".".repeat(81));
    h.resize(440, 560);
    h.scroll_at((220.0, 400.0), 0.0, 1400.0);
    h.settle();
    for name in ["填数模式", "删除"] {
        let button = h.get(Role::Button, name).rect();
        assert!(button.y + button.h <= 560.0 - FOOTER, "{button:?}");
    }
    h.click(Role::Link, "1.  完善候选数");
    assert!(has_text(&h, "补上 729 个候选"));
    click(&mut h, "查看执行后");
    assert_eq!(
        h.app.board_content().candidates(cell(8, 8)).visible.len(),
        9
    );
    h.click(Role::Link, "结束盘面");
    assert_eq!(h.app.outcome, Outcome::Stuck);
}

#[test]
fn narrow_layout_scrolls_to_the_list_and_comparison() {
    let mut h = window(440, 560, 1.0);
    let board = h.get(Role::Image, "数独棋盘").rect();
    assert!(board.x > 0.0 && board.x + board.w <= 440.0);
    h.scroll_at((220.0, 400.0), 0.0, 1400.0);
    h.settle();
    click(&mut h, "分析");
    h.scroll_at((220.0, 280.0), 0.0, 1400.0);
    h.settle();
    h.click(Role::Link, "1.  完善候选数");
    for label in ["查看执行后", "查看执行前"] {
        let (_, y) = h.get(Role::Button, label).center();
        assert!((HEADER..560.0 - FOOTER).contains(&y), "{y}");
        click(&mut h, label);
    }
    h.click(Role::Link, "结束盘面");
    assert_eq!(h.app.current_board().filled_count(), 81);
    h.click(Role::Link, "初始盘面");
    assert_eq!(h.app.current_board().step_count(), 0);
}

#[test]
fn scrolling_to_the_last_step_and_back_keeps_both_endpoints_reachable() {
    let mut h = window(960, 725, 1.0);
    click(&mut h, "分析");
    let last = h.app.session.history().last().unwrap();
    let name = format!("34.  {}", last.step.action());
    let first = "1.  完善候选数";
    let pos = h.get(Role::Link, first).center();
    h.scroll_at(pos, 0.0, 1800.0);
    h.settle();
    h.click(Role::Link, &name);
    assert_eq!(h.app.current_board().step_count(), 32);
    click(&mut h, "查看执行后");
    assert_eq!(h.app.current_board().filled_count(), 81);
    click(&mut h, "下一步");
    assert_eq!(h.app.view, View::End);
    assert!(h.get(Role::Button, "下一步").node.is_disabled());
    click(&mut h, "上一步");
    assert_eq!(h.app.view, View::Step(33));
    h.click(Role::Link, "初始盘面");
    h.click(Role::Link, first);
    assert_eq!(h.app.view, View::Step(0));
}

#[test]
fn next_step_keeps_each_row_in_view_until_the_end() {
    let mut h = window(960, 725, 1.0);
    click(&mut h, "分析");
    let steps = h.app.session.history().to_vec();
    click(&mut h, "下一步");
    assert_eq!(h.app.view, View::Step(0));
    for (index, record) in steps.iter().enumerate() {
        click(&mut h, "下一步");
        assert_eq!(h.app.view, View::Step(index + 1));
        assert_eq!(
            h.app.current_board(),
            h.app.session.snapshot(index).unwrap()
        );
        let row = h
            .get(
                Role::Link,
                &format!("{}.  {}", index + 2, record.step.action()),
            )
            .rect();
        let start = h.get(Role::Link, "初始盘面").rect();
        let end = h.get(Role::Link, "结束盘面").rect();
        assert!(
            row.y >= start.y + start.h && row.y + row.h <= end.y,
            "{index}: {row:?}"
        );
        click(&mut h, "查看执行后");
        assert_eq!(h.app.current_board(), &record.after);
    }
    click(&mut h, "下一步");
    assert_eq!(h.app.view, View::End);
    assert_eq!(h.app.current_board().status(), rudoku::Status::Complete);
    assert_eq!(steps, h.app.session.history());
}

#[test]
fn long_chain_explanation_scrolls_to_the_effects_independently() {
    let mut h = window(960, 725, 1.0);
    paste_and_analyze(&mut h, fixtures::XY_CHAIN);
    first_deduction(&mut h);
    let effect = |h: &Harness<Rudoku>| {
        h.all(Role::Label)
            .into_iter()
            .find(|node| node.name().is_some_and(|s| s.contains("本步不填数")))
            .unwrap()
            .rect()
    };
    let toggle = h.get(Role::Button, "查看执行后").rect();
    let first = h.get(Role::Link, "初始盘面").rect();
    let before = effect(&h);
    h.scroll_at((toggle.x, toggle.y + toggle.h + 40.0), 0.0, 1800.0);
    h.settle();
    let after = effect(&h);
    assert!(after.y < before.y && after.y + after.h < 725.0 - FOOTER);
    assert_eq!(first, h.get(Role::Link, "初始盘面").rect());
    assert_eq!(h.app.view, View::Step(1));
}

#[test]
fn enabled_techniques_control_stops_and_completion_counts() {
    let mut h = window(1040, 800, 1.0);
    let all = "最后一格、唯一候选、唯一位置、宫内锁定、行列指向宫、显性数对、隐性数对、显性三数组、隐性三数组、X-Wing、XY-Wing、简单着色、X-Chain、XY-Chain";
    paste_and_analyze(&mut h, &".".repeat(81));
    assert!(has_text(&h, &format!("已检查的技巧为{all}")));
    click(&mut h, "技巧设置");
    for name in all.split('、') {
        h.click(Role::Switch, name);
    }
    click(&mut h, "完成");
    click(&mut h, "分析");
    assert!(has_text(&h, "尚未启用技巧"));
    click(&mut h, "技巧设置");
    h.click(Role::Switch, "唯一位置");
    click(&mut h, "完成");
    click(&mut h, "分析");
    assert!(has_text(&h, "已检查的技巧为唯一位置。"));
    paste_and_analyze(
        &mut h,
        "53467891267219534819834256785976142342685379171392485696153728428741963534528617.",
    );
    assert!(has_text(&h, "唯一位置 1 步"));
    assert!(!has_text(&h, "最后一格 1 步"));
}

#[test]
fn hidden_single_uses_a_unit_even_when_the_target_has_all_nine_candidates() {
    let mut h = window(1040, 800, 1.0);
    paste_and_analyze(
        &mut h,
        "000000000000700000000000700070000000000000000000000000007000000000000000000000000",
    );
    first_deduction(&mut h);
    assert!(has_text(&h, "只有 R1C1 能放"));
    assert!(has_text(&h, "R2C4 已有 7"));
    assert_eq!(h.app.current_board().candidates(cell(0, 0)).len(), 9);
    assert!(has_text(&h, "在 R1C1 填入 7"));
    click(&mut h, "查看执行后");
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
        paste_and_analyze(&mut h, puzzle);
        let action = h.app.session.history()[0].step.action();
        h.click(Role::Link, &format!("2.  {action}"));
        assert_eq!(board_value(&h), before);
        assert!(has_text(&h, name));
        assert!(has_text(&h, evidence));
        assert!(has_text(&h, effect));
        click(&mut h, "查看执行后");
        assert_eq!(board_value(&h), after);
        click(&mut h, "查看执行前");
        assert_eq!(board_value(&h), before);
    }
}

fn candidate_marked(h: &Harness<Rudoku>, c: Cell, digit: usize, deletion: bool) -> bool {
    if deletion {
        candidate_is_red(h, c, digit)
    } else {
        candidate_has_color(h, c, digit, |r, g, b| g.saturating_sub(r) > 60 && g > b)
    }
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
    // Sample the glyph, excluding selection borders.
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
fn subsets_mark_only_present_witnesses_and_strike_the_targets_with_notes_hidden() {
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
        paste_and_analyze(&mut h, puzzle);
        assert!(!candidate_marked(&h, witness, digits[0], false));
        first_deduction(&mut h);
        for digit in digits {
            assert!(candidate_marked(&h, witness, digit, false));
        }
        assert!(!candidate_marked(&h, witness, absent, false));
        assert!(candidate_marked(&h, target, removed, true));
        click(&mut h, "查看执行后");
        for digit in digits {
            assert!(!candidate_marked(&h, witness, digit, false));
        }
        assert!(!candidate_marked(&h, target, removed, true));
    }
}

#[test]
fn x_wing_marks_four_corners_and_both_targets_with_notes_hidden() {
    let mut h = window(1120, 900, 1.0);
    h.click(Role::Switch, "显示候选");
    for (puzzle, digit, reason, corners, targets) in [
        (
            fixtures::X_WING_ROWS,
            6,
            "两个 6 不能同列",
            [cell(2, 2), cell(2, 7), cell(4, 2), cell(4, 7)],
            [cell(1, 2), cell(3, 7)],
        ),
        (
            fixtures::X_WING_COLUMNS,
            1,
            "两个 1 不能同行",
            [cell(1, 3), cell(1, 8), cell(4, 3), cell(4, 8)],
            [cell(1, 7), cell(4, 1)],
        ),
    ] {
        paste_and_analyze(&mut h, puzzle);
        assert!(!has_text(&h, reason));
        for corner in corners {
            assert!(!candidate_marked(&h, corner, digit, false));
        }
        first_deduction(&mut h);
        assert!(has_text(&h, reason));
        for corner in corners {
            assert!(candidate_marked(&h, corner, digit, false));
            assert!(!candidate_marked(&h, corner, digit, true));
        }
        for target in targets {
            assert!(candidate_marked(&h, target, digit, true));
        }
        click(&mut h, "查看执行后");
        click(&mut h, "候选来源");
        click(&mut h, &format!("第 2 步删除了候选 {digit}"));
        assert!(candidate_marked(&h, targets[1], digit, true));
        click(&mut h, "查看执行后");
        assert!(!candidate_marked(&h, targets[1], digit, true));
        click(&mut h, "下一步");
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
    click(&mut h, "分析");
    assert_eq!(h.app.session.history().len(), 1);
    assert_eq!(
        h.app.session.history()[0].step.kind(),
        rudoku::Technique::HiddenPair
    );
    assert_eq!(h.app.outcome, Outcome::Stuck);
    assert!(!has_text(&h, "X-Wing"));
    click(&mut h, "技巧设置");
    h.click(Role::Switch, "X-Wing");
    click(&mut h, "完成");
    click(&mut h, "分析");
    first_deduction(&mut h);
    for action in [
        "删除 R3C9、R7C4 的候选 2",
        "删除 R6C2、R6C7、R6C9、R7C5、R7C7 的候选 5",
    ] {
        click(&mut h, "下一步");
        assert!(has_text(&h, action));
    }
    h.click(Role::Link, "结束盘面");
    assert_eq!(h.app.outcome, Outcome::Complete);
    assert_eq!(h.app.current_board().filled_count(), 81);
    assert!(has_text(&h, "X-Wing 2 步"));
    assert_eq!(h.app.session.history().len(), 39);
}

#[test]
fn xy_wing_shows_both_sight_lines_and_strikes() {
    let mut h = window(1120, 900, 1.0);
    paste_and_analyze(&mut h, fixtures::XY_WING);
    h.click(Role::Switch, "显示候选");
    let pivot = cell(3, 3);
    assert!(!candidate_marked(&h, pivot, 7, false));
    first_deduction(&mut h);
    assert!(has_text(&h, "两翼至少有一格是 5"));
    let sight = "R7C5 与 R7C4 同在第 7 行，与 R5C5 同在第 5 列";
    for (witness, digits) in [(pivot, [7, 8]), (cell(6, 3), [5, 7]), (cell(4, 4), [5, 8])] {
        for d in digits {
            assert!(candidate_marked(&h, witness, d, false));
        }
    }
    assert!(has_text(&h, sight));
    for target in [cell(4, 3), cell(6, 4)] {
        assert!(candidate_marked(&h, target, 5, true));
    }
    h.click(Role::Link, "初始盘面");
    assert_eq!(h.app.current_board().step_count(), 0);
    assert!(!candidate_marked(&h, pivot, 7, false));
}

#[test]
fn coloring_marks_both_groups_for_wrap_and_trap() {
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
        paste_and_analyze(&mut h, puzzle);
        assert!(!has_text(&h, reason));
        assert!(!candidate_has_color(&h, square, digit, purple));
        first_deduction(&mut h);
        assert!(has_text(&h, reason));
        assert!(candidate_marked(&h, circle, digit, false));
        assert!(candidate_has_color(&h, square, digit, purple));
        assert!(candidate_marked(&h, target, digit, true));
        assert!(!candidate_marked(&h, circle, digit, true));
        if puzzle == fixtures::COLOR_TRAP {
            assert!(has_text(
                &h,
                "R5C4 与 R7C4 同在第 4 列，与 R4C5 同在第 5 宫"
            ));
        }
        click(&mut h, "查看执行后");
        click(&mut h, "候选来源");
        click(&mut h, &format!("第 2 步删除了候选 {digit}"));
        assert!(has_text(&h, reason));
        assert!(candidate_marked(&h, target, digit, true));
        click(&mut h, "查看执行后");
        assert!(!candidate_marked(&h, target, digit, true));
        assert!(!candidate_has_color(&h, square, digit, purple));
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
    click(&mut h, "分析");
    assert_eq!(h.app.outcome, Outcome::Stuck);
    click(&mut h, "技巧设置");
    h.click(Role::Switch, "简单着色");
    click(&mut h, "完成");
    click(&mut h, "分析");
    first_deduction(&mut h);
    click(&mut h, "下一步");
    assert!(has_text(&h, "第 2 步已删除 R9C5 的候选 5"));
    assert!(has_text(&h, "删除 R7C2、R9C4 的候选 5"));
    h.click(Role::Link, "结束盘面");
    assert_eq!(h.app.outcome, Outcome::Complete);
    assert_eq!(h.app.session.history().len(), 19);
    assert!(has_text(&h, "XY-Wing 1 步、简单着色 1 步"));
}

#[test]
fn chain_step_links_both_endpoints_and_strikes_only_common_targets() {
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
        paste_and_analyze(&mut h, puzzle);
        assert!(!has_text(&h, strong));
        assert!(!candidate_has_color(&h, start, digit, purple));
        first_deduction(&mut h);
        assert!(has_text(&h, strong) && has_text(&h, weak));
        assert!(has_text(&h, "方框端点"));
        assert!(candidate_has_color(&h, start, digit, purple));
        assert!(candidate_has_color(&h, end, digit, purple));
        assert!(candidate_marked(&h, inner, bridge, false));
        assert!(has_text(&h, sight));
        assert!(candidate_marked(&h, target, digit, true));
        assert!(!candidate_marked(&h, end, digit, true));
        if puzzle == fixtures::XY_CHAIN {
            assert!(candidate_marked(&h, cell(8, 2), 1, true));
        }
        click(&mut h, "查看执行后");
        assert_eq!(h.app.selected, target);
        click(&mut h, "候选来源");
        click(&mut h, &format!("第 2 步删除了候选 {digit}"));
        assert!(has_text(&h, strong));
        assert!(has_text(&h, "检查上限 9 段"));
        assert!(candidate_has_color(&h, end, digit, purple));
        click(&mut h, "查看执行后");
        assert!(!candidate_has_color(&h, end, digit, purple));
        assert!(!candidate_marked(&h, target, digit, true));
    }
}

#[test]
fn chain_limit_reports_scope_and_replaces_the_full_line() {
    let mut h = window(1120, 1000, 1.0);
    paste_and_analyze(&mut h, fixtures::LONG_XY_CHAIN);
    assert!(has_text(&h, "链长上限为 9 段，未检查更长的链"));
    click(&mut h, "技巧设置");
    click(&mut h, "加长");
    assert!(h.get(Role::Button, "加长").node.is_disabled());
    click(&mut h, "完成");
    click(&mut h, "分析");
    first_deduction(&mut h);
    assert_eq!(h.app.session.history().len(), 1);
    assert_eq!(h.app.outcome, Outcome::Stuck);
    assert!(has_text(&h, "本链 11 段，检查上限 11 段"));
    assert!(has_text(&h, "11 强 · R9C9 只剩 4 和 9"));
    click(&mut h, "技巧设置");
    for _ in 0..4 {
        click(&mut h, "缩短");
    }
    assert!(h.get(Role::Button, "缩短").node.is_disabled());
    click(&mut h, "完成");
    assert_pending(&h);
    click(&mut h, "分析");
    assert_eq!(h.app.view, View::Initial);
    assert!(h.app.session.history().is_empty());
    assert!(has_text(&h, "XY-Chain 至少需要 7 段，本次已跳过"));
    assert!(has_text(&h, "简单着色、X-Chain。"));
    click(&mut h, "技巧设置");
    for kind in Techniques::default().enabled() {
        h.click(Role::Switch, kind.name());
    }
    click(&mut h, "完成");
    click(&mut h, "分析");
    assert!(has_text(&h, "尚未启用技巧"));
    assert!(!has_text(&h, "未检查更长的链"));
}

#[test]
fn enabled_techniques_fit_the_status_bar_at_compact_and_full_widths() {
    let mut h = window(1040, 800, 1.0);
    click(&mut h, "分析");
    for width in [640, 959, 960, 1040, 1119, 1120, 1259, 1260, 1280] {
        h.resize(width, 800);
        let labels = h.all(Role::Label);
        let status = labels
            .iter()
            .find(|n| n.name().is_some_and(|s| s.starts_with("启用技巧")))
            .unwrap();
        let rect = status.rect();
        let progress = h.get(Role::Label, "步骤 0 / 34").rect();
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
    assert_pending(&h);
    assert!(h.find(Role::Switch, "隐性数对").is_none());
}

#[test]
fn several_eliminations_per_cell_are_grouped_into_one_step() {
    let mut h = window(1120, 900, 1.0);
    paste(&mut h, fixtures::NAKED_PAIR);
    click(&mut h, "技巧设置");
    h.click(Role::Switch, "显性数对");
    click(&mut h, "完成");
    click(&mut h, "分析");
    first_deduction(&mut h);
    for target in ["R8C7", "R8C9"] {
        assert!(has_text(&h, &format!("{target} 的候选 2、7")));
        assert!(has_text(
            &h,
            &format!("{target} 从 {{2、4、5、7}} 变为 {{4、5}}")
        ));
    }
    click(&mut h, "查看执行后");
    assert_eq!(h.app.current_board().step_count(), 1);
    for c in [cell(7, 6), cell(7, 8)] {
        for d in [2, 7] {
            assert_eq!(
                h.app.current_board().excluded_by(c, Digit::new(d).unwrap()),
                Some(1)
            );
        }
    }
    click(&mut h, "上一步");
    assert_eq!(
        h.app.current_board(),
        &fixtures::NAKED_PAIR.parse::<Board>().unwrap()
    );
}
