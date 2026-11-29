use std::collections::HashMap;

use crate::sim::{
  components::{chip_def::ChipDefLogic, circuit::Circuit},
  evaluation::{settle_with_status, ValueChange, MAX_SETTLE_ITERATIONS},
  evaluation_queue::EvaluationQueue,
  primitives::{
    chip_kind::ChipKind,
    id::{ChipDefId, ChipInstId},
    pin_kind::PinDir,
    value::LogicValue,
  },
  validation::{validate, ValidationError},
};

#[derive(Debug, Clone)]
pub struct LogicSnapshot {
  pub circuit: Circuit,
  pub defs: HashMap<ChipDefId, ChipDefLogic>,
}

#[derive(Debug, Clone)]
pub struct LogicTransaction {
  pub tx_id: u64,
  pub before: LogicSnapshot,
  pub after: LogicSnapshot,
}

#[derive(Debug)]
pub struct Simulator {
  pub evaluation_queue: EvaluationQueue,
  pub circuit: Circuit,
  pub defs: HashMap<ChipDefId, ChipDefLogic>,
  pub tick: u64,
  pub ticks_per_second: u32,
  pub running: bool,
  pub stable: bool,
  pub undo_stack: Vec<LogicTransaction>,
  pub redo_stack: Vec<LogicTransaction>,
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
      ticks_per_second: 1,
      running: false,
      stable: true,
      undo_stack: Vec::new(),
      redo_stack: Vec::new(),
    }
  }

  pub fn snapshot(&self) -> LogicSnapshot {
    LogicSnapshot {
      circuit: self.circuit.clone(),
      defs: self.defs.clone(),
    }
  }

  pub fn restore(&mut self, snapshot: &LogicSnapshot) {
    self.circuit = snapshot.circuit.clone();
    self.defs = snapshot.defs.clone();
    self.evaluation_queue.clear();

    for chip in self.circuit.chips.values_mut() {
      chip.circuit = None;
      chip.compiled = None;
    }
    self.circuit.rebuild_nets();

    let defs = self.defs.clone();
    let mut stable = true;

    for def in self.defs.values_mut() {
      for chip in def.circuit.chips.values_mut() {
        chip.circuit = None;
        chip.compiled = None;
      }
      def.circuit.rebuild_nets();
      stable &= settle_with_status(
        &mut def.circuit,
        &defs,
        &HashMap::new(),
        MAX_SETTLE_ITERATIONS,
      )
      .is_stable();
    }

    stable &= settle_with_status(
      &mut self.circuit,
      &defs,
      &HashMap::new(),
      MAX_SETTLE_ITERATIONS,
    )
    .is_stable();

    self.stable = stable;
  }

  pub fn record_transaction(&mut self, tx_id: u64, before: LogicSnapshot) {
    let after = self.snapshot();
    self.undo_stack.push(LogicTransaction {
      tx_id,
      before,
      after,
    });
    self.redo_stack.clear();
  }

  pub fn undo(&mut self) -> Option<u64> {
    let transaction = self.undo_stack.pop()?;
    let tx_id = transaction.tx_id;
    self.restore(&transaction.before);
    self.redo_stack.push(transaction);
    Some(tx_id)
  }

  pub fn redo(&mut self) -> Option<u64> {
    let transaction = self.redo_stack.pop()?;
    let tx_id = transaction.tx_id;
    self.restore(&transaction.after);
    self.undo_stack.push(transaction);
    Some(tx_id)
  }

  pub fn can_undo(&self) -> bool {
    !self.undo_stack.is_empty()
  }

  pub fn can_redo(&self) -> bool {
    !self.redo_stack.is_empty()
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

  pub fn advance_tick(&mut self) -> Vec<ValueChange> {
    let mut changes = toggle_clocks(&mut self.circuit);

    let mut definition_clock_changed = false;
    for def in self.defs.values_mut() {
      if !toggle_clocks(&mut def.circuit).is_empty() {
        definition_clock_changed = true;
      }
    }

    if definition_clock_changed {
      clear_custom_runtimes(&mut self.circuit);
      for def in self.defs.values_mut() {
        clear_custom_runtimes(&mut def.circuit);
      }
    }

    let defs = self.defs.clone();
    let outcome = settle_with_status(
      &mut self.circuit,
      &defs,
      &HashMap::new(),
      MAX_SETTLE_ITERATIONS,
    );
    self.stable = outcome.is_stable();
    changes.extend(outcome.changes);
    self.tick += 1;
    changes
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

fn toggle_clocks(circuit: &mut Circuit) -> Vec<ValueChange> {
  let clock_ids: Vec<ChipInstId> = circuit
    .chips
    .iter()
    .filter(|(_, chip)| matches!(chip.kind, ChipKind::Clock))
    .map(|(id, _)| *id)
    .collect();

  if clock_ids.is_empty() {
    return Vec::new();
  }

  let mut changes = Vec::new();
  for pin in circuit.pins.values_mut() {
    if !clock_ids.contains(&pin.chip) || !matches!(pin.dir, PinDir::Out | PinDir::InOut) {
      continue;
    }

    let value = match &pin.value {
      LogicValue::Bit(bit) => LogicValue::Bit(!bit),
      _ => LogicValue::Bit(true),
    };
    pin.value = value.clone();
    changes.push(ValueChange::Pin {
      pin_id: pin.id,
      value,
    });
  }

  changes
}

fn clear_custom_runtimes(circuit: &mut Circuit) {
  for chip in circuit.chips.values_mut() {
    if matches!(chip.kind, ChipKind::Custom(_)) {
      chip.circuit = None;
      chip.compiled = None;
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::sim::{
    components::{chip::Chip, pin::Pin},
    primitives::id::{ChipInstId, PinId},
  };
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

  #[test]
  fn clock_toggles_on_each_advance() {
    let mut sim = Simulator::new();
    let chip_id = ChipInstId(Uuid::new_v4());
    sim.circuit.add_chip(Chip::new(chip_id, ChipKind::Clock));

    let pin_id = PinId(Uuid::new_v4());
    let mut pin = Pin::new(pin_id, PinDir::Out, chip_id);
    pin.value = LogicValue::Bit(false);
    sim.circuit.add_pin(pin);

    let changes = sim.advance_tick();
    assert_eq!(sim.circuit.pins[&pin_id].value, LogicValue::Bit(true));
    assert!(changes.iter().any(|change| matches!(
      change,
      ValueChange::Pin { pin_id: id, value: LogicValue::Bit(true) } if *id == pin_id
    )));

    sim.advance_tick();
    assert_eq!(sim.circuit.pins[&pin_id].value, LogicValue::Bit(false));
    assert_eq!(sim.tick, 2);
  }
}
