use indexmap::IndexSet;

use crate::sim::primitives::id::{ChipInstId, NetId};

#[derive(Debug)]
pub struct EvaluationQueue {
  pub chips: IndexSet<ChipInstId>,
  pub nets: IndexSet<NetId>,
}

impl EvaluationQueue {
  pub fn new() -> Self {
    Self {
      chips: IndexSet::new(),
      nets: IndexSet::new(),
    }
  }
}
