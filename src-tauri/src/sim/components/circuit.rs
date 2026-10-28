use std::collections::HashMap;

use crate::sim::{
  components::{chip::Chip, net::Net, pin::Pin, port::Port},
  primitives::id::{ChipInstId, NetId, PinId, PortId},
};

#[derive(Debug, Clone)]
pub struct Circuit {
  pub chips: HashMap<ChipInstId, Chip>,
  pub pins: HashMap<PinId, Pin>,
  pub nets: HashMap<NetId, Net>,
  pub outputs: HashMap<PortId, Port>,
  pub inputs: HashMap<PortId, Port>,
}

impl Circuit {
  pub fn new() -> Self {
    Self {
      chips: HashMap::new(),
      pins: HashMap::new(),
      nets: HashMap::new(),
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
}

impl Default for Circuit {
  fn default() -> Self {
    Self::new()
  }
}
