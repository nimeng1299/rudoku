//! Fixed display data for the two illustrations in docs/plan.zh-CN.md.
//! No candidate generation, validation or solving happens in the UI.

pub type Cell = (usize, usize);
pub const TARGET: Cell = (2, 6);
pub const FILLED: [usize; 3] = [49, 49, 50];

pub fn coord((row, col): Cell) -> String {
    format!("R{}C{}", row + 1, col + 1)
}

// One digit is a given. Longer strings are the pencil marks on the starting slide.
const GRID: [[&str; 9]; 9] = [
    ["9", "8", "4", "12", "127", "36", "135", "67", "57"],
    ["37", "67", "2", "5", "178", "36", "139", "4", "789"],
    ["357", "567", "1", "9", "78", "4", "35", "678", "2"],
    ["58", "145", "6", "148", "9", "7", "2", "3", "458"],
    ["578", "1457", "3", "6", "148", "2", "59", "78", "45789"],
    ["2", "47", "9", "48", "3", "5", "6", "1", "478"],
    ["1", "9", "5", "7", "6", "8", "4", "2", "3"],
    ["4", "2", "7", "3", "5", "1", "8", "9", "6"],
    ["6", "3", "8", "24", "24", "9", "7", "5", "1"],
];

pub enum Entry {
    Blank,
    Given(&'static str),
    Notes(&'static str),
    Placed(&'static str),
}

impl Entry {
    pub fn description(&self) -> String {
        match self {
            Self::Blank => "空格".to_string(),
            Self::Given(d) => format!("题面数字 {d}"),
            Self::Notes(d) => format!(
                "候选 {}",
                d.chars()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join("、")
            ),
            Self::Placed(d) => format!("推导数字 {d}"),
        }
    }
}

// Only the cells that differ between the three static frames are listed.
pub fn entry(frame: usize, cell: Cell) -> Entry {
    match (frame, cell) {
        (1, TARGET) => Entry::Notes("3"),
        (2, TARGET) => Entry::Placed("3"),
        (2, (2, 0)) => Entry::Notes("57"),
        (2, (0, 6)) => Entry::Notes("15"),
        (2, (1, 6)) => Entry::Notes("19"),
        _ => match GRID[cell.0][cell.1] {
            d if d.len() == 1 => Entry::Given(d),
            d => Entry::Notes(d),
        },
    }
}

pub struct Step {
    pub action: &'static str,
    pub technique: &'static str,
    pub cell: Cell,
}

pub const STEPS: [Step; 2] = [
    Step {
        action: "删除 R3C7 的候选 5",
        technique: "宫内锁定",
        cell: TARGET,
    },
    Step {
        action: "在 R3C7 填入 3",
        technique: "唯一候选",
        cell: TARGET,
    },
];
