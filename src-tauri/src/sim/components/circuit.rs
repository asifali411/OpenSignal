use std::collections::HashMap;

use crate::sim::{
  components::{chip::Chip, net::Net, port::Port},
  primitives::id::{ChipId, NetId, PortId},
};

#[derive(Debug, Clone)]
pub struct Circuit {
  pub chips: HashMap<ChipId, Chip>,
  pub nets: HashMap<NetId, Net>,
  pub outputs: HashMap<PortId, Port>,
  pub inputs: HashMap<PortId, Port>,
}

impl Circuit {
  pub fn new() -> Self {
    Self {
      chips: HashMap::new(),
      nets: HashMap::new(),
      outputs: HashMap::new(),
      inputs: HashMap::new(),
    }
  }
}
