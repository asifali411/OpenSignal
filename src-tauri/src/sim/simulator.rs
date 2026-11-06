use std::collections::HashMap;

use crate::sim::{
  components::{chip_def::ChipDefLogic, circuit::Circuit},
  evaluation_queue::EvaluationQueue,
  primitives::{chip_kind::ChipKind, id::ChipDefId},
  validation::{validate, ValidationError},
};

#[derive(Debug)]
pub struct Simulator {
  pub evaluation_queue: EvaluationQueue,
  pub circuit: Circuit,
  pub defs: HashMap<ChipDefId, ChipDefLogic>,
  pub tick: u64,
}

impl Simulator {
  pub fn new() -> Self {
    Self::with_delay(0)
  }

  pub fn with_delay(delay_ticks: u32) -> Self {
    Self {
      evaluation_queue: EvaluationQueue::with_delay(delay_ticks),
      circuit: Circuit::new(),
      defs: HashMap::new(),
      tick: 0,
    }
  }

  pub fn load_circuit(&mut self, circuit: Circuit) {
    self.circuit = circuit;
  }

  pub fn add_def(&mut self, def: ChipDefLogic) -> ChipDefId {
    let id = def.id;
    self.defs.insert(id, def);
    id
  }

  pub fn get_def(&self, id: ChipDefId) -> Option<&ChipDefLogic> {
    self.defs.get(&id)
  }

  pub fn usage_count(&self, def_id: ChipDefId) -> usize {
    self
      .circuit
      .chips
      .values()
      .chain(
        self
          .defs
          .values()
          .flat_map(|def| def.circuit.chips.values()),
      )
      .filter(|chip| matches!(&chip.kind, ChipKind::Custom(id) if *id == def_id))
      .count()
  }

  pub fn def_usages(&self) -> HashMap<ChipDefId, usize> {
    let mut usages = HashMap::new();
    for chip in self.circuit.chips.values().chain(
      self
        .defs
        .values()
        .flat_map(|def| def.circuit.chips.values()),
    ) {
      if let ChipKind::Custom(def_id) = &chip.kind {
        *usages.entry(*def_id).or_insert(0) += 1;
      }
    }
    usages
  }

  pub fn validate(&self) -> Vec<ValidationError> {
    validate(&self.circuit)
  }

  pub fn step(&mut self) {
    self.evaluation_queue.promote_due(self.tick);
    let _ = self.evaluation_queue.take_ready();
    self.tick += 1;
  }

  pub fn run_until_idle(&mut self) -> u64 {
    let start = self.tick;
    while self.evaluation_queue.has_pending() {
      self.step();
    }
    self.tick - start
  }
}

impl Default for Simulator {
  fn default() -> Self {
    Self::new()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::sim::primitives::id::ChipInstId;
  use uuid::Uuid;

  #[test]
  fn zero_delay_settles_in_one_tick() {
    let mut sim = Simulator::new();
    sim
      .evaluation_queue
      .enqueue_chip(ChipInstId(Uuid::new_v4()));
    let ticks = sim.run_until_idle();
    assert_eq!(ticks, 1);
    assert_eq!(sim.tick, 1);
    assert!(!sim.evaluation_queue.has_pending());
  }

  #[test]
  fn configurable_delay_advances_ticks() {
    let mut sim = Simulator::with_delay(2);
    sim
      .evaluation_queue
      .schedule_chip(ChipInstId(Uuid::new_v4()), sim.tick);
    let ticks = sim.run_until_idle();
    assert_eq!(ticks, 3);
    assert!(!sim.evaluation_queue.has_pending());
  }
}
