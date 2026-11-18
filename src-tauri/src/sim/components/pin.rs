use serde::{Deserialize, Serialize};

use crate::sim::primitives::{
  id::{ChipInstId, PinId},
  pin_kind::PinDir,
  value::LogicValue,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pin {
  pub id: PinId,
  pub name: Option<String>,
  pub dir: PinDir,
  pub width: u32,
  pub chip: ChipInstId,
  pub value: LogicValue,
}

impl Pin {
  pub fn new(id: PinId, dir: PinDir, chip: ChipInstId) -> Self {
    Self {
      id,
      name: None,
      dir,
      width: 1,
      chip,
      value: LogicValue::Unknown,
    }
  }
}
