//! Build the full, verified line once per puzzle or technique change.
//! Browsing only reads snapshots and never moves the session's cursor.
use crate::Rudoku;
use rudoku::{
    Board, Cell, ChainLimit, Contradiction, NextStep, Session, Step, StepError, Support, Techniques,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Complete,
    Stuck,
    Conflict(Contradiction),
    Failed(StepError),
}

impl Outcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Complete => "已完成",
            Self::Stuck => "技巧用尽",
            Self::Conflict(_) => "局部矛盾",
            Self::Failed(_) => "校验失败",
        }
    }
}

pub fn solve(board: Board, techniques: Techniques) -> (Session, Outcome) {
    let mut session = Session::new(board);
    session.set_techniques(techniques);
    let outcome = loop {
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
    };
    (session, outcome)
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
    pub fn current_board(&self) -> &Board {
        match self.view {
            View::Initial => self.session.snapshot(0).unwrap(),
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
            step: &record.step,
            support: &record.support,
            chain_limit: record.techniques.chain_limit,
            after: self.after,
        })
    }

    pub fn load(&mut self, board: Board, techniques: Techniques) {
        (self.session, self.outcome) = solve(board, techniques);
        self.select(View::Initial);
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
