use std::sync::Arc;

use crate::{Board, Contradiction, Status, Step, StepError, Support, Techniques};

#[derive(Debug)]
pub enum NextStep {
    Proposed(Proposal),
    Stuck(Techniques),
    Complete,
    Contradiction(Contradiction),
}

/// A read-only preview. Drop it to cancel without changing the session.
#[derive(Clone, Debug)]
pub struct Proposal {
    revision: Arc<()>,
    step: Step,
    support: Support,
}

impl Proposal {
    pub fn step(&self) -> &Step {
        &self.step
    }

    pub fn support(&self) -> &Support {
        &self.support
    }
}

/// The pre-step board is the preceding snapshot (the initial board for step one).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub techniques: Techniques,
    pub step: Step,
    pub support: Support,
    pub after: Board,
}

pub struct Session {
    initial: Board,
    records: Vec<Record>,
    cursor: usize,
    techniques: Techniques,
    // Identity, not the step number: undo, redo, a new puzzle or a change of
    // techniques must invalidate even a preview of an otherwise identical board.
    revision: Arc<()>,
}

impl Session {
    pub fn new(initial: Board) -> Self {
        Self {
            initial,
            records: Vec::new(),
            cursor: 0,
            techniques: Techniques::default(),
            revision: Arc::new(()),
        }
    }

    pub fn techniques(&self) -> Techniques {
        self.techniques
    }

    pub fn set_techniques(&mut self, techniques: Techniques) {
        if self.techniques != techniques {
            self.techniques = techniques;
            self.revision = Arc::new(());
        }
    }

    /// Only applied steps, excluding the redo path.
    pub fn history(&self) -> &[Record] {
        &self.records[..self.cursor]
    }

    pub fn can_redo(&self) -> bool {
        self.cursor < self.records.len()
    }

    /// Read a past board without moving the current position. Zero is the start.
    pub fn snapshot(&self, index: usize) -> Option<&Board> {
        if index == 0 {
            Some(&self.initial)
        } else {
            self.history().get(index - 1).map(|record| &record.after)
        }
    }

    pub fn board(&self) -> &Board {
        self.snapshot(self.cursor).unwrap()
    }

    pub fn next_step(&self) -> Result<NextStep, StepError> {
        let board = self.board();
        match board.status() {
            Status::Complete => return Ok(NextStep::Complete),
            Status::Contradiction(reason) => return Ok(NextStep::Contradiction(reason)),
            Status::Incomplete => {}
        }
        let Some(step) = self.techniques.find(board) else {
            return Ok(NextStep::Stuck(self.techniques));
        };
        if step
            .chain_length()
            .is_some_and(|n| n > self.techniques.chain_limit.length())
        {
            return Err(StepError::InvalidEvidence);
        }
        step.verify(board)?;
        Ok(NextStep::Proposed(Proposal {
            revision: self.revision.clone(),
            support: step.support(board),
            step,
        }))
    }

    /// Recheck and commit once. Neither the current board nor the redo path
    /// changes if the proposal is stale, malformed or causes a contradiction.
    pub fn apply(&mut self, proposal: &Proposal) -> Result<(), StepError> {
        if !Arc::ptr_eq(&self.revision, &proposal.revision) {
            return Err(StepError::StaleProposal);
        }
        let after = proposal.step.apply(self.board())?;
        let record = Record {
            techniques: self.techniques,
            step: proposal.step.clone(),
            support: proposal.support.clone(),
            after,
        };
        if self
            .records
            .get(self.cursor)
            .is_some_and(|old| old.step == record.step)
        {
            self.records[self.cursor] = record;
        } else {
            self.records.truncate(self.cursor);
            self.records.push(record);
        }
        self.cursor += 1;
        self.revision = Arc::new(());
        Ok(())
    }

    pub fn undo(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        self.revision = Arc::new(());
        true
    }

    pub fn redo(&mut self) -> bool {
        if self.cursor == self.records.len() {
            return false;
        }
        self.cursor += 1;
        self.revision = Arc::new(());
        true
    }
}
