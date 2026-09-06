use indexmap::IndexSet;

use crate::sim::primitives::id::{ChipId, NetId, PinId};

#[derive(Debug)]
pub struct EvaluationQueue {
  pub chips: IndexSet<ChipId>,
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
