use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::sim::{
  compiled::CompiledChip,
  components::circuit::Circuit,
  primitives::{
    chip_kind::ChipKind,
    id::{ChipInstId, PinId},
    value::LogicValue,
  },
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chip {
  pub id: ChipInstId,
  pub kind: ChipKind,
  pub name: Option<String>,
  #[serde(skip)]
  pub circuit: Option<Circuit>,
  #[serde(skip)]
  pub compiled: Option<CompiledChip>,
  pub pin_order: Vec<PinId>,
  pub pin_values: HashMap<PinId, LogicValue>,
  pub delay_ticks: u32,
}

impl Chip {
  pub fn new(id: ChipInstId, kind: ChipKind) -> Self {
    Self {
      id,
      kind,
      name: None,
      circuit: None,
      compiled: None,
      pin_order: Vec::new(),
      pin_values: HashMap::new(),
      delay_ticks: 0,
    }
  }
}
