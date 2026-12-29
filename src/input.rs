use std::{fmt, str::FromStr};

use crate::{Board, Cell, Digit, Unit};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputError {
    /// One-based line and character column in the original input.
    InvalidCharacter {
        line: usize,
        column: usize,
        character: char,
    },
    WrongLength {
        actual: usize,
    },
    WrongRowLength {
        line: usize,
        actual: usize,
    },
    Duplicate {
        unit: Unit,
        digit: Digit,
        first: Cell,
        second: Cell,
    },
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCharacter {
                line,
                column,
                character,
            } => {
                write!(f, "第 {line} 行第 {column} 个字符 {character:?} 无效")
            }
            Self::WrongLength { actual } if *actual < 81 => {
                let missing = Cell::new(actual / 9, actual % 9).unwrap();
                write!(f, "题面需要 81 格，只有 {actual} 格，从 {missing} 起缺失")
            }
            Self::WrongLength { actual } => {
                write!(f, "题面需要 81 格，共 {actual} 格，从第 82 格起多余")
            }
            Self::WrongRowLength { line, actual } => {
                write!(f, "多行题面每行需要 9 格，第 {line} 行有 {actual} 格")
            }
            Self::Duplicate {
                unit,
                digit,
                first,
                second,
            } => {
                write!(f, "{unit}的 {first} 和 {second} 重复填写了 {digit}")
            }
        }
    }
}

impl std::error::Error for InputError {}

impl FromStr for Board {
    type Err = InputError;

    /// Read one line of 81 cells or nine rows of nine. Ignore blank lines and
    /// whitespace between cells. Both 0 and . represent an empty cell.
    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let mut givens = [None; 81];
        let mut count = 0;
        let mut rows = 0;
        let mut row_error = None;
        for (line, text) in input.lines().enumerate() {
            let start = count;
            for (column, ch) in text.chars().enumerate() {
                let digit = match ch {
                    '1'..='9' => Digit::new(ch as u8 - b'0'),
                    '0' | '.' => None,
                    c if c.is_whitespace() => continue,
                    character => {
                        return Err(InputError::InvalidCharacter {
                            line: line + 1,
                            column: column + 1,
                            character,
                        });
                    }
                };
                if let Some(slot) = givens.get_mut(count) {
                    *slot = digit;
                }
                count += 1;
            }
            let width = count - start;
            if width > 0 {
                rows += 1;
                if width != 9 && row_error.is_none() {
                    row_error = Some(InputError::WrongRowLength {
                        line: line + 1,
                        actual: width,
                    });
                }
            }
        }
        if rows > 1
            && let Some(error) = row_error
        {
            return Err(error);
        }
        if count != 81 {
            return Err(InputError::WrongLength { actual: count });
        }
        Self::from_givens(givens)
    }
}

pub(crate) fn validate_givens(givens: &[Option<Digit>; 81]) -> Result<(), InputError> {
    for unit in Unit::all() {
        let mut seen = [None; 9];
        for cell in unit.cells() {
            if let Some(digit) = givens[cell.index()]
                && let Some(first) = seen[digit.index()].replace(cell)
            {
                return Err(InputError::Duplicate {
                    unit,
                    digit,
                    first,
                    second: cell,
                });
            }
        }
    }
    Ok(())
}
