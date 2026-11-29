use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::sim::{
  components::{
    chip::Chip,
    net::{Net, NetEquivalence},
    pin::Pin,
    port::Port,
    wire::Wire,
  },
  primitives::{
    id::{ChipInstId, NetId, PinId, PortId, WireId},
    pin_kind::PinDir,
    value::LogicValue,
  },
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Circuit {
  pub chips: HashMap<ChipInstId, Chip>,
  pub pins: HashMap<PinId, Pin>,
  pub nets: HashMap<NetId, Net>,
  pub wires: HashMap<WireId, Wire>,
  pub outputs: HashMap<PortId, Port>,
  pub inputs: HashMap<PortId, Port>,
}

impl Circuit {
  pub fn new() -> Self {
    Self {
      chips: HashMap::new(),
      pins: HashMap::new(),
      nets: HashMap::new(),
      wires: HashMap::new(),
      outputs: HashMap::new(),
      inputs: HashMap::new(),
    }
  }

  pub fn add_chip(&mut self, chip: Chip) {
    self.chips.insert(chip.id, chip);
  }

  pub fn add_pin(&mut self, pin: Pin) {
    self.pins.insert(pin.id, pin);
  }

  pub fn add_net(&mut self, net: Net) {
    self.nets.insert(net.id, net);
  }

  pub fn add_wire(&mut self, wire: Wire) {
    self.wires.insert(wire.id, wire);
  }

  pub fn rebuild_nets(&mut self) {
    let mut old_net_by_pin: HashMap<PinId, NetId> = HashMap::new();
    let mut old_values: HashMap<NetId, LogicValue> = HashMap::new();

    for net in self.nets.values() {
      old_values.insert(net.id, net.value.clone());
      for pin_id in net
        .members
        .iter()
        .chain(net.output_pins.iter())
        .chain(net.input_pins.iter())
      {
        old_net_by_pin.insert(*pin_id, net.id);
      }
    }

    let mut equivalence = NetEquivalence::new();
    for wire in self.wires.values() {
      equivalence.union(wire.from_pin, wire.to_pin);
    }

    let mut nets = HashMap::new();
    let mut used_net_ids = HashSet::new();

    for class in equivalence.classes() {
      let net_id = class
        .iter()
        .filter_map(|pin_id| old_net_by_pin.get(pin_id).copied())
        .find(|net_id| !used_net_ids.contains(net_id))
        .unwrap_or_else(|| NetId(uuid::Uuid::new_v4()));
      used_net_ids.insert(net_id);

      let mut net = Net::new(net_id);
      for pin_id in class {
        let Some(pin) = self.pins.get(&pin_id) else {
          continue;
        };
        match pin.dir {
          PinDir::In => net.add_input(pin_id),
          PinDir::Out => net.add_output(pin_id),
          PinDir::InOut => {
            net.add_output(pin_id);
            net.add_input(pin_id);
          }
        }
      }

      if let Some(value) = old_values.get(&net_id) {
        net.value = value.clone();
      }

      nets.insert(net_id, net);
    }

    self.nets = nets;
  }
}

impl Default for Circuit {
  fn default() -> Self {
    Self::new()
  }
}
