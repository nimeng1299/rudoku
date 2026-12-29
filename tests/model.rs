use std::collections::HashSet;

use rudoku::{
    Board, Candidates, Cell, Change, ChangeError, Contradiction, Digit, InputError, Status, Unit,
    UnitKind::{self, Block, Column, Row},
    Value,
};

const SAMPLE: &str =
    "984000000002500040001904002006097230003602000209035610195768423427351896638009751";

// Use the same one-based coordinates as the examples in the design notes.
fn cell(r: usize, c: usize) -> Cell {
    Cell::new(r - 1, c - 1).unwrap()
}

fn digit(n: u8) -> Digit {
    Digit::new(n).unwrap()
}

fn unit(kind: UnitKind, n: usize) -> Unit {
    Unit::new(kind, n - 1).unwrap()
}

fn digits(set: Candidates) -> Vec<u8> {
    set.iter().map(Digit::get).collect()
}

#[test]
fn geometry_is_consistent_for_every_cell_and_unit() {
    assert_eq!(Cell::all().count(), 81);
    assert_eq!(Unit::all().collect::<HashSet<_>>().len(), 27);
    assert_eq!(cell(3, 7).to_string(), "R3C7");
    assert_eq!(cell(3, 7).block(), 2);
    assert_eq!(cell(7, 3).block(), 6);
    for u in Unit::all() {
        let members = u.cells();
        assert_eq!(members.into_iter().collect::<HashSet<_>>().len(), 9);
        assert!(members.into_iter().all(|c| c.units().contains(&u)));
    }
    for (index, c) in Cell::all().enumerate() {
        assert_eq!(Cell::new(index / 9, index % 9), Some(c));
        assert_eq!(c.index(), index);
        let units: Vec<_> = Unit::all().filter(|u| u.cells().contains(&c)).collect();
        assert_eq!(units, c.units());
        let peers: Vec<_> = c.peers().collect();
        assert_eq!(peers.len(), 20);
        assert_eq!(peers.iter().collect::<HashSet<_>>().len(), 20);
        for other in Cell::all() {
            let shared = c != other && units.iter().any(|u| u.cells().contains(&other));
            assert_eq!(peers.contains(&other), shared);
            assert_eq!(other.sees(c), shared);
            let witness = units
                .iter()
                .find(|u| c != other && u.cells().contains(&other));
            assert_eq!(other.shared_unit(c), witness.copied());
        }
    }
}

#[test]
fn out_of_range_indices_and_digits_are_unrepresentable() {
    assert_eq!(Cell::new(0, 9), None);
    assert_eq!(Cell::new(usize::MAX, 0), None);
    assert_eq!(Unit::new(Block, 9), None);
    assert_eq!(Digit::new(0), None);
    assert_eq!(Digit::new(10), None);
}

#[test]
fn parse_single_line_and_spaced_rows_identically() {
    let rows = SAMPLE.replace('0', ".").chars().collect::<Vec<_>>();
    let spaced = rows
        .chunks(9)
        .map(|row| {
            row.iter()
                .map(char::to_string)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\r\n  \r\n\t");
    let board: Board = SAMPLE.parse().unwrap();
    assert_eq!(spaced.parse::<Board>().unwrap(), board);
    assert_eq!(Board::from_givens(board.givens()).unwrap(), board);
    assert_eq!(board.status(), Status::Incomplete);
    assert_eq!(board.filled_count(), 49);
    assert_eq!(board.step_count(), 0);
    assert_eq!(board.value(cell(2, 4)), Value::Given(digit(5)));
    assert_eq!(board.candidates(cell(2, 4)), Candidates::EMPTY);
    assert_eq!(board.candidates(cell(2, 4)).single(), None);
}

#[test]
fn uneven_rows_cannot_shift_cells_across_a_line_break() {
    let input = format!("\n........\n..........\n{}", ".........\n".repeat(7));
    assert_eq!(
        input.parse::<Board>().unwrap_err(),
        InputError::WrongRowLength { line: 2, actual: 8 }
    );
}

#[test]
fn errors_preserve_original_character_locations_and_cell_counts() {
    for actual in [0, 80, 82] {
        let err = ".".repeat(actual).parse::<Board>().unwrap_err();
        assert_eq!(err, InputError::WrongLength { actual });
        if actual == 80 {
            assert!(err.to_string().contains("R9C9"));
        }
    }
    for character in ['x', '１', '|'] {
        let input = format!(".........\r\n\u{3000} .{character}{}", ".".repeat(71));
        assert_eq!(
            input.parse::<Board>().unwrap_err(),
            InputError::InvalidCharacter {
                line: 2,
                column: 4,
                character
            }
        );
    }
}

#[test]
fn duplicate_givens_identify_both_cells_and_the_unit() {
    for (second, expected) in [
        (cell(1, 9), unit(Row, 1)),
        (cell(9, 1), unit(Column, 1)),
        (cell(3, 3), unit(Block, 1)),
    ] {
        let mut givens = [None; 81];
        let first = cell(1, 1);
        givens[first.index()] = Some(digit(7));
        givens[second.index()] = Some(digit(7));
        let error = InputError::Duplicate {
            unit: expected,
            digit: digit(7),
            first,
            second,
        };
        assert_eq!(Board::from_givens(givens).unwrap_err(), error);
        let mut input = ".".repeat(81);
        for c in [first, second] {
            input.replace_range(c.index()..=c.index(), "7");
        }
        assert_eq!(input.parse::<Board>().unwrap_err(), error);
    }
}

#[test]
fn empty_board_is_incomplete_and_has_all_candidates() {
    let board = "0".repeat(81).parse::<Board>().unwrap();
    assert_eq!(board.status(), Status::Incomplete);
    assert_eq!(board.filled_count(), 0);
    for c in Cell::all() {
        assert_eq!(board.value(c), Value::Empty);
        assert_eq!(board.candidates(c), Candidates::ALL);
        assert_eq!(
            digits(board.base_candidates(c)),
            [1, 2, 3, 4, 5, 6, 7, 8, 9]
        );
        assert_eq!(board.candidates(c).single(), None);
    }
    for u in Unit::all() {
        assert_eq!(board.missing(u), Candidates::ALL);
        for d in Digit::all() {
            assert_eq!(board.positions(u, d).collect::<Vec<_>>(), u.cells());
        }
    }
}

#[test]
fn completion_requires_a_valid_filled_board() {
    let solved =
        "534678912672195348198342567859761423426853791713924856961537284287419635345286179";
    let complete: Board = solved.parse().unwrap();
    assert_eq!(complete.status(), Status::Complete);
    assert!(Unit::all().all(|u| complete.missing(u).is_empty()));
    let last = cell(9, 9);
    let start: Board = format!("{}.", &solved[..80]).parse().unwrap();
    assert_eq!(start.status(), Status::Incomplete);
    assert_eq!(start.candidates(last).single(), Some(digit(9)));
    let finished = start.after(Change::Place(last, digit(9))).unwrap();
    assert_eq!(finished.status(), Status::Complete);
    assert_eq!(finished.givens(), start.givens());
    assert_ne!(finished.givens(), complete.givens());
}

#[test]
fn empty_cell_takes_priority_over_missing_unit_digits() {
    let board: Board = format!("12345678.........9{}", ".".repeat(63))
        .parse()
        .unwrap();
    let reason = Contradiction::NoCandidates(cell(1, 9));
    assert_eq!(board.status(), Status::Contradiction(reason));
    assert_eq!(
        board
            .after(Change::Eliminate(&[(cell(9, 9), digit(1))]))
            .unwrap_err(),
        ChangeError::Contradiction(reason)
    );
}

#[test]
fn missing_digit_without_a_position_is_detected_even_with_nonempty_cells() {
    for (prefix, u) in [
        ("123456.../......7..", unit(Row, 1)),
        (
            "1......../2......../3......../4......../5......../6......../.7.......",
            unit(Column, 1),
        ),
        ("...7...../.12....../.34....../7........", unit(Block, 1)),
    ] {
        let prefix = prefix.replace('/', "");
        let board: Board = format!("{prefix:.<81}").parse().unwrap();
        assert!(
            Cell::all()
                .filter(|&c| board.value(c) == Value::Empty)
                .all(|c| !board.candidates(c).is_empty())
        );
        assert_eq!(
            board.status(),
            Status::Contradiction(Contradiction::NoPosition(u, digit(7)))
        );
    }
}

fn check_indexes(board: &Board) {
    for c in Cell::all() {
        for d in Digit::all() {
            let legal = board.value(c) == Value::Empty
                && !c.peers().any(|p| board.value(p).digit() == Some(d));
            assert_eq!(board.base_candidates(c).contains(d), legal);
            assert_eq!(
                board.candidates(c).contains(d),
                legal && board.excluded_by(c, d).is_none()
            );
        }
    }
    for u in Unit::all() {
        for d in Digit::all() {
            let expected = u
                .cells()
                .into_iter()
                .filter(|&c| board.candidates(c).contains(d));
            assert!(board.positions(u, d).eq(expected));
        }
    }
}

#[test]
fn sample_elimination_and_placement_have_exact_effects() {
    let initial: Board = SAMPLE.parse().unwrap();
    let target = cell(3, 7);
    let (three, five) = (digit(3), digit(5));
    assert_eq!(digits(initial.candidates(target)), [3, 5]);
    assert_eq!(
        initial.positions(unit(Block, 1), five).collect::<Vec<_>>(),
        [cell(3, 1), cell(3, 2)]
    );
    assert!(Cell::all().all(|c| initial.candidates(c).single().is_none()));

    let first = initial.after(Change::Eliminate(&[(target, five)])).unwrap();
    assert_eq!(first.filled_count(), 49);
    assert_eq!(first.value(target), Value::Empty);
    assert_eq!(first.candidates(target).single(), Some(three));
    assert_eq!(digits(first.base_candidates(target)), [3, 5]);
    assert_eq!(first.excluded_by(target, five), Some(1));
    assert_eq!(initial.excluded_by(target, five), None);
    assert!(
        Cell::all()
            .filter(|&c| c != target)
            .all(|c| initial.candidates(c) == first.candidates(c))
    );

    let second = first.after(Change::Place(target, three)).unwrap();
    assert_eq!(second.filled_count(), 50);
    assert_eq!(second.step_count(), 2);
    assert_eq!(
        second.value(target),
        Value::Placed {
            digit: three,
            step: 2
        }
    );
    assert_eq!(second.excluded_by(target, five), Some(1));
    assert_eq!(second.givens(), initial.givens());
    let removed = Cell::all()
        .filter(|&c| c != target && first.candidates(c) != second.candidates(c))
        .collect::<Vec<_>>();
    assert_eq!(removed, [cell(1, 7), cell(2, 7), cell(3, 1)]);
    for c in removed {
        assert!(!second.candidates(c).contains(three));
        assert_eq!(second.excluded_by(c, three), None);
    }
    for board in [&initial, &first, &second] {
        check_indexes(board);
    }
    assert_eq!(Board::from_givens(second.givens()).unwrap(), initial);
}

#[test]
fn exclusions_on_empty_cells_survive_recomputation_and_keep_their_sources() {
    let initial = Board::from_givens([None; 81]).unwrap();
    let a = cell(1, 1);
    let b = cell(1, 2);
    let first = initial
        .after(Change::Eliminate(&[(a, digit(5)), (b, digit(5))]))
        .unwrap();
    let second = first.after(Change::Eliminate(&[(b, digit(3))])).unwrap();
    let third = second.after(Change::Place(cell(1, 9), digit(6))).unwrap();
    for c in [a, b] {
        assert_eq!(third.excluded_by(c, digit(5)), Some(1));
        assert!(third.base_candidates(c).contains(digit(5)));
        assert!(!third.candidates(c).contains(digit(5)));
        assert!(!third.base_candidates(c).contains(digit(6)));
    }
    assert_eq!(third.excluded_by(b, digit(3)), Some(2));
    assert_eq!(third.candidates(b).len(), 6);
    check_indexes(&third);
}

#[test]
fn rejected_changes_do_not_modify_the_previous_snapshot() {
    let start: Board = SAMPLE.parse().unwrap();
    let target = cell(3, 7);
    let five = digit(5);
    let pair = (target, five);
    let given = cell(2, 4);
    for (change, expected) in [
        (Change::Eliminate(&[]), ChangeError::EmptyElimination),
        (
            Change::Place(given, five),
            ChangeError::NotCandidate(given, five),
        ),
        (
            Change::Place(target, digit(9)),
            ChangeError::NotCandidate(target, digit(9)),
        ),
        (
            Change::Eliminate(&[pair, (given, five)]),
            ChangeError::NotCandidate(given, five),
        ),
        (
            Change::Eliminate(&[pair, pair]),
            ChangeError::NotCandidate(target, five),
        ),
        (
            Change::Eliminate(&[pair, (target, digit(3))]),
            ChangeError::Contradiction(Contradiction::NoCandidates(target)),
        ),
    ] {
        assert_eq!(start.after(change).unwrap_err(), expected);
    }
    let first = start.after(Change::Eliminate(&[pair])).unwrap();
    for change in [Change::Place(target, five), Change::Eliminate(&[pair])] {
        assert_eq!(
            first.after(change).unwrap_err(),
            ChangeError::NotCandidate(target, five)
        );
    }
    // The other cell still has 3, but placing it there would empty R3C7.
    assert_eq!(
        first
            .after(Change::Place(cell(1, 7), digit(3)))
            .unwrap_err(),
        ChangeError::Contradiction(Contradiction::NoCandidates(target))
    );
    assert_eq!(first.candidates(target).single(), Some(digit(3)));
    assert_eq!(start, SAMPLE.parse::<Board>().unwrap());
}

#[test]
fn removing_a_units_last_position_rejects_the_whole_step() {
    let start = Board::from_givens([None; 81]).unwrap();
    let u = unit(Row, 3);
    let targets = u.cells().map(|c| (c, digit(7)));
    assert_eq!(
        start.after(Change::Eliminate(&targets)).unwrap_err(),
        ChangeError::Contradiction(Contradiction::NoPosition(u, digit(7)))
    );
    assert_eq!(start.positions(u, digit(7)).count(), 9);
}
