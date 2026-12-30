//! Analyze the displayed snapshot on request. Browsing never moves the session's cursor.
use crate::{
    Rudoku,
    board::{CandidateCheck, CandidateEdits},
};
use rudoku::{
    Board, Cell, ChainLimit, Contradiction, Digit, NextStep, Session, Status, Step, StepError,
    StepId, Support, Techniques,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Pending,
    Complete,
    Stuck,
    Conflict(Contradiction),
    Failed(StepError),
}

impl Outcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "待分析",
            Self::Complete => "已完成",
            Self::Stuck => "技巧用尽",
            Self::Conflict(_) => "局部矛盾",
            Self::Failed(_) => "校验失败",
        }
    }
}

fn solve(session: &mut Session) -> Outcome {
    loop {
        match session.next_step() {
            Ok(NextStep::Proposed(proposal)) => {
                // Each verified change fills a cell or removes at least one candidate.
                if let Err(error) = session.apply(&proposal) {
                    break Outcome::Failed(error);
                }
            }
            Ok(NextStep::Complete) => break Outcome::Complete,
            Ok(NextStep::Stuck(_)) => break Outcome::Stuck,
            Ok(NextStep::Contradiction(reason)) => break Outcome::Conflict(reason),
            Err(error) => break Outcome::Failed(error),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum View {
    Initial,
    // List index 0 checks notes. Later indices equal the one-based session step.
    Step(usize),
    End,
}

/// The board and the text use the same evidence, even when viewing the result.
#[derive(Clone, Copy)]
pub struct Explanation<'a> {
    pub before: &'a Board,
    pub start_step: StepId,
    pub step: &'a Step,
    pub support: &'a Support,
    pub chain_limit: ChainLimit,
    pub after: bool,
}

fn target(step: &Step) -> Cell {
    if let Some((cell, _, _)) = step.placement() {
        cell
    } else {
        step.eliminations()[0].0
    }
}

impl Rudoku {
    pub fn step_count(&self) -> usize {
        self.session.history().len() + usize::from(self.corrected_edits.is_some())
    }

    pub fn candidate_check(&self) -> CandidateCheck<'_> {
        CandidateCheck {
            board: self.analysis_start(),
            edits: &self.candidate_edits,
            show_candidates: self.show_candidates,
            after: self.after,
        }
    }

    fn past_candidate_check(&self) -> bool {
        match self.view {
            View::Initial => false,
            View::Step(0) => self.after,
            View::Step(_) | View::End => true,
        }
    }

    pub fn visible_edits(&self) -> &[CandidateEdits; 81] {
        if self.past_candidate_check() {
            self.corrected_edits.as_ref().unwrap()
        } else {
            &self.candidate_edits
        }
    }

    pub fn analysis_start(&self) -> &Board {
        self.session.snapshot(0).unwrap()
    }

    pub fn starts_at_original(&self) -> bool {
        let start = self.analysis_start();
        start.step_count() == 0 && start.givens() == self.original
    }

    pub fn start_label(&self) -> &'static str {
        if self.starts_at_original() {
            "初始盘面"
        } else {
            "分析起点"
        }
    }

    pub fn current_board(&self) -> &Board {
        match self.view {
            View::Initial | View::Step(0) => self.analysis_start(),
            View::Step(index) => self
                .session
                .snapshot(index - 1 + usize::from(self.after))
                .unwrap(),
            View::End => self.session.board(),
        }
    }

    pub fn explanation(&self) -> Option<Explanation<'_>> {
        let View::Step(index) = self.view else {
            return None;
        };
        let record_index = index.checked_sub(1)?;
        let record = &self.session.history()[record_index];
        Some(Explanation {
            before: self.session.snapshot(record_index).unwrap(),
            start_step: self.analysis_start().step_count(),
            step: &record.step,
            support: &record.support,
            chain_limit: record.techniques.chain_limit,
            after: self.after,
        })
    }

    pub fn load(&mut self, board: Board) {
        self.original = board.givens();
        self.selected = Cell::default();
        self.reset_keypad();
        self.prepare_analysis(board, self.session.techniques());
    }

    fn reset_keypad(&mut self) {
        self.candidate_mode = false;
        self.candidate_edits.fill(Default::default());
        if let Some(edits) = &mut self.corrected_edits {
            edits.fill(Default::default());
        }
    }

    pub fn edit_selected(&mut self, digit: Option<Digit>) {
        if self.candidate_mode {
            if self.current_board().value(self.selected).digit().is_none() {
                let notes = self.board_content().candidates(self.selected);
                let edits = if self.past_candidate_check() {
                    self.corrected_edits.as_mut().unwrap()
                } else {
                    &mut self.candidate_edits
                };
                edits[self.selected.index()].edit(notes, digit);
            }
            return;
        }
        let mut digits = self.current_board().digits();
        if digits[self.selected.index()] == digit {
            return;
        }
        digits[self.selected.index()] = digit;
        // Old deductions may no longer hold. Rebuild candidates from the visible digits.
        let (board, conflict) = match Board::from_givens(digits) {
            Ok(board) => (board, None),
            Err(_) => {
                let board = Board::from_givens_unchecked(digits);
                let conflict = match board.status() {
                    Status::Contradiction(reason) => Some(reason),
                    _ => None,
                };
                (board, conflict)
            }
        };
        self.prepare_analysis(board, self.session.techniques());
        if let Some(reason) = conflict {
            self.outcome = Outcome::Conflict(reason);
        }
    }

    pub fn prepare_analysis(&mut self, board: Board, techniques: Techniques) {
        // Carry only the notes from the displayed side of the candidate check.
        if self.past_candidate_check() {
            self.candidate_edits = *self.visible_edits();
        }
        self.corrected_edits = None;
        // Keep conflicting notes in empty cells. Browsing a placement only hides its notes.
        for cell in Cell::all() {
            if board.value(cell).digit().is_some() {
                self.candidate_edits[cell.index()] = Default::default();
            }
        }
        self.session = Session::new(board);
        self.session.set_techniques(techniques);
        self.outcome = Outcome::Pending;
        self.view = View::Initial;
        self.after = false;
        self.reveal = true;
    }

    pub fn analyze(&mut self) {
        // Keep placements and explicit candidate eliminations from the visible snapshot.
        self.prepare_analysis(self.current_board().clone(), self.session.techniques());
        if self.analysis_start().filled_count() < 81 {
            self.corrected_edits = Some([CandidateEdits::default(); 81]);
        }
        self.outcome = solve(&mut self.session);
    }

    pub fn restart(&mut self) {
        if self.starts_at_original() {
            self.reset_keypad();
            self.select(View::Initial);
        } else {
            self.load(Board::from_givens(self.original).expect("valid givens"));
        }
    }

    pub fn select(&mut self, view: View) {
        self.selected = match view {
            View::Initial => Cell::default(),
            View::Step(0) => self
                .candidate_check()
                .changes()
                .next()
                .map_or(self.selected, |(cell, _, _)| cell),
            View::Step(index) => target(&self.session.history()[index - 1].step),
            View::End => self.selected,
        };
        self.view = view;
        self.after = false;
        self.reveal = true;
    }

    pub fn previous(&self) -> Option<View> {
        match self.view {
            View::Initial => None,
            View::Step(0) => Some(View::Initial),
            View::Step(index) => Some(View::Step(index - 1)),
            View::End => self.step_count().checked_sub(1).map(View::Step),
        }
    }

    pub fn next(&self) -> Option<View> {
        let count = self.step_count();
        match self.view {
            View::Initial => (count > 0).then_some(View::Step(0)),
            View::Step(index) if index + 1 < count => Some(View::Step(index + 1)),
            View::Step(_) => Some(View::End),
            View::End => None,
        }
    }
}
