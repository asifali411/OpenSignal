use std::collections::HashMap;

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};

use crate::sim::primitives::{
  id::{NetId, PinId},
  value::LogicValue,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Net {
  pub id: NetId,
  pub members: IndexSet<PinId>,
  pub output_pins: IndexSet<PinId>,
  pub input_pins: IndexSet<PinId>,
  pub value: LogicValue,
}

impl Net {
  pub fn new(id: NetId) -> Self {
    Self {
      id,
      members: IndexSet::new(),
      output_pins: IndexSet::new(),
      input_pins: IndexSet::new(),
      value: LogicValue::Unknown,
    }
  }

  pub fn add_member(&mut self, pin_id: PinId) {
    self.members.insert(pin_id);
  }

  pub fn add_output(&mut self, pin_id: PinId) {
    self.members.insert(pin_id);
    self.output_pins.insert(pin_id);
  }

  pub fn add_input(&mut self, pin_id: PinId) {
    self.members.insert(pin_id);
    self.input_pins.insert(pin_id);
  }

  pub fn resolve(&mut self, pin_values: &HashMap<PinId, LogicValue>) -> LogicValue {
    self.value = resolve_net_value(&self.output_pins, pin_values);
    self.value.clone()
  }
}

fn resolve_net_value(
  drivers: &IndexSet<PinId>,
  pin_values: &HashMap<PinId, LogicValue>,
) -> LogicValue {
  let mut resolved: Option<LogicValue> = None;
  for driver in drivers {
    let Some(value) = pin_values.get(driver) else {
      continue;
    };
    match &resolved {
      None => resolved = Some(value.clone()),
      Some(existing) if existing == value => {}
      Some(_) => return LogicValue::Unknown,
    }
  }
  resolved.unwrap_or(LogicValue::Unknown)
}

#[derive(Debug, Default)]
pub struct NetEquivalence {
  parent: IndexMap<PinId, PinId>,
}

impl NetEquivalence {
  pub fn new() -> Self {
    Self {
      parent: IndexMap::new(),
    }
  }

  pub fn find(&mut self, pin: PinId) -> PinId {
    let parent = *self.parent.entry(pin).or_insert(pin);
    if parent == pin {
      pin
    } else {
      let root = self.find(parent);
      self.parent.insert(pin, root);
      root
    }
  }

  pub fn union(&mut self, a: PinId, b: PinId) {
    let root_a = self.find(a);
    let root_b = self.find(b);
    if root_a != root_b {
      self.parent.insert(root_b, root_a);
    }
  }

  pub fn classes(&mut self) -> Vec<IndexSet<PinId>> {
    let pins: Vec<PinId> = self.parent.keys().copied().collect();
    let mut groups: IndexMap<PinId, IndexSet<PinId>> = IndexMap::new();
    for pin in pins {
      let root = self.find(pin);
      groups.entry(root).or_default().insert(pin);
    }
    groups.into_values().collect()
  }

  pub fn connected(&mut self, a: PinId, b: PinId) -> bool {
    self.find(a) == self.find(b)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::sim::primitives::id::{NetId, PinId};
  use uuid::Uuid;

  fn pin() -> PinId {
    PinId(Uuid::new_v4())
  }

  fn net() -> NetId {
    NetId(Uuid::new_v4())
  }

  #[test]
  fn single_driver_resolves_value() {
    let driver = pin();
    let mut net = Net::new(net());
    net.add_output(driver);
    let mut values = HashMap::new();
    values.insert(driver, LogicValue::Bit(true));
    assert_eq!(net.resolve(&values), LogicValue::Bit(true));
  }

  #[test]
  fn no_driver_is_unknown() {
    let mut net = Net::new(net());
    net.add_input(pin());
    assert_eq!(net.resolve(&HashMap::new()), LogicValue::Unknown);
  }

  #[test]
  fn conflicting_drivers_are_unknown() {
    let a = pin();
    let b = pin();
    let mut net = Net::new(net());
    net.add_output(a);
    net.add_output(b);
    let mut values = HashMap::new();
    values.insert(a, LogicValue::Bit(true));
    values.insert(b, LogicValue::Bit(false));
    assert_eq!(net.resolve(&values), LogicValue::Unknown);
  }

  #[test]
  fn agreeing_drivers_keep_value() {
    let a = pin();
    let b = pin();
    let mut net = Net::new(net());
    net.add_output(a);
    net.add_output(b);
    let mut values = HashMap::new();
    values.insert(a, LogicValue::Bit(true));
    values.insert(b, LogicValue::Bit(true));
    assert_eq!(net.resolve(&values), LogicValue::Bit(true));
  }

  #[test]
  fn equivalence_classes_group_connected_pins() {
    let a = pin();
    let b = pin();
    let c = pin();
    let d = pin();
    let mut eq = NetEquivalence::new();
    eq.union(a, b);
    eq.union(c, d);
    let mut classes = eq.classes();
    classes.sort_by_key(|set| set.len());
    assert_eq!(classes.len(), 2);
    assert!(eq.connected(a, b));
    assert!(!eq.connected(a, c));
    assert!(eq.connected(c, d));
  }
}
