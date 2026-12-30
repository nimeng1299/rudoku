//! Explicit user actions drive the session. Drawing only borrows the current view.
use crate::Rudoku;
use rudoku::{
    Board, Cell, ChainLimit, Contradiction, NextStep, Proposal, Session, Status, Step, StepError,
    Support,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Layer {
    Direction,
    Evidence,
    Conclusion,
}

pub enum View {
    Ready,
    Preview { proposal: Proposal, layer: Layer },
    // Zero-based record index, also the index of its pre-step snapshot.
    Review { index: usize, after: bool },
    Stuck,
    Complete,
    Conflict(Contradiction),
    Failed(StepError),
}

impl View {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Ready => "等待提示",
            Self::Preview { .. } => "预览中",
            Self::Review { after: false, .. } => "回看 · 执行前",
            Self::Review { after: true, .. } => "回看 · 执行后",
            Self::Stuck => "技巧用尽",
            Self::Complete => "已完成",
            Self::Conflict(_) => "局部矛盾",
            Self::Failed(_) => "校验失败",
        }
    }
}

/// The board and the text use the same evidence, even when viewing the result.
#[derive(Clone, Copy)]
pub struct Explanation<'a> {
    pub before: &'a Board,
    pub step: &'a Step,
    pub support: &'a Support,
    pub chain_limit: ChainLimit,
    pub layer: Layer,
    pub after: bool,
}

fn target(step: &Step) -> Cell {
    match step {
        Step::Pointing { targets, .. }
        | Step::Claiming { targets, .. }
        | Step::XYWing { targets, .. }
        | Step::SimpleColoring { targets, .. }
        | Step::XChain { targets, .. }
        | Step::XYChain { targets, .. }
        | Step::XWing { targets, .. } => targets[0],
        Step::NakedPair { targets, .. }
        | Step::HiddenPair { targets, .. }
        | Step::NakedTriple { targets, .. }
        | Step::HiddenTriple { targets, .. } => targets[0].0,
        Step::FullHouse { cell, .. }
        | Step::NakedSingle { cell, .. }
        | Step::HiddenSingle { cell, .. } => *cell,
    }
}

impl Rudoku {
    pub fn current_board(&self) -> &Board {
        match self.view {
            View::Review { index, after } => {
                self.session.snapshot(index + usize::from(after)).unwrap()
            }
            _ => self.session.board(),
        }
    }

    pub fn explanation(&self) -> Option<Explanation<'_>> {
        match &self.view {
            View::Preview { proposal, layer } => Some(Explanation {
                before: self.session.board(),
                step: proposal.step(),
                support: proposal.support(),
                chain_limit: self.session.techniques().chain_limit,
                layer: *layer,
                after: false,
            }),
            View::Review { index, after } => {
                let record = &self.session.history()[*index];
                Some(Explanation {
                    before: self.session.snapshot(*index).unwrap(),
                    step: &record.step,
                    support: &record.support,
                    chain_limit: record.techniques.chain_limit,
                    layer: Layer::Conclusion,
                    after: *after,
                })
            }
            _ => None,
        }
    }

    pub fn load(&mut self, board: Board, sample: bool) {
        let techniques = self.session.techniques();
        self.session = Session::new(board);
        self.session.set_techniques(techniques);
        self.sample = sample;
        self.selected = Cell::default();
        self.resume();
    }

    pub fn resume(&mut self) {
        self.view = match self.session.board().status() {
            Status::Incomplete => View::Ready,
            Status::Complete => View::Complete,
            Status::Contradiction(reason) => View::Conflict(reason),
        };
    }

    pub fn review(&mut self, index: usize) {
        self.selected = target(&self.session.history()[index].step);
        self.view = View::Review {
            index,
            after: false,
        };
    }

    pub fn request_hint(&mut self) {
        self.view = match self.session.next_step() {
            Ok(NextStep::Proposed(proposal)) => View::Preview {
                proposal,
                layer: Layer::Direction,
            },
            Ok(NextStep::Stuck(_)) => View::Stuck,
            Ok(NextStep::Complete) => View::Complete,
            Ok(NextStep::Contradiction(reason)) => View::Conflict(reason),
            Err(error) => View::Failed(error),
        };
    }

    pub fn advance_preview(&mut self) {
        let View::Preview { proposal, layer } = &mut self.view else {
            return;
        };
        match layer {
            Layer::Direction => *layer = Layer::Evidence,
            Layer::Evidence => *layer = Layer::Conclusion,
            Layer::Conclusion => match self.session.apply(proposal) {
                Ok(()) => {
                    self.selected = target(proposal.step());
                    self.resume();
                }
                Err(error) => self.view = View::Failed(error),
            },
        }
    }
}
