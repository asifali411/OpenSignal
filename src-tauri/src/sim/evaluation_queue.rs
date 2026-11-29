use indexmap::{IndexMap, IndexSet};

use crate::sim::primitives::id::{ChipInstId, NetId};

#[derive(Debug)]
pub struct EvaluationQueue {
  pub chips: IndexSet<ChipInstId>,
  pub nets: IndexSet<NetId>,
  pub delay_ticks: u32,
  scheduled_chips: IndexMap<ChipInstId, u64>,
  scheduled_nets: IndexMap<NetId, u64>,
}

impl EvaluationQueue {
  pub fn new() -> Self {
    Self::with_delay(0)
  }

  pub fn with_delay(delay_ticks: u32) -> Self {
    Self {
      chips: IndexSet::new(),
      nets: IndexSet::new(),
      delay_ticks,
      scheduled_chips: IndexMap::new(),
      scheduled_nets: IndexMap::new(),
    }
  }

  pub fn enqueue_chip(&mut self, chip_id: ChipInstId) {
    self.chips.insert(chip_id);
  }

  pub fn enqueue_net(&mut self, net_id: NetId) {
    self.nets.insert(net_id);
  }

  pub fn schedule_chip(&mut self, chip_id: ChipInstId, current_tick: u64) {
    let due = current_tick + self.delay_ticks as u64;
    if due <= current_tick {
      self.chips.insert(chip_id);
    } else {
      self.scheduled_chips.insert(chip_id, due);
    }
  }

  pub fn schedule_net(&mut self, net_id: NetId, current_tick: u64) {
    let due = current_tick + self.delay_ticks as u64;
    if due <= current_tick {
      self.nets.insert(net_id);
    } else {
      self.scheduled_nets.insert(net_id, due);
    }
  }

  pub fn promote_due(&mut self, tick: u64) {
    let due_chips: Vec<_> = self
      .scheduled_chips
      .iter()
      .filter(|(_, due)| **due <= tick)
      .map(|(id, _)| *id)
      .collect();
    for id in due_chips {
      self.scheduled_chips.shift_remove(&id);
      self.chips.insert(id);
    }

    let due_nets: Vec<_> = self
      .scheduled_nets
      .iter()
      .filter(|(_, due)| **due <= tick)
      .map(|(id, _)| *id)
      .collect();
    for id in due_nets {
      self.scheduled_nets.shift_remove(&id);
      self.nets.insert(id);
    }
  }

  pub fn take_ready(&mut self) -> (Vec<ChipInstId>, Vec<NetId>) {
    let chips = self.chips.drain(..).collect();
    let nets = self.nets.drain(..).collect();
    (chips, nets)
  }

  pub fn has_pending(&self) -> bool {
    !self.chips.is_empty()
      || !self.nets.is_empty()
      || !self.scheduled_chips.is_empty()
      || !self.scheduled_nets.is_empty()
  }

  pub fn clear(&mut self) {
    self.chips.clear();
    self.nets.clear();
    self.scheduled_chips.clear();
    self.scheduled_nets.clear();
  }
}

impl Default for EvaluationQueue {
  fn default() -> Self {
    Self::new()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use uuid::Uuid;

  fn chip() -> ChipInstId {
    ChipInstId(Uuid::new_v4())
  }

  #[test]
  fn zero_delay_ready_immediately() {
    let mut queue = EvaluationQueue::new();
    let id = chip();
    queue.schedule_chip(id, 0);
    assert!(queue.chips.contains(&id));
    assert!(queue.has_pending());
    let (chips, _) = queue.take_ready();
    assert_eq!(chips, vec![id]);
    assert!(!queue.has_pending());
  }

  #[test]
  fn delayed_item_waits_for_tick() {
    let mut queue = EvaluationQueue::with_delay(2);
    let id = chip();
    queue.schedule_chip(id, 0);
    assert!(queue.chips.is_empty());
    assert!(queue.has_pending());

    queue.promote_due(0);
    assert!(queue.chips.is_empty());
    queue.promote_due(1);
    assert!(queue.chips.is_empty());
    queue.promote_due(2);
    assert_eq!(queue.take_ready().0, vec![id]);
    assert!(!queue.has_pending());
  }

  #[test]
  fn immediate_enqueue_ignores_delay() {
    let mut queue = EvaluationQueue::with_delay(5);
    let id = chip();
    queue.enqueue_chip(id);
    queue.promote_due(0);
    assert_eq!(queue.take_ready().0, vec![id]);
  }
}
