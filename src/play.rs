//! Analyze the displayed snapshot on request. Browsing never moves the session's cursor.
use crate::Rudoku;
use rudoku::{
    Board, Candidates, Cell, ChainLimit, Contradiction, Digit, NextStep, Session, Status, Step,
    StepError, StepId, Support, Techniques,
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
    // Zero-based record index, also the index of its pre-step snapshot.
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
            View::Initial => self.analysis_start(),
            View::Step(index) => self
                .session
                .snapshot(index + usize::from(self.after))
                .unwrap(),
            View::End => self.session.board(),
        }
    }

    pub fn explanation(&self) -> Option<Explanation<'_>> {
        let View::Step(index) = self.view else {
            return None;
        };
        let record = &self.session.history()[index];
        Some(Explanation {
            before: self.session.snapshot(index).unwrap(),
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
        self.pencil_marks.fill(Candidates::EMPTY);
    }

    pub fn edit_selected(&mut self, digit: Option<Digit>) {
        if self.candidate_mode {
            let index = self.selected.index();
            match digit {
                Some(d) if self.current_board().candidates(self.selected).contains(d) => {
                    self.pencil_marks[index].toggle(d);
                }
                None => self.pencil_marks[index] = Candidates::EMPTY,
                _ => {}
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
        // Browsing only hides unavailable marks. Discard them when adopting a new start.
        for cell in Cell::all() {
            let marks = &mut self.pencil_marks[cell.index()];
            *marks = marks.intersection(board.candidates(cell));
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
            View::Step(index) => target(&self.session.history()[index].step),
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
            View::End => self.session.history().len().checked_sub(1).map(View::Step),
        }
    }

    pub fn next(&self) -> Option<View> {
        let count = self.session.history().len();
        match self.view {
            View::Initial => (count > 0).then_some(View::Step(0)),
            View::Step(index) if index + 1 < count => Some(View::Step(index + 1)),
            View::Step(_) => Some(View::End),
            View::End => None,
        }
    }
}
