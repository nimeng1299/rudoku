mod fixtures;

use fixtures::{CLAIMING, HIDDEN_PAIR, NAKED_PAIR};
use rudoku::{
    Board, Cell, Change, Digit, NextStep, Proposal, Session, Status, Step,
    StepError::{InvalidEffects, InvalidEvidence},
    Technique, Techniques, Unit,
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
        session.set_techniques(Techniques {
            naked_pair: false,
            hidden_pair: false,
            ..Techniques::default()
        });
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

#[test]
fn pair_directions_and_complete_multi_digit_effects_are_independently_verified() {
    let unit = Unit::new(Row, 4).unwrap();
    let cells = [cell(5, 1), cell(5, 5)];
    let digits = [digit(2), digit(8)];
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
    for (expected, evidence, removals) in [
        (
            Step::NakedPair {
                unit,
                cells,
                digits,
                targets: outside.clone(),
            },
            &inside,
            &outside,
        ),
        (
            Step::HiddenPair {
                unit,
                cells,
                digits,
                targets: inside.clone(),
            },
            &outside,
            &inside,
        ),
    ] {
        let kind = expected.kind();
        let mut session = only(exclude(evidence), kind);
        let p = preview(&session);
        assert_eq!(p.support().exclusions.len(), evidence.len());
        assert!(
            p.support()
                .exclusions
                .iter()
                .all(|&(c, d, s)| s == 1 && evidence.contains(&(c, d)))
        );
        // One extra candidate in either naked cell, or a third position for either hidden digit.
        for index in [0, evidence.len() - 1] {
            let mut fewer = evidence.clone();
            fewer.remove(index);
            let board = exclude(&fewer);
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
            let mut bad = expected.clone();
            match &mut bad {
                Step::NakedPair { targets, .. } | Step::HiddenPair { targets, .. } => {
                    *targets = wrong
                }
                _ => unreachable!(),
            }
            assert_eq!(bad.verify(session.board()), Err(InvalidEffects));
        }
        replay(&mut session, expected.clone());
        for c in cells {
            assert!(session.board().candidates(c).iter().eq(digits));
        }
        assert_eq!(expected.verify(session.board()), Err(InvalidEffects));
        stuck(&session);
    }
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
fn a_whole_puzzle_can_be_replayed_and_solved_again_in_the_same_order() {
    let puzzle =
        "530070000600195000098000060800060003400803001700020006060000280000419005000080079";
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
