mod fixtures;

use fixtures::{
    CLAIMING, HIDDEN_PAIR, HIDDEN_TRIPLE, NAKED_PAIR, NAKED_TRIPLE, X_WING_COLUMNS, X_WING_ROWS,
};
use rudoku::{
    Board, Cell, ChainLimit, Change, Digit, NextStep, Proposal, Session, Status, Step,
    StepError::{InvalidEffects, InvalidEvidence},
    StrongLink, Technique, Techniques, Unit,
    UnitKind::{Block, Column, Row},
    Value,
};

fn cell(row: usize, col: usize) -> Cell {
    Cell::new(row - 1, col - 1).unwrap()
}

fn digit(n: u8) -> Digit {
    Digit::new(n).unwrap()
}

fn only(board: Board, kind: Technique) -> Session {
    let mut techniques = Techniques::NONE;
    for (t, enabled) in techniques.options() {
        *enabled = t == kind;
    }
    let mut session = Session::new(board);
    session.set_techniques(techniques);
    session
}

fn before(first_disabled: Technique) -> Techniques {
    let mut techniques = Techniques::default();
    for (_, enabled) in techniques
        .options()
        .into_iter()
        .skip_while(|(t, _)| *t != first_disabled)
    {
        *enabled = false;
    }
    techniques
}

fn preview(session: &Session) -> Proposal {
    let NextStep::Proposed(proposal) = session.next_step().unwrap() else {
        panic!("expected a step with {:?}", session.techniques())
    };
    proposal
}

fn stuck(session: &Session) {
    assert!(
        matches!(session.next_step().unwrap(), NextStep::Stuck(t) if t == session.techniques())
    );
}

// Check both the selected explanation and the complete candidate delta. The
// same evidence should also work when this is the only enabled technique.
fn replay(session: &mut Session, expected: Step) {
    let before = session.board().clone();
    let p = preview(session);
    assert_eq!(p.step(), &expected);
    assert_eq!(
        preview(&only(before.clone(), expected.kind())).step(),
        &expected
    );
    assert_eq!(session.board(), &before);
    assert!(!expected.hint().is_empty());
    assert!(!expected.reason().is_empty());
    assert!(!expected.action().is_empty());
    expected.verify(&before).unwrap();
    session.apply(&p).unwrap();
    let after = session.board();
    let removals = expected.eliminations();
    for c in Cell::all() {
        for d in Digit::all() {
            let placed = expected.placement().is_some_and(|(target, value, peers)| {
                c == target || (d == value && peers.contains(&c))
            });
            let removed = removals.contains(&(c, d));
            assert_eq!(
                after.candidates(c).contains(d),
                before.candidates(c).contains(d) && !placed && !removed,
                "{c} {d}"
            );
            if removed {
                assert_eq!(after.excluded_by(c, d), Some(after.step_count()));
            }
        }
    }
    assert_eq!(
        after.filled_count(),
        before.filled_count() + usize::from(expected.placement().is_some())
    );
    if let Some((c, d, _)) = expected.placement() {
        assert_eq!(
            after.value(c),
            Value::Placed {
                digit: d,
                step: after.step_count()
            }
        );
    }
    let history = session.history().to_vec();
    assert!(session.undo());
    assert_eq!(session.board(), &before);
    assert!(session.redo());
    assert_eq!(session.history(), history);
}

fn exclude(removals: &[(Cell, Digit)]) -> Board {
    Board::from_givens([None; 81])
        .unwrap()
        .after(Change::Eliminate(removals))
        .unwrap()
}

#[test]
fn full_house_requires_exactly_one_empty_cell_in_the_cited_unit() {
    for kind in [Block, Row, Column] {
        let unit = Unit::new(kind, 0).unwrap();
        let mut givens = [None; 81];
        let cells = unit.cells();
        for (i, &c) in cells[..8].iter().enumerate() {
            givens[c.index()] = Some(digit(i as u8 + 1));
        }
        let mut session = Session::new(Board::from_givens(givens).unwrap());
        let target = cells[8];
        let nine = digit(9);
        let expected = Step::FullHouse {
            unit,
            cell: target,
            digit: nine,
            peers: target.peers().filter(|c| !cells.contains(c)).collect(),
        };
        assert_eq!(preview(&session).support().occupied, cells[..8]);
        for missing in [0, 7] {
            let mut fewer = givens;
            fewer[cells[missing].index()] = None;
            let board = Board::from_givens(fewer).unwrap();
            assert_eq!(expected.verify(&board), Err(InvalidEvidence));
            stuck(&only(board, Technique::FullHouse));
        }
        let mut incomplete = expected.clone();
        if let Step::FullHouse { peers, .. } = &mut incomplete {
            peers.pop();
        }
        assert_eq!(incomplete.verify(session.board()), Err(InvalidEffects));
        replay(&mut session, expected.clone());
        assert_eq!(expected.verify(session.board()), Err(InvalidEvidence));
        stuck(&session);
    }
}

#[test]
fn three_explanations_for_one_cell_still_produce_one_placement() {
    let puzzle =
        "53467891267219534819834256785976142342685379171392485696153728428741963534528617.";
    let mut session = Session::new(puzzle.parse().unwrap());
    let last = cell(9, 9);
    for kind in [
        Technique::FullHouse,
        Technique::NakedSingle,
        Technique::HiddenSingle,
    ] {
        let p = preview(&only(session.board().clone(), kind));
        assert_eq!(p.step().placement(), Some((last, digit(9), [].as_slice())));
        assert_eq!(p.step().kind(), kind);
    }
    replay(
        &mut session,
        Step::FullHouse {
            unit: Unit::new(Block, 8).unwrap(),
            cell: last,
            digit: digit(9),
            peers: vec![],
        },
    );
    assert_eq!(session.history().len(), 1);
    assert!(matches!(session.next_step(), Ok(NextStep::Complete)));
}

#[test]
fn hidden_single_requires_one_position_even_if_the_cell_has_nine_candidates() {
    for (kind, n) in [(Row, 4), (Column, 8), (Block, 1)] {
        let unit = Unit::new(kind, 4).unwrap();
        let target = cell(5, 5);
        let d = digit(n);
        let removals: Vec<_> = unit
            .cells()
            .into_iter()
            .filter(|&c| c != target)
            .map(|c| (c, d))
            .collect();
        let board = exclude(&removals);
        assert_eq!(board.candidates(target).len(), 9);
        stuck(&only(board.clone(), Technique::NakedSingle));
        let mut session = Session::new(board);
        let expected = Step::HiddenSingle {
            unit,
            cell: target,
            digit: d,
            peers: target
                .peers()
                .filter(|c| !unit.cells().contains(c))
                .collect(),
        };
        let p = preview(&session);
        assert_eq!(p.support().exclusions.len(), 8);
        assert!(
            p.support()
                .exclusions
                .iter()
                .all(|&(c, d, s)| s == 1 && removals.contains(&(c, d)))
        );
        for extra in [&removals[1..], &removals[..7]] {
            let board = exclude(extra);
            assert_eq!(expected.verify(&board), Err(InvalidEvidence));
            stuck(&only(board, Technique::HiddenSingle));
        }
        let mut bad = expected.clone();
        if let Step::HiddenSingle { peers, .. } = &mut bad {
            peers.pop();
        }
        assert_eq!(bad.verify(session.board()), Err(InvalidEffects));
        replay(&mut session, expected);
    }
}

#[test]
fn claiming_lc201_and_its_transpose_return_to_a_single_next() {
    let original: Board = CLAIMING.parse().unwrap();
    for transpose in [false, true] {
        let at = |r, c| if transpose { cell(c, r) } else { cell(r, c) };
        let mut givens = [None; 81];
        for c in Cell::all() {
            givens[at(c.row() + 1, c.col() + 1).index()] = original.value(c).digit();
        }
        let mut session = Session::new(Board::from_givens(givens).unwrap());
        let target = at(3, 2);
        let expected = Step::Claiming {
            line: Unit::new(if transpose { Column } else { Row }, 1).unwrap(),
            block: Unit::new(Block, 0).unwrap(),
            digit: digit(7),
            positions: vec![at(2, 2), at(2, 3)],
            targets: vec![target],
        };
        let p = preview(&session);
        assert!(p.step().reason().contains("第 1 宫"));
        assert!(
            session
                .board()
                .candidates(target)
                .iter()
                .eq([digit(4), digit(7)])
        );
        replay(&mut session, expected);
        assert_eq!(session.board().candidates(target).single(), Some(digit(4)));
        let next = preview(&session);
        assert!(
            matches!(next.step(),Step::NakedSingle{cell, digit:d, ..} if *cell == target && *d == digit(4))
        );
        assert_eq!(next.support().exclusions, [(target, digit(7), 1)]);
        session.apply(&next).unwrap();
        assert_eq!(session.board().value(target).digit(), Some(digit(4)));
    }
}

#[test]
fn claiming_checks_the_whole_line_and_all_six_targets_in_the_block() {
    let line = Unit::new(Row, 0).unwrap();
    let block = Unit::new(Block, 0).unwrap();
    let d = digit(8);
    let cut: Vec<_> = line.cells()[3..].iter().map(|&c| (c, d)).collect();
    let mut session = only(exclude(&cut), Technique::Claiming);
    let targets = block.cells()[3..].to_vec();
    let expected = Step::Claiming {
        line,
        block,
        digit: d,
        positions: line.cells()[..3].to_vec(),
        targets: targets.clone(),
    };
    for extra in [&cut[1..], &cut[..5]] {
        let board = exclude(extra);
        assert_eq!(expected.verify(&board), Err(InvalidEvidence));
        stuck(&only(board, Technique::Claiming));
    }
    for wrong in [
        vec![],
        targets[1..].to_vec(),
        vec![cell(1, 2)],
        vec![cell(3, 1); 2],
    ] {
        let mut bad = expected.clone();
        if let Step::Claiming { targets, .. } = &mut bad {
            *targets = wrong;
        }
        assert_eq!(bad.verify(session.board()), Err(InvalidEffects));
    }
    replay(&mut session, expected);
    stuck(&session);
    let mut single = cut;
    single.extend([(cell(1, 2), d), (cell(1, 3), d)]);
    stuck(&only(exclude(&single), Technique::Claiming));
}

#[test]
fn actual_pair_examples_progress_after_all_five_simpler_techniques_stop() {
    for (puzzle, expected) in [
        (
            NAKED_PAIR,
            Step::NakedPair {
                unit: Unit::new(Row, 7).unwrap(),
                cells: [cell(8, 3), cell(8, 4)],
                digits: [digit(3), digit(9)],
                targets: vec![(cell(8, 2), digit(3))],
            },
        ),
        (
            HIDDEN_PAIR,
            Step::HiddenPair {
                unit: Unit::new(Column, 8).unwrap(),
                cells: [cell(5, 9), cell(7, 9)],
                digits: [digit(1), digit(9)],
                targets: vec![(cell(5, 9), digit(6))],
            },
        ),
    ] {
        let mut session = Session::new(puzzle.parse().unwrap());
        session.set_techniques(before(Technique::NakedPair));
        stuck(&session);
        session.set_techniques(Techniques::default());
        replay(&mut session, expected);
        if puzzle == NAKED_PAIR {
            let next = preview(&session);
            assert!(
                matches!(next.step(), Step::NakedSingle { cell: c, digit: d, .. }
                if *c == cell(8,2) && *d == digit(7))
            );
            assert_eq!(next.support().exclusions, [(cell(8, 2), digit(3), 1)]);
        }
    }
}

// The same exclusions that establish a naked group are the targets of the
// corresponding hidden group, and vice versa.
fn check_subsets(
    start: Board,
    unit: Unit,
    cells: &[Cell],
    digits: &[Digit],
    naked: Step,
    hidden: Step,
) {
    let mut inside = Vec::new();
    let mut outside = Vec::new();
    for c in unit.cells() {
        for d in Digit::all() {
            match (cells.contains(&c), digits.contains(&d)) {
                (true, false) => inside.push((c, d)),
                (false, true) => outside.push((c, d)),
                _ => {}
            }
        }
    }
    let with_targets = |mut step: Step, effects: &[(Cell, Digit)]| {
        match &mut step {
            Step::NakedPair { targets, .. }
            | Step::HiddenPair { targets, .. }
            | Step::NakedTriple { targets, .. }
            | Step::HiddenTriple { targets, .. } => *targets = effects.to_vec(),
            _ => unreachable!(),
        }
        step
    };
    for (step, evidence, removals) in [(naked, &inside, &outside), (hidden, &outside, &inside)] {
        let expected = with_targets(step, removals);
        let kind = expected.kind();
        let board = start.after(Change::Eliminate(evidence)).unwrap();
        let source = board.step_count();
        let mut session = only(board, kind);
        let p = preview(&session);
        assert_eq!(p.step().focus_unit(), Some(unit));
        assert_eq!(p.support().exclusions.len(), evidence.len());
        for &(c, d) in evidence {
            assert!(p.support().exclusions.contains(&(c, d, source)));
        }
        // Restore an extra candidate in a naked cell or an extra position for a hidden digit.
        for index in [0, evidence.len() - 1] {
            let mut fewer = evidence.clone();
            fewer.remove(index);
            let board = start.after(Change::Eliminate(&fewer)).unwrap();
            assert_eq!(expected.verify(&board), Err(InvalidEvidence));
            stuck(&only(board, kind));
        }
        let mut duplicate = removals.clone();
        duplicate[1] = duplicate[0];
        for wrong in [
            vec![],
            removals[1..].to_vec(),
            duplicate,
            vec![(cells[0], digits[0])],
        ] {
            let bad = with_targets(expected.clone(), &wrong);
            assert_eq!(bad.verify(session.board()), Err(InvalidEffects));
        }
        replay(&mut session, expected.clone());
        for &c in cells {
            assert!(
                session.board().candidates(c).iter().eq(digits
                    .iter()
                    .copied()
                    .filter(|&d| start.candidates(c).contains(d)))
            );
        }
        assert_eq!(expected.verify(session.board()), Err(InvalidEffects));
        stuck(&session);
    }
}

#[test]
fn pair_directions_and_complete_multi_digit_effects_are_independently_verified() {
    let unit = Unit::new(Row, 4).unwrap();
    let cells = [cell(5, 1), cell(5, 5)];
    let digits = [digit(2), digit(8)];
    check_subsets(
        Board::from_givens([None; 81]).unwrap(),
        unit,
        &cells,
        &digits,
        Step::NakedPair {
            unit,
            cells,
            digits,
            targets: vec![],
        },
        Step::HiddenPair {
            unit,
            cells,
            digits,
            targets: vec![],
        },
    );
}

#[test]
fn triples_unlock_real_stalls_then_return_to_simpler_steps() {
    for (puzzle, expected, next_cell, next_digit, removed_from, progress) in [
        (
            NAKED_TRIPLE,
            Step::NakedTriple {
                unit: Unit::new(Column, 0).unwrap(),
                cells: [cell(2, 1), cell(4, 1), cell(6, 1)],
                digits: [digit(6), digit(7), digit(8)],
                targets: vec![
                    (cell(3, 1), digit(6)),
                    (cell(3, 1), digit(8)),
                    (cell(7, 1), digit(6)),
                    (cell(9, 1), digit(7)),
                ],
            },
            cell(8, 3),
            digit(7),
            cell(9, 1),
            7,
        ),
        (
            HIDDEN_TRIPLE,
            Step::HiddenTriple {
                unit: Unit::new(Row, 8).unwrap(),
                cells: [cell(9, 2), cell(9, 3), cell(9, 4)],
                digits: [digit(3), digit(6), digit(9)],
                targets: vec![
                    (cell(9, 2), digit(2)),
                    (cell(9, 2), digit(5)),
                    (cell(9, 2), digit(7)),
                    (cell(9, 2), digit(8)),
                ],
            },
            cell(7, 2),
            digit(8),
            cell(9, 2),
            2,
        ),
    ] {
        let mut session = Session::new(puzzle.parse().unwrap());
        let filled = session.board().filled_count();
        session.set_techniques(before(Technique::NakedTriple));
        stuck(&session);
        session.set_techniques(Techniques::default());
        replay(&mut session, expected);
        let next = preview(&session);
        assert!(matches!(next.step(), Step::HiddenSingle { cell, digit, .. }
            if *cell == next_cell && *digit == next_digit));
        assert_eq!(next.support().exclusions, [(removed_from, next_digit, 1)]);
        while let NextStep::Proposed(p) = session.next_step().unwrap() {
            session.apply(&p).unwrap();
        }
        assert_eq!(session.board().filled_count(), filled + progress);
        stuck(&session);
    }
}

#[test]
fn triples_use_the_union_in_rows_columns_and_blocks_and_check_every_removal() {
    for (kind, numbers) in [(Row, [1, 2, 3]), (Column, [1, 2, 3]), (Block, [2, 5, 9])] {
        let unit = Unit::new(kind, 4).unwrap();
        let cells = [0, 4, 8].map(|i| unit.cells()[i]);
        let digits = numbers.map(digit);
        // Remove one different candidate from each witness. In both directions
        // every witness has two of the three digits, never all three.
        let gaps = [
            (cells[0], digits[2]),
            (cells[1], digits[0]),
            (cells[2], digits[1]),
        ];
        check_subsets(
            exclude(&gaps),
            unit,
            &cells,
            &digits,
            Step::NakedTriple {
                unit,
                cells,
                digits,
                targets: vec![],
            },
            Step::HiddenTriple {
                unit,
                cells,
                digits,
                targets: vec![],
            },
        );
    }
}

#[test]
fn triples_prefer_smaller_digits_over_earlier_cells_and_naked_over_hidden() {
    let mut cut = Vec::new();
    for (col, allowed) in [
        (1, &[4, 5][..]),
        (4, &[4, 5, 6]),
        (7, &[4, 6]),
        (2, &[1, 2, 3]),
        (5, &[2, 3]),
        (8, &[1, 3]),
    ] {
        let c = cell(5, col);
        for d in Digit::all() {
            if !allowed.contains(&d.get()) {
                cut.push((c, d));
            }
        }
    }
    let board = exclude(&cut);
    let p = preview(&only(board.clone(), Technique::HiddenTriple));
    assert!(
        matches!(p.step(), Step::HiddenTriple { digits, .. } if *digits == [7, 8, 9].map(digit))
    );
    let p = preview(&Session::new(board));
    assert!(
        matches!(p.step(), Step::NakedTriple { digits, .. } if *digits == [1, 2, 3].map(digit))
    );
}

#[test]
fn triples_require_three_distinct_cells_and_digits_and_the_full_union() {
    for puzzle in [NAKED_TRIPLE, HIDDEN_TRIPLE] {
        let session = Session::new(puzzle.parse().unwrap());
        let p = preview(&session);
        for edit in 0..5 {
            let mut bad = p.step().clone();
            let (cells, digits) = match &mut bad {
                Step::NakedTriple { cells, digits, .. }
                | Step::HiddenTriple { cells, digits, .. } => (cells, digits),
                _ => unreachable!(),
            };
            match edit {
                0 => cells[1] = cells[0],
                1 => digits[1] = digits[0],
                2 => cells.swap(0, 1),
                3 => digits.swap(1, 2),
                _ => cells[2] = cell(9, 9),
            }
            assert_eq!(bad.verify(session.board()), Err(InvalidEvidence));
        }
    }
    // Three identical two-candidate cells (or three digits sharing just
    // two positions) cannot be padded with an unrelated digit or cell.
    let unit = Unit::new(Row, 0).unwrap();
    let cells = [cell(1, 1), cell(1, 5), cell(1, 9)];
    let digits = [digit(1), digit(2), digit(3)];
    let naked = Step::NakedTriple {
        unit,
        cells,
        digits,
        targets: vec![],
    };
    let hidden = Step::HiddenTriple {
        unit,
        cells,
        digits,
        targets: vec![],
    };
    let mut cut = Vec::new();
    for c in cells {
        cut.extend(Digit::all().skip(2).map(|d| (c, d)));
    }
    let board = exclude(&cut);
    assert_eq!(naked.verify(&board), Err(InvalidEvidence));
    stuck(&only(board, naked.kind()));
    cut.clear();
    for c in unit.cells().into_iter().filter(|c| !cells[..2].contains(c)) {
        cut.extend(digits.map(|d| (c, d)));
    }
    let board = exclude(&cut);
    assert_eq!(hidden.verify(&board), Err(InvalidEvidence));
    stuck(&only(board, hidden.kind()));
}

#[test]
fn within_a_technique_prefer_fewer_witnesses_then_unit_digit_and_cell_order() {
    let mut cut = Vec::new();
    // The first row has a triple, but a later column has a pair.
    for c in 4..=9 {
        cut.push((cell(1, c), digit(1)));
    }
    for r in 3..=9 {
        cut.push((cell(r, 9), digit(9)));
    }
    let p = preview(&only(exclude(&cut), Technique::Claiming));
    assert!(matches!(p.step(), Step::Claiming { line, digit:d, .. }
        if *line == Unit::new(Column,8).unwrap() && *d == digit(9)));
    // Equal witness counts prefer rows, then smaller digits within a row.
    for n in [8, 3] {
        for c in 1..=7 {
            cut.push((cell(9, c), digit(n)));
        }
    }
    let p = preview(&only(exclude(&cut), Technique::Claiming));
    assert!(matches!(p.step(), Step::Claiming { line, digit:d, .. }
        if *line == Unit::new(Row,8).unwrap() && *d == digit(3)));

    let mut singles = Vec::new();
    for (c, n) in [(cell(1, 1), 9), (cell(5, 6), 2), (cell(5, 4), 2)] {
        singles.extend(Digit::all().filter(|&d| d != digit(n)).map(|d| (c, d)));
    }
    let p = preview(&only(exclude(&singles), Technique::NakedSingle));
    assert!(
        matches!(p.step(),Step::NakedSingle{cell:c,digit:d,..} if *c == cell(5,4) && *d == digit(2))
    );
}

#[test]
fn x_wings_unlock_real_stalls_and_leave_the_new_single_for_the_next_step() {
    for (puzzle, bases, covers, number, targets) in [
        (
            X_WING_ROWS,
            [2, 4].map(|i| Unit::new(Row, i).unwrap()),
            [2, 7].map(|i| Unit::new(Column, i).unwrap()),
            6,
            [cell(2, 3), cell(4, 8)],
        ),
        (
            X_WING_COLUMNS,
            [3, 8].map(|i| Unit::new(Column, i).unwrap()),
            [1, 4].map(|i| Unit::new(Row, i).unwrap()),
            1,
            [cell(2, 8), cell(5, 2)],
        ),
    ] {
        let mut session = Session::new(puzzle.parse().unwrap());
        session.set_techniques(before(Technique::XWing));
        stuck(&session);
        session.set_techniques(Techniques::default());
        let expected = Step::XWing {
            bases,
            covers,
            digit: digit(number),
            targets: targets.to_vec(),
        };
        assert_eq!(expected.focus_units(), bases);
        assert!(!preview(&session).support().blockers.is_empty());
        replay(&mut session, expected);
        let next = preview(&session);
        assert!(
            matches!(next.step(), Step::NakedSingle { cell: c, digit: d, .. }
            if *c == targets[1] && *d == digit(2))
        );
        assert_eq!(next.support().exclusions, [(targets[1], digit(number), 1)]);
        session.apply(&next).unwrap();
        session.set_techniques(before(Technique::XYWing));
        stuck(&session);
        if puzzle == X_WING_ROWS {
            session.set_techniques(Techniques::default());
            assert_eq!(preview(&session).step().kind(), Technique::XYWing);
        }
    }
}

#[test]
fn x_wings_use_effective_candidates_in_both_directions_and_skip_empty_effects() {
    for (base, cover, number) in [(Row, Column, 4), (Column, Row, 9)] {
        let bases = [1, 6].map(|i| Unit::new(base, i).unwrap());
        let covers = [2, 7].map(|i| Unit::new(cover, i).unwrap());
        let d = digit(number);
        let at = |r, c| if base == Row { cell(r, c) } else { cell(c, r) };
        let mut cut = Vec::new();
        let mut targets = Vec::new();
        for r in 1..=9 {
            for c in 1..=9 {
                match ([2, 7].contains(&r), [3, 8].contains(&c)) {
                    (true, false) => cut.push((at(r, c), d)),
                    (false, true) => targets.push(at(r, c)),
                    _ => {}
                }
            }
        }
        targets.sort_unstable();
        let board = exclude(&cut);
        let mut session = only(board.clone(), Technique::XWing);
        let p = preview(&session);
        assert_eq!(
            p.support().exclusions,
            cut.iter().map(|&(c, d)| (c, d, 1)).collect::<Vec<_>>()
        );
        let expected = Step::XWing {
            bases,
            covers,
            digit: d,
            targets,
        };
        replay(&mut session, expected.clone());
        stuck(&session);
        let no_change = Step::XWing {
            bases,
            covers,
            digit: d,
            targets: vec![],
        };
        assert_eq!(no_change.verify(session.board()), Err(InvalidEffects));

        // A third position, a missing corner, or two different pairs invalidate the claim.
        for (extra, missing) in [(true, false), (false, true), (true, true)] {
            let mut broken = cut.clone();
            if extra {
                broken.pop();
            }
            if missing {
                broken.push((at(7, 8), d));
            }
            let other = exclude(&broken);
            assert_eq!(expected.verify(&other), Err(InvalidEvidence));
            stuck(&only(other, Technique::XWing));
        }
    }
}

#[test]
fn x_wings_prefer_rows_then_line_pairs_then_digits_even_with_only_one_cover_to_clear() {
    let mut cut = Vec::new();
    for (kind, pair, keep, n) in [
        (Column, [0, 5], [0, 7], 1),
        (Row, [1, 7], [0, 5], 2),
        (Row, [1, 6], [1, 6], 8),
        (Row, [1, 6], [2, 7], 5),
    ] {
        for i in pair {
            let cells = Unit::new(kind, i).unwrap().cells();
            for (j, cell) in cells.into_iter().enumerate() {
                if !keep.contains(&j) {
                    cut.push((cell, digit(n)));
                }
            }
        }
    }
    let other_rows = [1, 3, 4, 5, 6, 8, 9];
    cut.extend(other_rows.map(|r| (cell(r, 3), digit(5))));
    let p = preview(&only(exclude(&cut), Technique::XWing));
    assert_eq!(
        p.step(),
        &Step::XWing {
            bases: [1, 6].map(|i| Unit::new(Row, i).unwrap()),
            covers: [2, 7].map(|i| Unit::new(Column, i).unwrap()),
            digit: digit(5),
            targets: other_rows.map(|r| cell(r, 8)).to_vec(),
        }
    );
}

#[test]
fn x_wing_rechecks_the_line_pairs_and_every_target() {
    let board: Board = X_WING_ROWS.parse().unwrap();
    let bases = [2, 4].map(|i| Unit::new(Row, i).unwrap());
    let covers = [2, 7].map(|i| Unit::new(Column, i).unwrap());
    let targets = [cell(2, 3), cell(4, 8)];
    let check = |bases, covers, targets| {
        Step::XWing {
            bases,
            covers,
            digit: digit(6),
            targets,
        }
        .verify(&board)
    };
    for (from, to) in [
        ([bases[0]; 2], covers),
        (bases, [covers[0]; 2]),
        ([bases[1], bases[0]], covers),
        (bases, [covers[1], covers[0]]),
        (bases, bases),
        ([bases[0], covers[1]], covers),
        (bases, [covers[0], Unit::new(Block, 7).unwrap()]),
        (covers, bases),
    ] {
        assert_eq!(check(from, to, targets.to_vec()), Err(InvalidEvidence));
    }
    let [a, b] = targets;
    for wrong in [
        vec![],
        vec![a],
        vec![a, a, b],
        vec![b, a],
        vec![a, cell(3, 3), b],
        vec![a, b, cell(9, 9)],
    ] {
        assert_eq!(check(bases, covers, wrong), Err(InvalidEffects));
    }
}

#[test]
fn xy_wing_breaks_a_stall_without_placing_the_resulting_single() {
    let mut session = Session::new(fixtures::XY_WING.parse().unwrap());
    session.set_techniques(before(Technique::XYWing));
    stuck(&session);
    session.set_techniques(Techniques::default());
    let expected = Step::XYWing {
        pivot: cell(4, 4),
        wings: [cell(7, 4), cell(5, 5)],
        digits: [7, 8, 5].map(digit),
        targets: vec![cell(5, 4), cell(7, 5)],
    };
    assert!(!preview(&session).support().blockers.is_empty());
    replay(&mut session, expected);
    let next = preview(&session);
    assert_eq!(next.step().kind(), Technique::NakedSingle);
    assert_eq!(next.step().action(), "在 R7C5 填入 3");
    assert_eq!(next.support().exclusions, [(cell(7, 5), digit(5), 1)]);
}

fn bivalue_board<const N: usize>(pairs: [(Cell, [Digit; 2]); N]) -> Board {
    let removals: Vec<_> = pairs
        .into_iter()
        .flat_map(|(cell, keep)| {
            Digit::all()
                .filter(move |d| !keep.contains(d))
                .map(move |d| (cell, d))
        })
        .collect();
    exclude(&removals)
}

#[test]
fn xy_wing_checks_both_lines_of_sight_and_every_common_peer() {
    for (transpose, digits) in [(false, [1, 2, 3]), (true, [4, 9, 6])] {
        let at = |r, c| if transpose { cell(c, r) } else { cell(r, c) };
        let [pivot, a, b] = [at(2, 2), at(2, 7), at(3, 3)];
        let [x, y, z] = digits.map(digit);
        let board = bivalue_board([(pivot, [x, y]), (a, [x, z]), (b, [y, z])]);
        let mut targets = vec![at(2, 1), at(2, 3), at(3, 7), at(3, 8), at(3, 9)];
        targets.sort_unstable();
        let step = |targets| Step::XYWing {
            pivot,
            wings: [a, b],
            digits: [x, y, z],
            targets,
        };
        let mut session = only(board.clone(), Technique::XYWing);
        assert_eq!(preview(&session).support().exclusions.len(), 21);
        replay(&mut session, step(targets.clone()));
        stuck(&session);
        assert_eq!(step(vec![]).verify(session.board()), Err(InvalidEffects));
        for wrong in [vec![], targets[1..].to_vec(), vec![at(2, 6)], vec![a, b]] {
            assert_eq!(step(wrong).verify(&board), Err(InvalidEffects));
        }
    }
}

#[test]
fn xy_wing_requires_three_exact_pairs_and_a_visible_pivot() {
    let [p, a, b] = [cell(2, 2), cell(2, 7), cell(5, 2)];
    let [x, y, z, extra] = [1, 2, 3, 4].map(digit);
    let claimed = |a| Step::XYWing {
        pivot: p,
        wings: [a, b],
        digits: [x, y, z],
        targets: vec![cell(5, 7)],
    };
    let valid = bivalue_board([(p, [x, y]), (a, [x, z]), (b, [y, z])]);
    claimed(a).verify(&valid).unwrap();
    for c in [p, a, b] {
        let mut removals = Vec::new();
        for witness in [p, a, b] {
            for d in Digit::all() {
                if !valid.candidates(witness).contains(d) && (witness, d) != (c, extra) {
                    removals.push((witness, d));
                }
            }
        }
        let broken = exclude(&removals);
        assert_eq!(claimed(a).verify(&broken), Err(InvalidEvidence));
        stuck(&only(broken, Technique::XYWing));
    }
    for (wing, pair) in [(cell(8, 7), [x, z]), (a, [x, extra]), (a, [y, z])] {
        let broken = bivalue_board([(p, [x, y]), (wing, pair), (b, [y, z])]);
        assert_eq!(claimed(wing).verify(&broken), Err(InvalidEvidence));
        stuck(&only(broken, Technique::XYWing));
    }
}

#[test]
fn color_trap_enables_an_xy_wing_and_color_wrap_eliminates_the_entire_side() {
    let trap = Step::SimpleColoring {
        digit: digit(5),
        colors: [
            vec![cell(4, 2), cell(7, 4), cell(9, 3)],
            vec![cell(4, 5), cell(5, 3), cell(7, 2)],
        ],
        links: [(Block, 4), (Row, 4), (Column, 2), (Column, 3), (Row, 7)]
            .map(|(kind, n)| Unit::new(kind, n - 1).unwrap())
            .to_vec(),
        targets: vec![cell(5, 4), cell(9, 5)],
    };
    let wrap = Step::SimpleColoring {
        digit: digit(2),
        colors: [
            vec![cell(1, 9), cell(4, 8)],
            vec![cell(1, 5), cell(3, 8), cell(4, 5)],
        ],
        links: [(Block, 3), (Row, 1), (Column, 8), (Row, 4)]
            .map(|(kind, n)| Unit::new(kind, n - 1).unwrap())
            .to_vec(),
        targets: vec![cell(1, 5), cell(3, 8), cell(4, 5)],
    };
    for (puzzle, expected) in [(fixtures::COLOR_TRAP, trap), (fixtures::COLOR_WRAP, wrap)] {
        let mut session = Session::new(puzzle.parse().unwrap());
        session.set_techniques(before(Technique::SimpleColoring));
        stuck(&session);
        session.set_techniques(Techniques::default());
        replay(&mut session, expected);
        let next = preview(&session);
        if puzzle == fixtures::COLOR_TRAP {
            assert_eq!(
                next.step(),
                &Step::XYWing {
                    pivot: cell(9, 5),
                    wings: [cell(9, 3), cell(7, 4)],
                    digits: [6, 8, 5].map(digit),
                    targets: vec![cell(7, 2), cell(9, 4)],
                }
            );
            assert_eq!(next.support().exclusions, [(cell(9, 5), digit(5), 1)]);
            assert_eq!(
                next.step().verify(session.snapshot(0).unwrap()),
                Err(InvalidEvidence)
            );
        } else {
            assert_eq!(next.step().kind(), Technique::NakedSingle);
            assert_eq!(next.step().action(), "在 R3C8 填入 6");
        }
    }
}

// Only the listed units are restricted. Other cells still have all nine digits.
fn restrict_units(units: &[Unit], keep: &[Cell], d: Digit) -> Vec<(Cell, Digit)> {
    Cell::all()
        .filter(|c| !keep.contains(c) && c.units().iter().any(|u| units.contains(u)))
        .map(|c| (c, d))
        .collect()
}

#[test]
fn color_trap_requires_connected_strong_links_and_two_visible_colors() {
    let d = digit(7);
    let [a, b, c, e, target] = [cell(1, 1), cell(2, 2), cell(1, 5), cell(5, 2), cell(5, 5)];
    let links = vec![
        Unit::new(Block, 0).unwrap(),
        Unit::new(Row, 0).unwrap(),
        Unit::new(Column, 1).unwrap(),
    ];
    let cut = restrict_units(&links, &[a, b, c, e], d);
    let board = exclude(&cut);
    let colors = [vec![a, e], vec![c, b]];
    let step = |colors, links, targets| Step::SimpleColoring {
        digit: d,
        colors,
        links,
        targets,
    };
    let expected = step(colors.clone(), links.clone(), vec![target]);
    let mut session = only(board.clone(), Technique::SimpleColoring);
    assert_eq!(
        preview(&session).support().exclusions,
        cut.iter().map(|&(c, d)| (c, d, 1)).collect::<Vec<_>>()
    );
    replay(&mut session, expected.clone());
    stuck(&session);
    assert_eq!(
        step(colors.clone(), links.clone(), vec![]).verify(session.board()),
        Err(InvalidEffects)
    );
    // A third position breaks one link. In particular, breaking the block
    // leaves two separate pairs which cannot be colored together.
    for extra in [cell(3, 3), cell(1, 8), cell(8, 2)] {
        let broken = exclude(&restrict_units(&links, &[a, b, c, e, extra], d));
        assert_eq!(expected.verify(&broken), Err(InvalidEvidence));
        stuck(&only(broken, Technique::SimpleColoring));
    }
    for forged in [
        step([vec![a, b], vec![c, e]], links.clone(), vec![target]),
        step([vec![a], vec![c, b]], links[..2].to_vec(), vec![target]),
        step(colors.clone(), links[1..].to_vec(), vec![target]),
        step(
            colors.clone(),
            vec![links[0], links[0], links[2]],
            vec![target],
        ),
    ] {
        assert_eq!(forged.verify(&board), Err(InvalidEvidence));
    }
    for wrong in [
        vec![],
        vec![target, target],
        vec![target, cell(5, 6)],
        vec![c],
    ] {
        assert_eq!(
            step(colors.clone(), links.clone(), wrong).verify(&board),
            Err(InvalidEffects)
        );
    }
}

#[test]
fn color_wrap_is_not_a_trap_and_odd_cycles_cannot_prove_an_elimination() {
    let links = vec![Unit::new(Row, 0).unwrap(), Unit::new(Column, 1).unwrap()];
    let [a, b, c] = [cell(1, 1), cell(1, 2), cell(2, 2)];
    let d = digit(8);
    let board = exclude(&restrict_units(&links, &[a, b, c], d));
    let wrap = |targets| Step::SimpleColoring {
        digit: d,
        colors: [vec![a, c], vec![b]],
        links: links.clone(),
        targets,
    };
    let mut session = only(board.clone(), Technique::SimpleColoring);
    replay(&mut session, wrap(vec![a, c]));
    for wrong in [vec![a], vec![b], vec![a, c, cell(2, 3)], vec![c, a]] {
        assert_eq!(wrap(wrong).verify(&board), Err(InvalidEffects));
    }
    let cycle = [(Row, 1), (Column, 5), (Row, 4), (Column, 2), (Block, 1)]
        .map(|(kind, n)| Unit::new(kind, n - 1).unwrap());
    let cells = [a, cell(1, 5), cell(4, 5), cell(4, 2), c];
    let odd = exclude(&restrict_units(&cycle, &cells, d));
    let forged = Step::SimpleColoring {
        digit: d,
        colors: [vec![a, c, cell(4, 5)], vec![cell(1, 5), cell(4, 2)]],
        links: cycle[..4].to_vec(),
        targets: vec![a, c, cell(4, 5)],
    };
    assert_eq!(forged.verify(&odd), Err(InvalidEvidence));
    stuck(&only(odd, Technique::SimpleColoring));
}

#[test]
fn chains_break_old_stalls_and_leave_singles_for_the_next_step() {
    let x = Step::XChain {
        digit: digit(5),
        links: vec![
            StrongLink::Unit {
                unit: Unit::new(Block, 7).unwrap(),
                cells: [cell(7, 4), cell(9, 5)],
                digit: digit(5),
            },
            StrongLink::Unit {
                unit: Unit::new(Column, 1).unwrap(),
                cells: [cell(9, 2), cell(4, 2)],
                digit: digit(5),
            },
        ],
        targets: vec![cell(4, 4)],
    };
    let xy = Step::XYChain {
        digit: digit(1),
        links: [
            (cell(7, 3), [1, 7]),
            (cell(7, 6), [7, 9]),
            (cell(9, 6), [9, 6]),
            (cell(9, 7), [6, 1]),
        ]
        .map(|(cell, ds)| StrongLink::Cell {
            cell,
            digits: ds.map(digit),
        })
        .to_vec(),
        targets: vec![cell(7, 7), cell(9, 3)],
    };
    for (puzzle, expected, length, single) in [
        (fixtures::X_CHAIN, x, 3, "在 R4C4 填入 7"),
        (fixtures::XY_CHAIN, xy, 7, "在 R7C7 填入 2"),
    ] {
        let mut session = Session::new(puzzle.parse().unwrap());
        session.set_techniques(before(Technique::XChain));
        stuck(&session);
        session.set_techniques(Techniques::default());
        assert_eq!(expected.chain_length(), Some(length));
        assert_eq!(
            expected.reason().matches(" 强 · ").count(),
            length.div_ceil(2)
        );
        assert_eq!(expected.reason().matches(" 弱 · ").count(), length / 2);
        let p = preview(&session);
        if expected.kind() == Technique::XChain {
            assert_eq!(p.support().occupied.len(), 14);
        } else {
            assert!(!p.support().blockers.is_empty());
        }
        let (target, removed) = expected.eliminations()[0];
        replay(&mut session, expected);
        let next = preview(&session);
        assert_eq!(next.step().kind(), Technique::NakedSingle);
        assert_eq!(next.step().action(), single);
        assert_eq!(next.support().exclusions, [(target, removed, 1)]);
    }
}

#[test]
fn both_limit_boundaries_invalidate_previews_and_preserve_proof_sources() {
    for invalid in [0, 1, 2, 4, 10, 12, 13, usize::MAX] {
        assert!(ChainLimit::new(invalid).is_none());
    }
    // Same source as the fixtures. An X-Chain creates an XY-Chain.
    let puzzle =
        "504008012672195348108000560859701023406053090703000050961537284287010035345080170";
    let limit = |length| Techniques {
        chain_limit: ChainLimit::new(length).unwrap(),
        ..Techniques::default()
    };
    let mut session = Session::new(puzzle.parse().unwrap());
    session.set_techniques(limit(3));
    stuck(&session);
    session.set_techniques(limit(5));
    let x = preview(&session);
    assert_eq!(x.step().kind(), Technique::XChain);
    assert_eq!(x.step().chain_length(), Some(5));
    assert_eq!(x.step().action(), "删除 R9C4 的候选 6");
    session.apply(&x).unwrap();
    stuck(&session);
    session.set_techniques(limit(7));
    let xy = preview(&session);
    assert_eq!(xy.step().kind(), Technique::XYChain);
    assert_eq!(xy.step().chain_length(), Some(7));
    assert_eq!(xy.support().exclusions, [(cell(9, 4), digit(6), 1)]);
    assert_eq!(
        xy.step().verify(session.snapshot(0).unwrap()),
        Err(InvalidEvidence)
    );
    session.set_techniques(limit(5));
    assert_eq!(session.apply(&xy), Err(rudoku::StepError::StaleProposal));
    assert_eq!(session.history().len(), 1);
    assert_eq!(session.history()[0].techniques, limit(5));

    let mut session = Session::new(fixtures::LONG_XY_CHAIN.parse().unwrap());
    stuck(&session);
    session.set_techniques(limit(11));
    let long = preview(&session);
    assert_eq!(long.step().chain_length(), Some(11));
    assert_eq!(long.step().action(), "删除 R9C5 的候选 9");
    session.apply(&long).unwrap();
    stuck(&session);
}

#[test]
fn x_chain_requires_two_exact_conjugate_pairs_and_a_weak_link() {
    for (transpose, d) in [(false, digit(5)), (true, digit(8))] {
        let at = |r, c| if transpose { cell(c, r) } else { cell(r, c) };
        let units = [1, 4].map(|i| Unit::new(if transpose { Column } else { Row }, i).unwrap());
        let [a, b, c, e] = [at(2, 2), at(2, 7), at(5, 7), at(5, 3)];
        let cut = restrict_units(&units, &[a, b, c, e], d);
        let board = exclude(&cut);
        let mut session = only(board.clone(), Technique::XChain);
        let p = preview(&session);
        assert_eq!(p.support().exclusions.len(), cut.len());
        let mut targets = vec![at(1, 3), at(3, 3), at(4, 2), at(6, 2)];
        targets.sort_unstable();
        let step = |c, targets| Step::XChain {
            digit: d,
            links: vec![
                StrongLink::Unit {
                    unit: units[0],
                    cells: [a, b],
                    digit: d,
                },
                StrongLink::Unit {
                    unit: units[1],
                    cells: [c, e],
                    digit: d,
                },
            ],
            targets,
        };
        replay(&mut session, step(c, targets.clone()));
        stuck(&session);
        for wrong in [vec![], targets[1..].to_vec(), vec![a, b], vec![at(3, 2)]] {
            assert_eq!(step(c, wrong).verify(&board), Err(InvalidEffects));
        }
        let other = at(5, 8);
        for (keep, claimed) in [
            (vec![a, b, c, e, at(2, 1)], c),
            (vec![a, b, c, e, other], c),
            (vec![a, b, other, e], other),
        ] {
            let broken = exclude(&restrict_units(&units, &keep, d));
            assert_eq!(
                step(claimed, targets.clone()).verify(&broken),
                Err(InvalidEvidence)
            );
            stuck(&only(broken, Technique::XChain));
        }
    }
}

#[test]
fn xy_chain_checks_bivalue_cells_digit_continuity_and_the_full_peer_intersection() {
    for (transpose, numbers) in [(false, [1, 2, 3, 4]), (true, [5, 7, 8, 9])] {
        let at = |r, c| if transpose { cell(c, r) } else { cell(r, c) };
        let [a, b, c, e] = [at(2, 2), at(2, 7), at(5, 7), at(5, 4)];
        let [x, y, z, w] = numbers.map(digit);
        let pairs = [(a, [x, y]), (b, [y, z]), (c, [z, w]), (e, [w, x])];
        let board = bivalue_board(pairs);
        let mut session = only(board.clone(), Technique::XYChain);
        let mut targets = vec![at(2, 4), at(5, 2)];
        targets.sort_unstable();
        let step = |pairs: [(Cell, [Digit; 2]); 4], targets| Step::XYChain {
            digit: x,
            links: pairs
                .map(|(cell, digits)| StrongLink::Cell { cell, digits })
                .to_vec(),
            targets,
        };
        assert_eq!(preview(&session).support().exclusions.len(), 28);
        replay(&mut session, step(pairs, targets.clone()));
        stuck(&session);
        for wrong in [vec![], targets[1..].to_vec(), vec![a, e], vec![at(2, 9)]] {
            assert_eq!(step(pairs, wrong).verify(&board), Err(InvalidEffects));
        }
        for (i, replacement) in [
            (2, (at(5, 9), [z, w])), // Cannot see the preceding cell.
            (1, (b, [digit(6), z])), // Other digits match but the bridge does not.
            (3, (e, [w, digit(6)])), // Wrong endpoint digit.
        ] {
            let mut broken = pairs;
            broken[i] = replacement;
            let changed = bivalue_board(broken);
            assert_eq!(
                step(broken, targets.clone()).verify(&changed),
                Err(InvalidEvidence)
            );
            stuck(&only(changed, Technique::XYChain));
        }
        let extra: Vec<_> = preview(&only(board.clone(), Technique::XYChain))
            .support()
            .exclusions
            .iter()
            .filter_map(|&(cell, d, _)| ((cell, d) != (b, digit(6))).then_some((cell, d)))
            .collect();
        let broken = exclude(&extra);
        assert_eq!(step(pairs, targets).verify(&broken), Err(InvalidEvidence));
        stuck(&only(broken, Technique::XYChain));
    }
}

#[test]
fn mixed_strong_links_are_outside_both_chain_rules() {
    // W-Wing in the plan's AIC evaluation. All three strong links are real.
    let puzzle =
        "000000012602105048108042567859761423426853791713004856961537284287419635000000179";
    let mut session = Session::new(puzzle.parse().unwrap());
    session.set_techniques(Techniques {
        chain_limit: ChainLimit::new(11).unwrap(),
        ..Techniques::default()
    });
    stuck(&session);
    let board = session.board();
    let [a, b, c, d, target] = [cell(1, 7), cell(2, 7), cell(2, 2), cell(3, 2), cell(1, 2)];
    let [x, y] = [digit(9), digit(3)];
    let unit = Unit::new(Row, 1).unwrap();
    for cell in [a, d] {
        assert!(board.candidates(cell).iter().eq([y, x]));
        assert!(target.sees(cell));
    }
    assert!(board.candidates(target).contains(x));
    assert!(board.positions(unit, y).eq([c, b]));
    let links = vec![
        StrongLink::Cell {
            cell: a,
            digits: [x, y],
        },
        StrongLink::Unit {
            unit,
            cells: [b, c],
            digit: y,
        },
        StrongLink::Cell {
            cell: d,
            digits: [y, x],
        },
    ];
    for step in [
        Step::XChain {
            digit: x,
            links: links.clone(),
            targets: vec![target],
        },
        Step::XYChain {
            digit: x,
            links,
            targets: vec![target],
        },
    ] {
        assert_eq!(step.verify(board), Err(InvalidEvidence));
    }
}

#[test]
fn chain_verification_rejects_repeated_cells_and_invalid_lengths() {
    for puzzle in [fixtures::X_CHAIN, fixtures::XY_CHAIN] {
        let session = Session::new(puzzle.parse().unwrap());
        let p = preview(&session);
        for n in [0, 1, 2, 7] {
            let mut step = p.step().clone();
            let links = match &mut step {
                Step::XChain { links, .. } | Step::XYChain { links, .. } => links,
                _ => unreachable!(),
            };
            match n {
                0 | 1 => links.truncate(n),
                2 => {
                    // Repeat a strong pair without breaking the adjacent weak links.
                    let repeat = links[0];
                    links.insert(1, repeat);
                }
                _ => links.resize(n, links[0]),
            }
            assert_eq!(step.verify(session.board()), Err(InvalidEvidence));
        }
    }
}

#[test]
fn a_whole_puzzle_can_be_replayed_and_solved_again_in_the_same_order() {
    for puzzle in [
        "530070000600195000098000060800060003400803001700020006060000280000419005000080079",
        fixtures::X_WING_REPLAY,
        fixtures::XY_WING,
        fixtures::COLOR_TRAP,
        fixtures::X_CHAIN,
        fixtures::XY_CHAIN,
    ] {
        check_complete_replay(puzzle);
    }
}

fn check_complete_replay(puzzle: &str) {
    let initial: Board = puzzle.parse().unwrap();
    let mut session = Session::new(initial.clone());
    while let NextStep::Proposed(p) = session.next_step().unwrap() {
        session.apply(&p).unwrap();
    }
    assert_eq!(session.board().status(), Status::Complete);
    assert_eq!(session.board().givens(), initial.givens());
    let history = session.history().to_vec();
    while session.undo() {}
    assert_eq!(session.board(), &initial);
    while session.redo() {}
    assert_eq!(session.history(), history);
    while session.undo() {}
    for record in history {
        let p = preview(&session);
        assert_eq!(&record.step, p.step());
        session.apply(&p).unwrap();
        assert_eq!(session.board(), &record.after);
    }
}
