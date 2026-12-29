use rudoku::{
    Board, Cell, Change, ChangeError, Contradiction, Digit, NextStep, Proposal, Session, Step,
    StepError, Techniques, Unit,
    UnitKind::{Block, Column, Row},
    Value,
};

// The intermediate board from section 1 of docs/plan.zh-CN.md.
const SAMPLE: &str =
    "984000000002500040001904002006097230003602000209035610195768423427351896638009751";
const SINGLES: Techniques = Techniques {
    naked_single: true,
    ..Techniques::NONE
};
const POINTING: Techniques = Techniques {
    pointing: true,
    ..Techniques::NONE
};

fn cell(row: usize, col: usize) -> Cell {
    Cell::new(row - 1, col - 1).unwrap()
}

fn digit(n: u8) -> Digit {
    Digit::new(n).unwrap()
}

fn preview(session: &Session) -> Proposal {
    match session.next_step().unwrap() {
        NextStep::Proposed(proposal) => proposal,
        other => panic!("expected a proposal, got {other:?}"),
    }
}

fn advance(session: &mut Session) {
    let proposal = preview(session);
    session.apply(&proposal).unwrap();
}

#[test]
fn two_separate_deductions_replay_with_their_evidence_and_sources() {
    let initial: Board = SAMPLE.parse().unwrap();
    let mut session = Session::new(initial.clone());
    let target = cell(3, 7);
    let (three, five) = (digit(3), digit(5));

    assert!(!session.undo());
    let first = preview(&session);
    assert_eq!(
        first.step(),
        &Step::Pointing {
            block: Unit::new(Block, 0).unwrap(),
            line: Unit::new(Row, 2).unwrap(),
            digit: five,
            positions: vec![cell(3, 1), cell(3, 2)],
            targets: vec![target],
        }
    );
    assert!(!first.step().hint().contains("R3C7"));
    assert!(first.step().reason().contains("R3C1、R3C2"));
    let support = first.support().clone();
    assert_eq!(support.blockers, [cell(2, 4)]);
    assert_eq!(
        support.occupied,
        [cell(1, 1), cell(1, 2), cell(1, 3), cell(2, 3), cell(3, 3)]
    );
    assert!(support.exclusions.is_empty());
    for c in [cell(2, 1), cell(2, 2)] {
        assert!(initial.blockers(c, five).eq([cell(2, 4)]));
    }
    assert_eq!(first.step(), preview(&session).step());
    drop(first);
    assert_eq!(session.board(), &initial);
    assert!(session.history().is_empty());

    advance(&mut session);
    let middle = session.board().clone();
    assert_eq!(session.history()[0].support, support);
    assert_eq!(middle.filled_count(), initial.filled_count());
    assert_eq!(middle.value(target), Value::Empty);
    assert_eq!(middle.candidates(target).single(), Some(three));
    assert_eq!(middle.excluded_by(target, five), Some(1));

    let second = preview(&session);
    assert_eq!(second.support().exclusions, [(target, five, 1)]);
    let peers = vec![cell(1, 7), cell(2, 7), cell(3, 1)];
    assert_eq!(
        second.step(),
        &Step::NakedSingle {
            cell: target,
            digit: three,
            peers: peers.clone()
        }
    );
    session.apply(&second).unwrap();
    assert_eq!(
        session.board().value(target),
        Value::Placed {
            digit: three,
            step: 2
        }
    );
    assert_eq!(session.board().excluded_by(target, five), Some(1));
    assert_eq!(session.board().givens(), initial.givens());
    for peer in peers {
        assert!(!session.board().candidates(peer).contains(three));
        assert_eq!(session.board().excluded_by(peer, three), None);
        assert!(session.board().blockers(peer, three).eq([target]));
    }

    let history = session.history().to_vec();
    assert_eq!(history.len(), 2);
    for (index, record) in history.iter().enumerate() {
        record
            .step
            .verify(session.snapshot(index).unwrap())
            .unwrap();
        assert_eq!(session.snapshot(index + 1), Some(&record.after));
    }
    assert_eq!(session.board(), &history[1].after);
    assert!(session.undo());
    assert!(session.can_redo());
    assert_eq!(session.board(), &middle);
    assert!(session.undo());
    assert_eq!(session.board(), &initial);
    assert!(session.history().is_empty());
    assert!(!session.undo());
    assert!(session.redo());
    assert_eq!(session.board(), &middle);
    assert!(session.redo());
    assert_eq!(session.history(), history);
    assert!(!session.can_redo());
    assert!(!session.redo());
}

#[test]
fn stopped_states_do_not_offer_an_action() {
    let mut sample = Session::new(SAMPLE.parse().unwrap());
    sample.set_techniques(SINGLES);
    assert!(matches!(
        sample.next_step().unwrap(),
        NextStep::Stuck(SINGLES)
    ));
    assert_eq!(sample.board().step_count(), 0);
    assert!(sample.history().is_empty());

    let empty = Session::new(Board::from_givens([None; 81]).unwrap());
    assert!(matches!(empty.next_step().unwrap(), NextStep::Stuck(t) if t == Techniques::default()));

    let conflict = format!("12345678.........9{}", ".".repeat(63));
    let bad = Session::new(conflict.parse().unwrap());
    assert!(matches!(bad.next_step().unwrap(),
        NextStep::Contradiction(Contradiction::NoCandidates(c)) if c == cell(1, 9)));

    let puzzle =
        "53467891267219534819834256785976142342685379171392485696153728428741963534528617.";
    let mut almost = Session::new(puzzle.parse().unwrap());
    assert_eq!(
        preview(&almost).step(),
        &Step::FullHouse {
            unit: Unit::new(Block, 8).unwrap(),
            cell: cell(9, 9),
            digit: digit(9),
            peers: vec![]
        }
    );
    advance(&mut almost);
    assert!(matches!(almost.next_step().unwrap(), NextStep::Complete));
    assert_eq!(almost.history().len(), 1);
}

#[test]
fn a_proposal_is_bound_to_one_session_and_revision() {
    let mut session = Session::new(SAMPLE.parse().unwrap());
    let old = preview(&session);
    let mut other = Session::new(session.board().clone());
    assert_eq!(other.apply(&old), Err(StepError::StaleProposal));

    session.set_techniques(SINGLES);
    session.set_techniques(Techniques::default());
    assert_eq!(session.apply(&old), Err(StepError::StaleProposal));
    let first = preview(&session);
    session.apply(&first).unwrap();
    assert_eq!(session.apply(&first), Err(StepError::StaleProposal));
    let second = preview(&session);
    assert!(session.undo());
    assert_eq!(session.apply(&first), Err(StepError::StaleProposal));
    assert!(session.redo());
    assert_eq!(session.apply(&second), Err(StepError::StaleProposal));
    assert_eq!(session.history().len(), 1);
}

#[test]
fn only_committing_a_different_step_discards_the_redo_path() {
    let mut session = Session::new(SAMPLE.parse().unwrap());
    for _ in 0..3 {
        advance(&mut session);
    }
    let original = session.history().to_vec();
    assert!(session.undo());
    assert!(session.undo());
    advance(&mut session);
    assert!(session.redo());
    assert_eq!(session.history(), original);

    assert!(session.undo());
    assert!(session.undo());
    session.set_techniques(POINTING);
    let different = preview(&session);
    assert_ne!(different.step(), &original[1].step);
    assert!(session.redo());
    assert!(session.undo());
    advance(&mut session);
    assert_eq!(session.history()[1].techniques, POINTING);
    assert_eq!(&session.history()[1].step, different.step());
    assert_eq!(session.board().value(cell(3, 7)), Value::Empty);
    assert!(!session.redo());
}

#[test]
fn transposing_and_relabeling_the_sample_locks_a_column() {
    let original: Board = SAMPLE.parse().unwrap();
    let mut givens = [None; 81];
    for c in Cell::all() {
        let transposed = Cell::new(c.col(), c.row()).unwrap();
        givens[transposed.index()] = original.value(c).digit().map(|d| match d.get() {
            5 => digit(7),
            7 => digit(5),
            _ => d,
        });
    }
    let mut session = Session::new(Board::from_givens(givens).unwrap());
    let expected = Step::Pointing {
        block: Unit::new(Block, 0).unwrap(),
        line: Unit::new(Column, 2).unwrap(),
        digit: digit(7),
        positions: vec![cell(1, 3), cell(2, 3)],
        targets: vec![cell(7, 3)],
    };
    assert_eq!(preview(&session).step(), &expected);
    advance(&mut session);
    assert_eq!(
        session.board().candidates(cell(7, 3)).single(),
        Some(digit(3))
    );
    advance(&mut session);
    assert_eq!(session.board().value(cell(7, 3)).digit(), Some(digit(3)));
}

// Supply prior exclusions directly to isolate the pattern from unrelated rules.
fn exclude(cells: &[Cell], n: u8) -> Board {
    let removals: Vec<_> = cells.iter().map(|&c| (c, digit(n))).collect();
    Board::from_givens([None; 81])
        .unwrap()
        .after(Change::Eliminate(&removals))
        .unwrap()
}

#[test]
fn pointing_requires_all_positions_on_the_line_and_all_outside_targets() {
    let blocked = [
        cell(2, 1),
        cell(2, 2),
        cell(2, 3),
        cell(3, 1),
        cell(3, 2),
        cell(3, 3),
    ];
    let mut session = Session::new(exclude(&blocked, 5));
    let targets: Vec<_> = (4..=9).map(|col| cell(1, col)).collect();
    let mut step = Step::Pointing {
        block: Unit::new(Block, 0).unwrap(),
        line: Unit::new(Row, 0).unwrap(),
        digit: digit(5),
        positions: vec![cell(1, 1), cell(1, 2), cell(1, 3)],
        targets: targets.clone(),
    };
    assert_eq!(preview(&session).step(), &step);

    let extra = Session::new(exclude(&blocked[..5], 5));
    assert!(matches!(extra.next_step().unwrap(), NextStep::Stuck(_)));
    assert_eq!(step.verify(extra.board()), Err(StepError::InvalidEvidence));

    for wrong in [
        vec![],
        targets[1..].to_vec(),
        vec![cell(1, 1)],
        vec![cell(1, 4); 2],
    ] {
        if let Step::Pointing { targets, .. } = &mut step {
            *targets = wrong;
        }
        assert_eq!(step.verify(session.board()), Err(StepError::InvalidEffects));
    }
    advance(&mut session);
    for c in targets {
        assert_eq!(session.board().excluded_by(c, digit(5)), Some(2));
    }
    assert_eq!(session.board().excluded_by(blocked[0], digit(5)), Some(1));
    // The same three positions remain but the line has nothing left to remove.
    assert!(matches!(session.next_step().unwrap(), NextStep::Stuck(_)));
}

#[test]
fn one_position_in_a_block_is_not_a_pointing_pair() {
    let block = Unit::new(Block, 0).unwrap();
    let mut session = Session::new(exclude(&block.cells()[1..], 4));
    session.set_techniques(POINTING);
    assert!(matches!(session.next_step().unwrap(), NextStep::Stuck(_)));
    let step = Step::Pointing {
        block,
        line: Unit::new(Row, 0).unwrap(),
        digit: digit(4),
        positions: vec![cell(1, 1)],
        targets: (4..=9).map(|col| cell(1, col)).collect(),
    };
    assert_eq!(
        step.verify(session.board()),
        Err(StepError::InvalidEvidence)
    );
}

#[test]
fn verification_rejects_a_false_single_and_incorrect_peer_lists() {
    let mut session = Session::new(SAMPLE.parse().unwrap());
    advance(&mut session);
    let valid = preview(&session);
    assert_eq!(
        valid.step().verify(session.snapshot(0).unwrap()),
        Err(StepError::InvalidEvidence)
    );
    for (cell, digit) in [(cell(3, 7), digit(5)), (cell(2, 4), digit(5))] {
        let step = Step::NakedSingle {
            cell,
            digit,
            peers: vec![],
        };
        assert_eq!(
            step.verify(session.board()),
            Err(StepError::InvalidEvidence)
        );
    }
    let mut incomplete = valid.step().clone();
    if let Step::NakedSingle { peers, .. } = &mut incomplete {
        peers.pop();
    }
    assert_eq!(
        incomplete.verify(session.board()),
        Err(StepError::InvalidEffects)
    );
}

#[test]
fn a_contradiction_during_commit_leaves_the_last_snapshot_untouched() {
    // Two cells in the same row have only 1 left. Local checks first detect
    // the empty candidate set when the proposed placement affects its peer.
    let mut removals = Vec::new();
    for c in [cell(1, 1), cell(1, 2)] {
        removals.extend((2..=9).map(|n| (c, digit(n))));
    }
    let board = Board::from_givens([None; 81])
        .unwrap()
        .after(Change::Eliminate(&removals))
        .unwrap();
    let mut session = Session::new(board.clone());
    let proposal = preview(&session);
    assert_eq!(
        session.apply(&proposal),
        Err(StepError::Change(ChangeError::Contradiction(
            Contradiction::NoCandidates(cell(1, 2))
        )))
    );
    assert_eq!(session.board(), &board);
    assert!(session.history().is_empty());
    assert!(!session.undo());
    assert!(!session.redo());
}
