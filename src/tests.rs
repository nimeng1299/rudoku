use super::*;
use cpui::Key;
use cpui_test::{Harness, Role, Setup};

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
fn candidate_switch_hides_all_pencil_marks() {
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
    assert_eq!(h.app.current, 0);
}

#[test]
fn step_controls_move_between_fixed_frames() {
    let mut h = window(1040, 800, 1.0);
    assert!(h.get(Role::Button, "上一步").node.is_disabled());
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
    click(&mut h, "下一步");
    assert_eq!(board_value(&h), "R3C7，候选 3");
    click(&mut h, "下一步");
    assert_eq!(board_value(&h), "R3C7，推导数字 3");
    assert!(h.get(Role::Button, "下一步").node.is_disabled());
    click(&mut h, "上一步");
    assert_eq!(board_value(&h), "R3C7，候选 3");
    click(&mut h, "重新开始");
    assert_eq!(h.app.current, 0);
}

#[test]
fn replay_and_visibility_changes_preserve_candidate_sources() {
    let mut h = window(1040, 800, 1.0);
    let snapshots = h.app.frames.clone();
    let five = rudoku::Digit::new(5).unwrap();
    assert_eq!(snapshots[0].excluded_by(TARGET, five), None);
    assert_eq!(snapshots[1].excluded_by(TARGET, five), Some(1));
    assert_eq!(snapshots[2].excluded_by(TARGET, five), Some(1));
    h.click(Role::Link, "2.  在 R3C7 填入 3");
    for (r, c, before, after) in [
        (0, 6, "R1C7，候选 1、3、5", "R1C7，候选 1、5"),
        (1, 6, "R2C7，候选 1、3、9", "R2C7，候选 1、9"),
        (2, 0, "R3C1，候选 3、5、7", "R3C1，候选 5、7"),
    ] {
        let bounds = h.get(Role::Image, "数独棋盘").rect();
        let pitch = (bounds.w - 44.0) / 9.0;
        let center = (
            bounds.x + 22.0 + (c as f32 + 0.5) * pitch,
            bounds.y + 22.0 + (r as f32 + 0.5) * pitch,
        );
        h.click_at(center);
        assert_eq!(board_value(&h), after);
        click(&mut h, "上一步");
        h.click_at(center);
        assert_eq!(board_value(&h), before);
        h.click(Role::Switch, "显示候选");
        h.frame();
        assert_eq!(board_value(&h), before);
        click(&mut h, "下一步");
    }
    click(&mut h, "重新开始");
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
    assert_eq!(h.app.frames, snapshots);
}

#[test]
fn selecting_a_step_shows_its_result_immediately() {
    let mut h = window(1040, 800, 1.0);
    h.click(Role::Link, "2.  在 R3C7 填入 3");
    assert_eq!(board_value(&h), "R3C7，推导数字 3");
    h.resize(920, 760);
    h.frame();
    assert_eq!(h.app.current, 2);
    h.click(Role::Link, "1.  删除 R3C7 的候选 5");
    assert_eq!(board_value(&h), "R3C7，候选 3");
    h.click(Role::Link, "初始盘面");
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
}

#[test]
fn trial_inputs_are_isolated_from_sample() {
    let mut h = window(1120, 800, 1.0);
    click(&mut h, "新建");
    h.type_text("9");
    h.key(Key::Right);
    h.type_text("7");
    assert_eq!(
        h.get(Role::Image, "题面草稿").node.value(),
        Some("R1C2，题面数字 7")
    );
    h.key(Key::Backspace);
    assert_eq!(
        h.get(Role::Image, "题面草稿").node.value(),
        Some("R1C2，空格")
    );
    h.key(Key::Escape);
    click(&mut h, "粘贴题目");
    h.type_text("984000000");
    h.key(Key::Left);
    assert_eq!(h.app.pasted, "984000000");
    assert!(h.get(Role::Button, "载入题目").node.is_disabled());
    click(&mut h, "关闭");
    assert_eq!(h.app.current, 0);
    assert_eq!(board_value(&h), "R3C7，候选 3、5");
}

#[test]
fn narrow_layout_scrolls_to_the_step_list() {
    let mut h = window(440, 560, 1.0);
    let board = h.get(Role::Image, "数独棋盘").rect();
    assert!(board.x > 0.0 && board.x + board.w <= 440.0);
    h.scroll_at((220.0, 400.0), 0.0, 1400.0);
    h.settle();
    let (_, y) = h.get(Role::Button, "下一步").center();
    assert!((HEADER..560.0 - FOOTER).contains(&y), "{y}");
    click(&mut h, "下一步");
    assert_eq!(h.app.current, 1);
    h.click(Role::Link, "2.  在 R3C7 填入 3");
    assert_eq!(h.app.current, 2);
}
