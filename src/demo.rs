//! Two scripted conclusions from docs/plan.zh-CN.md. The model supplies the snapshots.

use rudoku::{Board, Cell, Change, Digit};

const PUZZLE: &str =
    "984000000002500040001904002006097230003602000209035610195768423427351896638009751";
pub const TARGET: Cell = Cell::new(2, 6).unwrap();

pub fn frames() -> Vec<Board> {
    let mut frames = vec![PUZZLE.parse::<Board>().expect("valid demo puzzle")];
    for step in STEPS {
        let next = frames
            .last()
            .unwrap()
            .after(step.change)
            .expect("valid demo step");
        frames.push(next);
    }
    frames
}

pub struct Step {
    pub action: &'static str,
    pub technique: &'static str,
    change: Change<'static>,
}

pub const STEPS: [Step; 2] = [
    Step {
        action: "删除 R3C7 的候选 5",
        technique: "宫内锁定",
        change: Change::Eliminate(&[(TARGET, Digit::new(5).unwrap())]),
    },
    Step {
        action: "在 R3C7 填入 3",
        technique: "唯一候选",
        change: Change::Place(TARGET, Digit::new(3).unwrap()),
    },
];
